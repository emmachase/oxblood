//! Turns a [`Scene`] into one list of commands. The arrays are copied as they are, then the steps are walked in order.
//!
//! Metal tracks what is written and read itself, so there are no barriers. But everything that is drawn into one texture
//! without a break is one pass, and a pass ends before its texture is read.

use std::ptr::null_mut;
use std::time::{Duration, Instant};

use oxblood_core::{CLEAR, Color, Quad, Scene, Step};

use super::api::{Commands, Constants, Copier, Load, Painter, Texture};
use super::gpu::{Encoding, FIRST_IMAGE, Garbage, IN_FLIGHT, Sent};
use super::grow::GROW_DATA;
use super::{Error, Gpu};
use crate::objc::Pool;

/// What came of a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// The card gave up on something, and the textures are gone. Nothing was shown. Call `Ui::resend` and render again,
    /// which makes the device again. When it wasn't lost, what's in `scene.atlas` and `scene.images` is done, see
    /// `Ui::sent`.
    pub lost: bool,
    /// The layer had nothing to draw into, or nobody sees the window. There's no hurry to draw the next frame.
    pub hidden: bool,
    /// There was no texture to draw into. Glyphs and pictures arrived, but the scene has to come once more.
    pub missed: bool,
    /// Steps that weren't drawn as asked because the app hasn't turned on what they need
    pub needs_blur: u32,
    pub needs_shader: u32,
    /// Pictures that came without [`Gpu::use_images`] and look rough when they're shown smaller
    pub needs_images: u32,
    pub draws: u32,
    /// Layers of the last frame that were used again
    pub reused: u32,
}

/// A layer that is being painted into, or the target of the frame at the bottom.
#[derive(Clone, Copy)]
pub(super) struct Layer {
    /// Index in `Gpu::layers`, or `None` for the frame's target
    pub(super) pool: Option<usize>,
    /// The part of the scene it shows
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) opacity: f32,
    pub(super) blur: f32,
    pub(super) clip: u32,
    pub(super) keep: u64,
    /// How the blur grows, see [`Step::Begin`]
    pub(super) by: u32,
    pub(super) kind: LayerKind,
}

impl Layer {
    pub(super) const DEFAULT: Self = Self {
        pool: None,
        x: 0,
        y: 0,
        w: 0,
        h: 0,
        opacity: 1.0,
        blur: 0.0,
        clip: 0,
        keep: 0,
        by: 0,
        kind: LayerKind::Own,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LayerKind {
    Own,
    /// Paints straight into what's below
    Through,
    /// Finished in an earlier frame
    Kept,
    /// Nothing of it can be seen
    Unseen,
}

/// Records of one kind in the frame's memory, where the renderer adds its own after the scene's.
struct Records<T> {
    at: *mut T,
    next: usize,
    room: usize,
}

impl<T> Default for Records<T> {
    fn default() -> Self {
        Self { at: null_mut(), next: 0, room: 0 }
    }
}

impl<T: Copy> Records<T> {
    /// Returns its index.
    fn push(&mut self, record: T) -> u32 {
        assert!(self.next < self.room);
        // SAFETY: there are `room` records in the buffer, which is mapped while a frame is recorded
        unsafe { self.at.add(self.next).write(record) };
        self.next += 1;
        self.next as u32 - 1
    }
}

/// What is only needed while a frame is recorded.
#[derive(Default)]
pub(super) struct Recording {
    pub(super) drawn: Drawn,
    pub(super) layers: Vec<Layer>,
    quads: Records<Quad>,
    data: Records<[f32; 4]>,
    /// Where the records are in the frame's buffer: quads, data, clips, xforms
    places: [usize; 4],
    scale: f32,
    /// What was set last, `None` in a new pass
    constants: Option<Constants>,
}

/// How many quads and entries of data a step may add
const STEP_QUADS: usize = 1;
const STEP_DATA: usize = 6;

/// What the oldest cards want the start of a buffer and rows of texels to be a multiple of
pub(super) const PLACE: usize = 256;

impl Gpu {
    /// Draws a scene and shows it. A scene of another size than the window's resizes first. After a failure that isn't a
    /// lost device nothing was drawn, and trying again with the same scene is fine.
    pub fn render(&mut self, scene: &Scene) -> Result<Drawn, Error> {
        self.come_back()?;
        let _pool = Pool::open();
        let result = self.draw_frame(scene);
        if self.commands.is_some() {
            // It failed on the way. What was recorded still runs, so that nothing waits for it for ever.
            self.submit();
        }
        self.done();
        let Some(why) = self.broken.take() else { return result };
        self.lose(why)?;
        Ok(Drawn { lost: true, ..Drawn::default() })
    }

    /// Lets go of everything after the card failed. The next frame makes it again. The second time within ten seconds is
    /// a failure, because then it's likely the renderer's or a shader's fault and would go on for ever.
    fn lose(&mut self, why: Error) -> Result<(), Error> {
        let now = Instant::now();
        let again = self.lost_at.is_some_and(|at| now - at < Duration::from_secs(10));
        self.losses += 1;
        self.lost_at = Some(now);
        self.let_go();
        if again { Err(why) } else { Ok(()) }
    }

    fn draw_frame(&mut self, scene: &Scene) -> Result<Drawn, Error> {
        let empty = scene.w == 0 || scene.h == 0;
        if empty && scene.images.is_empty() && scene.atlas.is_empty() {
            return Ok(Drawn::default());
        }
        self.resize(scene.w, scene.h)?;
        self.begin_commands()?;
        self.trim_pool();
        self.fill_buffer(scene)?;
        for change in &scene.images {
            self.change_image(change)?;
        }
        self.list_readable();
        if empty {
            // The glyphs and pictures only come once
            self.submit();
            return Ok(Drawn::default());
        }

        if self.layer.is_some() && !self.take_drawable() {
            // The window is covered or has no size. Pictures and glyphs did arrive.
            self.submit();
            return Ok(Drawn { hidden: true, missed: true, ..Drawn::default() });
        }
        self.frame.scale = scene.scale;
        self.frame.layers.clear();
        self.frame.layers.push(Layer { w: self.w as i32, h: self.h as i32, ..Layer::DEFAULT });
        let Color { r, g, b, a } = scene.clear;
        self.bind_layer(Some(Color { r: r * a, g: g * a, b: b * a, a }));
        for step in &scene.steps {
            self.draw_step(scene, step)?;
        }
        // Layers that were never ended still show
        while self.frame.layers.len() > 1 {
            self.end_layer()?;
        }
        self.present();
        self.frame.drawn.hidden = self.hidden;
        Ok(self.frame.drawn)
    }

    /// The next texture of the window's layer, if there is one.
    fn take_drawable(&mut self) -> bool {
        self.drawable = None;
        self.target = None;
        let Some(layer) = &self.layer else { return false };
        layer.set_with_window(self.with_window);
        self.drawable = layer.next_drawable();
        self.target = self.drawable.as_ref().and_then(|d| d.texture(self.w, self.h));
        self.target.is_some()
    }

    /// Sends the frame and has it shown when it's done, at the next refresh. Without a window it's only sent.
    fn present(&mut self) {
        self.stop_encoding();
        let commands = self.commands().clone();
        if let Some(drawable) = &self.drawable
            && !self.with_window
        {
            commands.present(drawable);
        }
        self.submit();
        if let Some(drawable) = &self.drawable
            && self.with_window
        {
            commands.wait_until_scheduled();
            drawable.present();
        }
    }

    /// Waits for the memory of the oldest frame and starts recording into it.
    pub(super) fn begin_commands(&mut self) -> Result<(), Error> {
        self.flight = (self.flight + 1) % IN_FLIGHT;
        self.wait_for(self.flights[self.flight].fence)?;
        self.collect();
        self.commands = Some(self.machine().queue.make_commands()?);
        self.frame.drawn = Drawn::default();
        Ok(())
    }

    /// The list being recorded.
    fn commands(&self) -> &Commands {
        self.commands.as_ref().expect("a list is being recorded")
    }

    /// Sends what was recorded to the card.
    pub(super) fn submit(&mut self) {
        self.stop_encoding();
        let Some(commands) = self.commands.take() else { return };
        commands.commit();
        self.fence_value += 1;
        self.sent.push_back(Sent { commands, fence: self.fence_value });
        self.flights[self.flight].fence = self.fence_value;
    }

    /// Waits until the card has drawn everything.
    pub fn finish(&mut self) -> Result<(), Error> {
        self.wait_idle()
    }

    // ---- The records ----

    /// Copies the scene's arrays into the frame's memory, and the new glyphs into the atlas.
    fn fill_buffer(&mut self, scene: &Scene) -> Result<(), Error> {
        let mut added = 0;
        let mut growing = 0;
        for step in &scene.steps {
            let by = match *step {
                Step::Begin { by, .. } | Step::Backdrop { by, .. } => by,
                Step::Custom { behind: true, .. } => 0,
                _ => continue,
            };
            added += 1;
            growing += usize::from(by != 0);
        }
        // Every part has at least one entry, so that nothing bound begins at the end of the buffer
        let place = |bytes: usize| (bytes + size_of::<Quad>()).next_multiple_of(PLACE);
        let quads_room = scene.quads.len() + added * STEP_QUADS;
        let data_room = scene.data.len() + added * STEP_DATA + growing * GROW_DATA;
        let xforms_at = place(size_of_val(&scene.clips[..]));
        let quads_at = xforms_at + place(size_of_val(&scene.xforms[..]));
        let data_at = quads_at + place(quads_room * size_of::<Quad>());
        let glyphs_at = data_at + place(data_room * size_of::<[f32; 4]>());
        self.reserve(glyphs_at + super::image::patch_bytes(&scene.atlas))?;

        // Taken out for as long as it's filled
        let buffer = self.flights[self.flight].buffer.take().expect("it was just made");
        buffer.write(0, &scene.clips);
        buffer.write(xforms_at, &scene.xforms);
        buffer.write(quads_at, &scene.quads);
        buffer.write(data_at, &scene.data);
        self.frame.places = [quads_at, data_at, 0, xforms_at];
        self.frame.quads =
            Records { at: buffer.place(quads_at, quads_room), next: scene.quads.len(), room: quads_room };
        self.frame.data = Records { at: buffer.place(data_at, data_room), next: scene.data.len(), room: data_room };
        let put = self.put_glyphs(&scene.atlas, &buffer, glyphs_at);
        self.flights[self.flight].buffer = Some(buffer);
        put
    }

    /// Makes the frame's memory big enough.
    fn reserve(&mut self, size: usize) -> Result<(), Error> {
        let i = self.flight;
        if self.flights[i].buffer.as_ref().is_some_and(|b| b.size >= size) {
            return Ok(());
        }
        let room = (size * 3 / 2).max(1 << 18).next_multiple_of(1 << 16);
        // The card is done with this frame's old memory
        self.flights[i].buffer = None;
        self.flights[i].buffer = Some(self.device().make_buffer(room)?);
        Ok(())
    }

    /// Adds a quad of the renderer's own and returns its index.
    pub(super) fn add_quad(&mut self, q: Quad) -> u32 {
        self.frame.quads.push(q)
    }

    pub(super) fn add_data(&mut self, x: [f32; 4]) -> u32 {
        self.frame.data.push(x)
    }

    /// The index of what [`Gpu::add_data`] adds next.
    pub(super) fn next_data(&self) -> u32 {
        self.frame.data.next as u32
    }

    // ---- Passes and commands ----

    /// Ends the pass or the copying that is going on.
    pub(super) fn stop_encoding(&mut self) {
        match std::mem::take(&mut self.encoding) {
            Encoding::Nothing => {}
            Encoding::Painting(painter) => painter.end(),
            Encoding::Copying(copier) => copier.end(),
        }
    }

    /// Draws into `w` by `h` pixels of a texture from now on.
    pub(super) fn begin_pass(&mut self, t: &Texture, level: u32, w: u32, h: u32, load: Load) {
        self.stop_encoding();
        self.encoding = Encoding::Painting(self.commands().paint(t, level, w, h, load));
        self.frame.constants = None;
    }

    /// Fills a new texture with nothing. Metal doesn't promise that it's empty.
    pub(super) fn clear_texture(&mut self, t: &Texture) {
        self.begin_pass(t, 0, t.w, t.h, Load::Clear(CLEAR));
        self.stop_encoding();
    }

    /// What draws into the texture of the last [`Gpu::begin_pass`].
    pub(super) fn painter(&self) -> &Painter {
        match &self.encoding {
            Encoding::Painting(painter) => painter,
            _ => panic!("nothing is being painted into"),
        }
    }

    /// What copies from here on.
    pub(super) fn copier(&mut self) -> &Copier {
        if !matches!(self.encoding, Encoding::Copying(_)) {
            self.stop_encoding();
            self.encoding = Encoding::Copying(self.commands().copy());
        }
        match &self.encoding {
            Encoding::Copying(copier) => copier,
            _ => unreachable!(),
        }
    }

    pub(super) fn set_constants(&mut self, c: Constants) {
        self.painter().set_constants(&c);
        self.frame.constants = Some(c);
    }

    pub(super) fn set_main_pipeline(&self) {
        self.painter().set_pipeline(&self.machine().main);
    }

    /// `vertices` is 4 for quads and 3 for the triangle over everything. The first quad is in the constants.
    pub(super) fn draw(&mut self, vertices: u64, count: u32) {
        self.painter().draw(vertices, count);
        self.frame.drawn.draws += 1;
    }

    pub(super) fn top_layer(&self) -> Layer {
        *self.frame.layers.last().expect("the target is always there")
    }

    /// Nothing is painted into the innermost layer.
    pub(super) fn is_unseen(&self) -> bool {
        matches!(self.top_layer().kind, LayerKind::Unseen | LayerKind::Kept)
    }

    /// The texture of the innermost layer.
    pub(super) fn layer_texture(&self) -> Texture {
        match self.top_layer().pool {
            Some(i) => self.pooled(i).texture.clone(),
            None => self.target.clone().expect("there's a target while a frame is drawn"),
        }
    }

    /// Goes on painting into the innermost layer with the main pipeline, after filling it if there's a color.
    pub(super) fn bind_layer(&mut self, clear: Option<Color>) {
        if self.is_unseen() {
            return;
        }
        let l = self.top_layer();
        let t = self.layer_texture();
        self.begin_pass(&t, 0, l.w as u32, l.h as u32, clear.map_or(Load::Keep, Load::Clear));
        self.set_main_pipeline();
        let painter = self.painter();
        let buffer = self.flights[self.flight].buffer.as_ref().expect("the frame's records are there");
        for (i, at) in (1..).zip(self.frame.places) {
            painter.set_buffer(i, buffer, at);
        }
        painter.set_buffer(5, &self.machine().table, 0);
        // SAFETY: the list is made for every frame, and nothing is released while one is recorded
        unsafe { painter.use_textures(&self.readable) };
        self.set_constants(self.constants(0, 0));
    }

    /// The atlas, the pictures and the empty texture. Layers are announced where they are drawn.
    fn list_readable(&mut self) {
        self.readable.clear();
        self.readable.push(self.machine().nothing.obj());
        let pictures = self.images.iter().flatten();
        self.readable.extend(self.gray.iter().chain(&self.color).chain(pictures).map(Texture::obj));
        // One that was dropped just now is still there for this frame
        for r in &self.retired {
            if let Garbage::Texture(t) = &r.what
                && t.slot >= FIRST_IMAGE
                && r.fence > self.fence_value
            {
                self.readable.push(t.obj());
            }
        }
    }

    pub(super) fn constants(&self, first: u32, numbers: u32) -> Constants {
        let l = self.top_layer();
        Constants {
            origin: [l.x as f32, l.y as f32],
            scale: [2.0 / l.w as f32, -2.0 / l.h as f32],
            first,
            numbers,
            px: self.frame.scale,
            contrast: self.contrast,
            gamma: self.gamma,
            pad: [0.0; 4],
        }
    }

    pub(super) fn draw_quads(&mut self, first: u32, count: u32) {
        if count == 0 || self.is_unseen() {
            return;
        }
        let c = self.frame.constants.expect("a layer is bound with constants");
        if c.first != first {
            self.set_constants(Constants { first, ..c });
        }
        self.draw(4, count);
    }

    fn draw_step(&mut self, scene: &Scene, step: &Step) -> Result<(), Error> {
        match *step {
            Step::Quads { first, count } => {
                self.draw_quads(first, count);
                Ok(())
            }
            Step::Custom { quad, shader, data, rows, count, behind, reach } => {
                // `pad` as shaders/custom_head.metal reads it
                let pad = [(data + rows) as f32, count as f32, 0.0, rows as f32];
                let c = Constants { pad, ..self.constants(quad, data) };
                self.draw_custom(scene, shader, c, if behind { reach } else { -1.0 })
            }
            Step::Begin { bounds, opacity, blur, clip, keep, by } => {
                self.begin_layer(bounds, Layer { opacity, blur, clip, keep, by, ..Layer::DEFAULT })
            }
            Step::End => self.end_layer(),
            Step::Backdrop { quad, blur, by } => self.blur_behind(scene, quad, blur, by),
        }
    }

    // ---- Reading back ----

    /// The last frame drawn as RGBA, 4 bytes a pixel from the top left, premultiplied. Waits for the card. With a window
    /// it has to come right after [`Gpu::render`], because the display gets the texture back.
    pub fn read_back(&mut self) -> Result<Vec<u8>, Error> {
        let t = self.target.clone().ok_or(Error::new("reading before something was drawn"))?;
        let _pool = Pool::open();
        let row = t.w as usize * 4;
        let pitch = row.next_multiple_of(PLACE);
        let mut buffer = self.device().make_buffer(pitch * t.h as usize)?;
        self.begin_commands()?;
        self.copier().read(&t, &buffer, pitch);
        self.submit();
        self.wait_idle()?;
        let mut out = Vec::with_capacity(row * t.h as usize);
        for line in buffer.bytes().chunks_exact(pitch) {
            out.extend(line[..row].as_chunks().0.iter().flat_map(|&[b, g, r, a]: &[u8; 4]| [r, g, b, a]));
        }
        Ok(out)
    }

    // ---- Text ----

    /// DirectWrite's correction for gray text: `gamma` from 1 to 2.2 and `contrast` from 0 to 1. Until this is called
    /// it's 1.8 and 1, as on Windows. 1 and 0 leave the coverage as it is, which is how the system's own text looks.
    pub fn set_text(&mut self, gamma: f32, contrast: f32) {
        self.gamma = gamma_numbers(gamma);
        self.contrast = contrast;
    }
}

/// From Windows Terminal's dwrite_helpers.cpp, MIT License, Microsoft. For gamma 1.0, 1.1 and so on to 2.2.
const GAMMAS: [[f32; 4]; 13] = [
    [0.0, 0.0, 0.0, 0.0],
    [0.0166, -0.0807, 0.2227, -0.0751],
    [0.0350, -0.1760, 0.4325, -0.1370],
    [0.0543, -0.2821, 0.6302, -0.1876],
    [0.0739, -0.3963, 0.8167, -0.2287],
    [0.0933, -0.5161, 0.9926, -0.2616],
    [0.1121, -0.6395, 1.1588, -0.2877],
    [0.1300, -0.7649, 1.3159, -0.3080],
    [0.1469, -0.8911, 1.4644, -0.3234],
    [0.1627, -1.0170, 1.6051, -0.3347],
    [0.1773, -1.1420, 1.7385, -0.3426],
    [0.1908, -1.2652, 1.8650, -0.3476],
    [0.2031, -1.3864, 1.9851, -0.3501],
];

pub(super) fn gamma_numbers(gamma: f32) -> [f32; 4] {
    let i = ((gamma.clamp(1.0, 2.2) - 1.0) * 10.0 + 0.5) as usize;
    let g = GAMMAS[i.min(12)];
    // The table is for bytes divided by 256 instead of 255, once and squared
    let odd = 65536.0 / 65025.0;
    let even = 256.0 / 255.0;
    [g[0] * odd, g[1] * even, g[2] * odd, g[3] * even]
}
