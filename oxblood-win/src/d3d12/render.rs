//! Turns a [`Scene`] into one list of commands. The arrays are copied as they are, then the steps are walked in order.

use std::time::{Duration, Instant};

use oxblood_core::{Color, Quad, Scene, Step};

use super::api as dx;
use super::api::State;
use super::gpu::{Card, IN_FLIGHT, Texture};
use super::grow::GROW_DATA;
use super::image::patch_bytes;
use super::memory::{Download, PITCH, Upload};
use super::{Failed, Gpu};
use crate::win32::Box32;

/// What came of a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// The card was lost, and its textures with it. Nothing was shown. Call `Ui::resend` and render again, which makes
    /// the device again. A program with several windows has to render all of them, because they share the lost device.
    /// When it wasn't lost, what's in `scene.atlas` and `scene.images` is done, see `Ui::sent`.
    pub lost: bool,
    /// Nobody sees the window, so there's no hurry to draw the next frame
    pub hidden: bool,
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
    /// Index in [`Gpu::pool`], or `None` for the frame's target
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

/// `struct Frame` in shaders/common.hlsl, 64 bytes.
#[derive(Clone, Copy)]
#[repr(C)]
pub(super) struct Constants {
    pub(super) origin: [f32; 2],
    pub(super) scale: [f32; 2],
    pub(super) first: u32,
    pub(super) numbers: u32,
    pub(super) px: f32,
    pub(super) contrast: f32,
    pub(super) gamma: [f32; 4],
    pub(super) pad: [f32; 4],
}

impl Constants {
    pub(super) const DEFAULT: Self = Self {
        origin: [0.0; 2],
        scale: [0.0; 2],
        first: 0,
        numbers: 0,
        px: 1.0,
        contrast: 0.0,
        gamma: [0.0; 4],
        pad: [0.0; 4],
    };
}

/// Records of one kind in the frame's memory, where the renderer adds its own after the scene's.
#[derive(Clone, Copy, Default)]
struct Records {
    /// Where they begin for the CPU
    at: usize,
    /// And for the card
    address: u64,
    next: usize,
    room: usize,
}

impl Records {
    /// Returns its index.
    fn push<T: Copy>(&mut self, to: &Upload, record: T) -> u32 {
        assert!(self.next < self.room);
        to.write(self.at + self.next * size_of::<T>(), &[record]);
        self.next += 1;
        self.next as u32 - 1
    }
}

/// What is only needed while a frame is recorded.
#[derive(Default)]
pub(super) struct Recording {
    pub(super) drawn: Drawn,
    pub(super) layers: Vec<Layer>,
    quads: Records,
    data: Records,
    /// Where the card finds them
    clips: u64,
    xforms: u64,
    scale: f32,
}

/// How many quads and entries of data a step may add
const STEP_QUADS: usize = 1;
const STEP_DATA: usize = 6;

/// Rows of texels begin at a multiple of [`PITCH`] in a buffer, and the first one at one of this.
pub(super) const ROWS: usize = 512;

/// A second loss within this time goes on without the card.
const LOST_AGAIN: Duration = Duration::from_secs(10);
/// How long another window may take to let go of a lost device
const SHARED_LOSS: Duration = Duration::from_secs(3);

impl Gpu {
    /// Draws a scene and shows it. A scene of another size than the window's resizes first. After a failure that isn't a
    /// lost device nothing was drawn, and trying again with the same scene is fine.
    pub fn render(&mut self, scene: &Scene) -> Result<Drawn, Failed> {
        let lost = Drawn { lost: true, ..Drawn::default() };
        if self.device.is_none() && !self.come_back()? {
            return Ok(lost);
        }
        let e = match self.draw_frame(scene) {
            Ok(drawn) => return Ok(drawn),
            Err(e) => e,
        };
        // What was recorded still runs, so that every texture is in the state it's noted to be in
        let sent = !self.recording || self.submit().is_ok();
        if sent && !matches!(e.code, dx::REMOVED | dx::RESET | dx::HUNG) && !self.device().is_gone() {
            return Err(e);
        }
        self.lose();
        Ok(lost)
    }

    /// Lets go of a lost device. The next frame makes a new one.
    pub(super) fn lose(&mut self) {
        let now = Instant::now();
        if self.lost_at.is_some_and(|at| now - at < LOST_AGAIN) {
            self.options.card = Card::Warp;
        }
        self.losses += 1;
        self.lost_at = Some(now);
        self.let_go();
    }

    /// Makes the device again after a loss. False when Windows still hands out the lost one, because a program only has
    /// one for each card, and another window hasn't let go of it yet.
    pub(super) fn come_back(&mut self) -> Result<bool, Failed> {
        if self.build().is_ok() {
            return Ok(true);
        }
        let gone = self.device.as_ref().is_some_and(|d| d.is_gone());
        self.let_go();
        if gone && self.lost_at.is_some_and(|at| at.elapsed() < SHARED_LOSS) {
            return Ok(false);
        }
        self.options.card = Card::Warp;
        self.build().inspect_err(|_| self.let_go())?;
        Ok(true)
    }

    fn draw_frame(&mut self, scene: &Scene) -> Result<Drawn, Failed> {
        let empty = scene.w == 0 || scene.h == 0;
        if empty && scene.images.is_empty() && scene.atlas.is_empty() {
            return Ok(Drawn::default());
        }
        self.resize(scene.w, scene.h)?;
        self.overlay.blank = false;
        self.begin_commands()?;
        self.trim_pool();
        self.fill_buffer(scene)?;
        for change in &scene.images {
            self.change_image(change)?;
        }
        if empty {
            // The glyphs and pictures only come once
            self.submit()?;
            return Ok(self.frame.drawn);
        }

        let target = self.chain.as_ref().map_or(0, |c| c.current());
        self.drawn = target;
        self.show_behind(scene.clear);
        self.target_state(State::TARGET);
        let all = Box32 { l: 0, t: 0, r: self.w as i32, b: self.h as i32 };
        let Color { r, g, b, a } = scene.clear;
        self.device().clear(self.targets[target].target(), Color { r: r * a, g: g * a, b: b * a, a }, all);

        self.frame.scale = scene.scale;
        self.frame.layers.clear();
        self.frame.layers.push(Layer { w: all.r, h: all.b, ..Layer::DEFAULT });
        self.bind_layer();
        for step in &scene.steps {
            self.draw_step(scene, step)?;
        }
        // Layers that were never ended still show
        while self.frame.layers.len() > 1 {
            self.end_layer()?;
        }

        if self.chain.is_some() {
            self.target_state(State::PRESENT);
        }
        if self.is_dragged() {
            self.draw_overlay(true)?;
        }
        self.submit()?;
        if self.is_dragged() {
            self.overlay.waited = !self.presented;
            self.present_overlay()?;
            self.presented = true;
        }
        if let Some(chain) = &self.chain {
            self.frame.drawn.hidden = !chain.present()?;
            self.presented = true;
        }
        Ok(self.frame.drawn)
    }

    /// Gets the frame's target ready for something else.
    fn target_state(&mut self, state: State) {
        let t = &self.targets[self.drawn];
        self.device().barrier(&t.object, t.state, state);
        self.targets[self.drawn].state = state;
    }

    /// Waits for the memory of the oldest frame and starts recording into it.
    pub(super) fn begin_commands(&mut self) -> Result<(), Failed> {
        self.flight = (self.flight + 1) % IN_FLIGHT;
        let f = &self.flights[self.flight];
        self.wait_for(f.fence)?;
        if f.timed
            && let Some(times) = &f.times
        {
            let ticks = times.read(|bytes| {
                let [from, to] = [0, 8].map(|at| u64::from_ne_bytes(std::array::from_fn(|i| bytes[at + i])));
                to.wrapping_sub(from)
            })?;
            self.gpu_ms = self.device().ms(ticks);
        }
        self.collect();
        self.start_list()?;
        self.device().begin_time(self.flight);
        self.frame.drawn = Drawn::default();
        Ok(())
    }

    /// Empties the list of the frame, which the card has to be done with.
    fn start_list(&mut self) -> Result<(), Failed> {
        self.device().start_list(self.flight)?;
        self.recording = true;
        Ok(())
    }

    /// Sends what was recorded so far, waits for it and goes on with the same frame. That frees what was retired in it.
    pub(super) fn send_part(&mut self) -> Result<(), Failed> {
        self.send_list()?;
        self.wait_for(self.fence_value)?;
        self.collect();
        self.start_list()
    }

    /// Sends what was recorded to the card.
    pub(super) fn submit(&mut self) -> Result<(), Failed> {
        let i = self.flight;
        if let Some(times) = &self.flights[i].times {
            let timed = self.device().end_time(i, &times.object);
            self.flights[i].timed = timed;
        }
        self.send_list()
    }

    fn send_list(&mut self) -> Result<(), Failed> {
        self.recording = false;
        self.device().send_list()?;
        self.signal()?;
        self.flights[self.flight].fence = self.fence_value;
        Ok(())
    }

    /// The strip that shows for a moment while a window grows has the scene's background.
    fn show_behind(&mut self, c: Color) {
        let Some(chain) = &self.chain else { return };
        let color = Some([c.r, c.g, c.b, c.a]);
        if self.background != color {
            chain.object.set_background_color(&c);
            self.background = color;
        }
    }

    // ---- The records ----

    /// Copies the scene's arrays into the frame's memory, and the new glyphs into the atlas.
    fn fill_buffer(&mut self, scene: &Scene) -> Result<(), Failed> {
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
        let place = |bytes: usize| bytes.next_multiple_of(256);
        let quads_room = scene.quads.len() + added * STEP_QUADS;
        let data_room = scene.data.len() + added * STEP_DATA + growing * GROW_DATA;
        let xforms_at = place(size_of_val(&scene.clips[..]));
        let quads_at = xforms_at + place(size_of_val(&scene.xforms[..]));
        let data_at = quads_at + place(quads_room * size_of::<Quad>());
        let glyphs_at = (data_at + data_room * size_of::<[f32; 4]>()).next_multiple_of(ROWS);
        self.reserve(glyphs_at + patch_bytes(&scene.atlas) + ROWS)?;

        let buffer = self.flights[self.flight].records();
        buffer.write(0, &scene.clips);
        buffer.write(xforms_at, &scene.xforms);
        buffer.write(quads_at, &scene.quads);
        buffer.write(data_at, &scene.data);
        let card = buffer.address();
        let records = |at: usize, next: usize, room: usize| Records { at, address: card + at as u64, next, room };
        self.frame.clips = card;
        self.frame.xforms = card + xforms_at as u64;
        self.frame.quads = records(quads_at, scene.quads.len(), quads_room);
        self.frame.data = records(data_at, scene.data.len(), data_room);
        self.put_glyphs(&scene.atlas, glyphs_at)
    }

    /// Makes the frame's memory big enough.
    fn reserve(&mut self, size: usize) -> Result<(), Failed> {
        let i = self.flight;
        if self.flights[i].buffer.as_ref().is_some_and(|b| b.size >= size) {
            return Ok(());
        }
        let room = (size * 3 / 2).max(1 << 18).next_multiple_of(1 << 16);
        // The card is done with this frame's old memory
        self.flights[i].buffer = None;
        self.flights[i].buffer = Some(Upload::new(self.device(), room)?);
        Ok(())
    }

    /// Adds a quad of the renderer's own and returns its index.
    pub(super) fn add_quad(&mut self, q: Quad) -> u32 {
        self.frame.quads.push(self.flights[self.flight].records(), q)
    }

    pub(super) fn add_data(&mut self, x: [f32; 4]) -> u32 {
        self.frame.data.push(self.flights[self.flight].records(), x)
    }

    /// The index of what [`Gpu::add_data`] adds next.
    pub(super) fn next_data(&self) -> u32 {
        self.frame.data.next as u32
    }

    // ---- Commands ----

    /// `vertices` is 4 for quads and 3 for the triangle over everything. The first quad is in the constants.
    pub(super) fn draw(&mut self, vertices: u32, count: u32) {
        self.device().draw(vertices, count);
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
    pub(super) fn layer_texture(&self) -> &Texture {
        self.top_layer().pool.map_or_else(|| &self.targets[self.drawn], |i| self.pool[i].texture())
    }

    /// Goes on painting into the innermost layer with the main pipeline.
    pub(super) fn bind_layer(&self) {
        if self.is_unseen() {
            return;
        }
        let l = self.top_layer();
        let d = self.device();
        d.set_target(self.layer_texture().target(), l.w as u32, l.h as u32);
        d.set_pipeline(self.pipelines.main.as_ref());
        d.set_records(1, self.frame.quads.address);
        d.set_records(2, self.frame.data.address);
        d.set_records(3, self.frame.clips);
        d.set_records(4, self.frame.xforms);
        d.list.ia_set_primitive_topology(dx::TRIANGLE_STRIP);
        d.set_constants(&self.constants(0, 0));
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
        // Nothing else changes
        self.device().set_first(first);
        self.draw(4, count);
    }

    fn draw_step(&mut self, scene: &Scene, step: &Step) -> Result<(), Failed> {
        match *step {
            Step::Quads { first, count } => {
                self.draw_quads(first, count);
                Ok(())
            }
            Step::Custom { quad, shader, data, rows, count, behind, reach } => {
                // `pad` as shaders/custom.hlsl reads it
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

    /// Waits until the card has drawn everything.
    pub fn finish(&mut self) -> Result<(), Failed> {
        if self.device.is_none() { Ok(()) } else { self.wait_for(self.fence_value) }
    }

    // ---- Reading back ----

    /// The last frame drawn as RGBA, 4 bytes a pixel from the top left, premultiplied. Waits for the card.
    pub fn read_back(&mut self) -> Result<Vec<u8>, Failed> {
        if self.device.is_none() || self.targets.len() <= self.drawn {
            return Err(Failed { code: dx::REMOVED, what: "reading what's gone" });
        }
        self.begin_commands()?;
        let t = &self.targets[self.drawn];
        self.device().barrier(&t.object, t.state, State::COPY_SOURCE);
        let copy = self.ask_part(t, Box32 { l: 0, t: 0, r: t.w as i32, b: t.h as i32 });
        self.device().barrier(&t.object, State::COPY_SOURCE, t.state);
        let row = t.w as usize * 4;
        // The list has to be sent in any case, because the states above are as noted only then
        self.submit()?;
        self.wait_for(self.fence_value)?;
        let mut out = copy?.rows(row)?;
        for pixel in out.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        Ok(out)
    }

    /// Copies a part of a texture of 4 bytes a pixel to where the CPU can read it once the card is done.
    pub(super) fn ask_part(&self, from: &Texture, part: Box32) -> Result<Download, Failed> {
        let [l, t, r, b] = [part.l, part.t, part.r, part.b].map(|x| x as u32);
        let (w, h) = (r - l, b - t);
        let pitch = (w as usize * 4).next_multiple_of(PITCH);
        let to = Download::new(self.device(), pitch * h as usize)?;
        let place = dx::TextureCopyLocation {
            resource: &*to.object,
            kind: 1,
            format: from.format,
            w,
            h,
            depth: 1,
            pitch: pitch as u32,
            ..dx::TextureCopyLocation::DEFAULT
        };
        self.device().copy(&place, [0, 0], &from.place(), &dx::Box3 { l, t, r, b, ..dx::Box3::DEFAULT });
        Ok(to)
    }

    // ---- Text ----

    /// DirectWrite's correction for gray text: `gamma` from 1 to 2.2 and `contrast` from 0 to 1. The system's numbers
    /// come from its fonts. Until then it's 1.8 and 1, the usual ones.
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
