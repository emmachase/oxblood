//! Turns a [`Scene`] into one list of commands. The arrays are copied as they are, then the steps are walked in order.

use std::ptr::{from_ref, null, null_mut};
use std::time::{Duration, Instant};

use oxblood_core::{Color, Quad, Scene, Step};

use super::api as vk;
use super::gpu::{Garbage, IN_FLIGHT, State, Texture};
use super::grow::GROW_DATA;
use super::memory::Buffer;
use super::{Card, Error, Gpu, check};

/// What came of a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// The card was lost, and its textures with it. Nothing was shown. Call `Ui::resend` and render again, which makes
    /// the device again.
    /// When it wasn't lost, what's in `scene.atlas` and `scene.images` is done, see `Ui::sent`.
    pub lost: bool,
    /// The compositor still has all of the window's images, or the window changed. This frame wasn't shown, so the scene
    /// has to be rendered once more, also when it stays the same.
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
    /// Index in [`Gpu::layers`], or `None` for the frame's target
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
    scale: f32,
    /// The pixels of the frame's new pictures, and how much of it is used
    pub(super) pictures: Buffer,
    pub(super) pictures_used: usize,
}

/// How many quads and entries of data a step may add
const STEP_QUADS: usize = 1;
const STEP_DATA: usize = 6;

/// What the offsets of storage buffers are always a multiple of
const PLACE: usize = 256;

fn is_lost(code: i32) -> bool {
    code == vk::DEVICE_LOST || code == vk::SURFACE_LOST
}

/// # Safety
///
/// `to` has to have room for all of `from`.
unsafe fn copy<T: Copy>(from: &[T], to: *mut u8) {
    // SAFETY: the caller promises it, and mapped memory is nobody's slice
    unsafe { to.copy_from_nonoverlapping(from.as_ptr().cast(), size_of_val(from)) }
}

impl Gpu {
    /// Draws a scene and shows it. A scene of another size than the window's resizes first. After a failure that isn't a
    /// lost device nothing was drawn, and trying again with the same scene is fine.
    pub fn render(&mut self, scene: &Scene) -> Result<Drawn, Error> {
        if self.device.is_none() {
            self.come_back()?;
        }
        let e = match self.draw_frame(scene) {
            Ok(drawn) => return Ok(drawn),
            Err(e) => e,
        };
        // What was recorded still runs, so that every texture is in the state it's noted to be in
        let sent = !self.recording || self.submit().is_ok();
        if sent && !is_lost(e.code) {
            return Err(e);
        }
        self.lose();
        Ok(Drawn { lost: true, ..Drawn::default() })
    }

    /// Lets go of a lost device. The next frame makes a new one. The second loss within ten seconds goes on without the
    /// card.
    pub(super) fn lose(&mut self) {
        let now = Instant::now();
        if self.lost_at.is_some_and(|at| now - at < Duration::from_secs(10)) {
            self.options.card = Card::Software;
        }
        self.losses += 1;
        self.lost_at = Some(now);
        self.let_go();
    }

    /// Makes the device again after a loss, on the CPU if the card doesn't come back.
    pub(super) fn come_back(&mut self) -> Result<(), Error> {
        if self.build().is_ok() {
            return Ok(());
        }
        self.let_go();
        self.options.card = Card::Software;
        self.build().inspect_err(|_| self.let_go())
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
        self.change_images(&scene.images)?;
        if empty {
            // The glyphs and pictures only come once
            self.submit()?;
            return Ok(self.frame.drawn);
        }

        let image = if self.window.is_some() { self.take_image()? } else { Some(0) };
        let Some(target) = image else {
            // The glyphs and pictures are there, and the rest comes when there's room for it
            self.submit()?;
            return Ok(Drawn { hidden: true, ..self.frame.drawn });
        };
        self.drawn = target;
        self.target_state(target, State::Target);

        self.frame.scale = scene.scale;
        self.frame.layers.clear();
        self.frame.layers.push(Layer { w: self.w as i32, h: self.h as i32, ..Layer::DEFAULT });
        self.bind_layer();
        let Color { r, g, b, a } = scene.clear;
        self.clear_target([r * a, g * a, b * a, a], self.w, self.h);
        for step in &scene.steps {
            self.draw_step(scene, step)?;
        }
        // Layers that were never ended still show
        while self.frame.layers.len() > 1 {
            self.end_layer()?;
        }

        if self.window.is_none() {
            self.submit()?;
            return Ok(self.frame.drawn);
        }
        self.target_state(target, State::Present);
        self.submit_painted(Some(self.swap.painted[target]))?;
        if !self.show_image(target)? {
            self.frame.drawn.hidden = true;
        }
        Ok(self.frame.drawn)
    }

    fn target_state(&mut self, i: usize, state: State) {
        let t = self.targets[i];
        self.barrier(&t, state);
        self.targets[i].state = state;
    }

    /// Changes the size. Do this before rendering a scene of another size, or let [`Gpu::render`] do it.
    pub fn resize(&mut self, w: u32, h: u32) -> Result<(), Error> {
        if w == 0 || h == 0 || (w == self.w && h == self.h) {
            return Ok(());
        }
        // What comes back after a loss has the new size
        if let Some(d) = &self.device {
            if w > d.most_pixels || h > d.most_pixels {
                return Err(Error { code: 0, what: format!("making a picture of {w} x {h} pixels").into() });
            }
            if self.window.is_some() {
                // With the next frame, which waits for the old images
                self.swap.stale = true;
                self.swap.held = None;
            } else {
                let t = self.make_texture(w, h, 1, self.format, true)?;
                for old in std::mem::replace(&mut self.targets, vec![t]) {
                    self.retire(Garbage::Texture(old));
                }
            }
        }
        self.w = w;
        self.h = h;
        Ok(())
    }

    /// Whether the window can't be drawn into. Vulkan can't say, so the answer is always no. On Wayland the compositor
    /// says so by not asking for frames.
    pub fn is_hidden(&self) -> bool {
        false
    }

    /// Waits for the memory of the oldest frame and starts recording into it.
    pub(super) fn begin_commands(&mut self) -> Result<(), Error> {
        self.flight = (self.flight + 1) % IN_FLIGHT;
        let f = self.flights[self.flight];
        self.wait_for(f.fence)?;
        if f.timed {
            self.gpu_ms = self.read_times();
        }
        self.collect();
        self.start_list()?;
        if self.queries != vk::QueryPool::NULL {
            let first = self.flight as u32 * 2;
            let d = self.device();
            // SAFETY: the list is being recorded, and the card is done with these two of the queries
            unsafe {
                (d.fns.cmd_reset_query_pool)(self.list, self.queries, first, 2);
                (d.fns.cmd_write_timestamp)(self.list, vk::STAGE_TOP, self.queries, first);
            }
        }
        self.frame.drawn = Drawn::default();
        Ok(())
    }

    /// Empties the list of the frame, which the card has to be done with.
    fn start_list(&mut self) -> Result<(), Error> {
        let f = self.flights[self.flight];
        let d = self.device();
        // SAFETY: the card is done with the list, the only one of the pool
        unsafe {
            check((d.fns.reset_command_pool)(d.handle, f.pool, 0), "vkResetCommandPool")?;
            let begun = (d.fns.begin_command_buffer)(f.list, &vk::CommandBufferBeginInfo::DEFAULT);
            check(begun, "vkBeginCommandBuffer")?;
        }
        self.list = f.list;
        self.recording = true;
        self.in_pass = false;
        Ok(())
    }

    /// Sends what was recorded so far, waits for it and goes on with the same frame. That frees what was retired in it,
    /// except for the pixels of its pictures.
    pub(super) fn send_part(&mut self) -> Result<(), Error> {
        self.send_list(None)?;
        for r in &mut self.retired {
            if matches!(r.what, Garbage::Buffer(b) if b.object == self.frame.pictures.object) {
                r.fence = self.fence_value + 1;
            }
        }
        self.wait_for(self.fence_value)?;
        self.collect();
        self.start_list()?;
        self.bind_sets();
        Ok(())
    }

    /// Sends what was recorded to the card.
    pub(super) fn submit(&mut self) -> Result<(), Error> {
        self.submit_painted(None)
    }

    /// The same, and signals the semaphore `painted`.
    fn submit_painted(&mut self, painted: Option<vk::Semaphore>) -> Result<(), Error> {
        self.leave_pass();
        if self.queries != vk::QueryPool::NULL {
            let d = self.device();
            // SAFETY: the list is being recorded
            unsafe {
                (d.fns.cmd_write_timestamp)(self.list, vk::STAGE_END, self.queries, self.flight as u32 * 2 + 1);
            }
            self.flights[self.flight].timed = true;
        }
        self.send_list(painted)
    }

    fn send_list(&mut self, painted: Option<vk::Semaphore>) -> Result<(), Error> {
        self.recording = false;
        self.leave_pass();
        let d = self.device();
        // SAFETY: the list is being recorded, and no pass is open
        check(unsafe { (d.fns.end_command_buffer)(self.list) }, "vkEndCommandBuffer")?;
        let value = self.fence_value + 1;
        let signals = [self.fence, painted.unwrap_or_default()];
        let signal_count = 1 + u32::from(painted.is_some());
        // Only the semaphore that counts looks at its value
        let values = [value, 0];
        let numbers = vk::TimelineSemaphoreSubmitInfo {
            signal_count,
            signals: values.as_ptr(),
            ..vk::TimelineSemaphoreSubmitInfo::DEFAULT
        };
        let info = vk::SubmitInfo {
            next: from_ref(&numbers).cast(),
            wait_count: self.swap.fresh.into(),
            waits: &self.flights[self.flight].acquired,
            wait_stages: &vk::STAGE_TARGET,
            lists: &self.list,
            signal_count,
            signals: signals.as_ptr(),
            ..vk::SubmitInfo::DEFAULT
        };
        // SAFETY: all that `info` points at lives until the call returns, and what the list uses isn't freed before it
        // is done
        check(unsafe { (d.fns.queue_submit)(d.queue, 1, &info, vk::Fence::NULL) }, "vkQueueSubmit")?;
        self.swap.fresh = false;
        self.fence_value = value;
        self.flights[self.flight].fence = value;
        Ok(())
    }

    fn read_times(&self) -> f32 {
        let d = self.device();
        let mut out = [0u64; 2];
        let first = self.flight as u32 * 2;
        let to = out.as_mut_ptr().cast();
        // 1 is VK_QUERY_RESULT_64_BIT
        // SAFETY: there's room for two numbers of 8 bytes
        let got =
            unsafe { (d.fns.get_query_pool_results)(d.handle, self.queries, first, 2, size_of_val(&out), to, 8, 1) };
        if got != 0 {
            return 0.0;
        }
        out[1].wrapping_sub(out[0]) as f32 * d.ns_per_tick / 1e6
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
        // None of the four may be empty
        let place = |bytes: usize| (bytes + 1).next_multiple_of(PLACE);
        let quads_room = size_of_val(&scene.quads[..]) + added * STEP_QUADS * size_of::<Quad>();
        let data_room =
            size_of_val(&scene.data[..]) + (added * STEP_DATA + growing * GROW_DATA) * size_of::<[f32; 4]>();
        let xforms_at = place(size_of_val(&scene.clips[..]));
        let quads_at = xforms_at + place(size_of_val(&scene.xforms[..]));
        let data_at = quads_at + place(quads_room);
        let glyphs_at = data_at + place(data_room);
        self.reserve(glyphs_at + super::image::patch_bytes(&scene.atlas))?;

        let f = self.flights[self.flight];
        let base = f.buffer.mapped;
        // SAFETY: the buffer was just made big enough for all of this, and the card is done with it
        unsafe {
            copy(&scene.clips, base);
            copy(&scene.xforms, base.add(xforms_at));
            copy(&scene.quads, base.add(quads_at));
            copy(&scene.data, base.add(data_at));
            self.frame.quads = Records {
                at: base.add(quads_at).cast(),
                next: scene.quads.len(),
                room: quads_room / size_of::<Quad>(),
            };
            self.frame.data = Records {
                at: base.add(data_at).cast(),
                next: scene.data.len(),
                room: data_room / size_of::<[f32; 4]>(),
            };
        }

        // The card is done with this frame's descriptors too
        let part = |from: usize, to: usize| vk::DescriptorBufferInfo {
            buffer: f.buffer.object,
            at: from as u64,
            size: (to - from) as u64,
        };
        let buffers =
            [part(quads_at, data_at), part(data_at, glyphs_at), part(0, xforms_at), part(xforms_at, quads_at)];
        let writes: [_; 4] = std::array::from_fn(|i| vk::WriteDescriptorSet {
            set: f.set,
            binding: i as u32,
            what: vk::DESCRIPTOR_BUFFER,
            buffers: &buffers[i],
            ..vk::WriteDescriptorSet::DEFAULT
        });
        let d = self.device();
        // SAFETY: the buffers live until the call returns
        unsafe { (d.fns.update_descriptor_sets)(d.handle, writes.len() as u32, writes.as_ptr(), 0, null()) };
        self.bind_sets();
        self.put_glyphs(&scene.atlas, f.buffer, glyphs_at)
    }

    /// Lets shaders see the frame's records and the table of textures.
    fn bind_sets(&self) {
        let d = self.device();
        let sets = [self.flights[self.flight].set, self.table];
        // SAFETY: the list is being recorded, and the sets are as the layout says
        unsafe {
            let count = sets.len() as u32;
            (d.fns.cmd_bind_descriptor_sets)(self.list, 0, self.layout, 0, count, sets.as_ptr(), 0, null());
        }
    }

    /// Makes the frame's memory big enough.
    fn reserve(&mut self, size: usize) -> Result<(), Error> {
        let i = self.flight;
        if self.flights[i].buffer.size >= size {
            return Ok(());
        }
        let room = (size * 3 / 2).max(1 << 18).next_multiple_of(1 << 16);
        // The card is done with this frame's old memory
        let old = std::mem::take(&mut self.flights[i].buffer);
        self.drop_buffer(old);
        self.flights[i].buffer = self.make_buffer(room, vk::BUFFER_COPY_SOURCE | vk::BUFFER_STORAGE, false)?;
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

    // ---- Commands ----

    /// Gets a texture from its state into another. The caller notes the new one.
    pub(super) fn barrier(&mut self, t: &Texture, after: State) {
        if t.state != after {
            self.change_part(t.image, vk::ImageSubresourceRange::DEFAULT, t.state, after);
        }
    }

    pub(super) fn change_part(
        &mut self,
        image: vk::Image,
        part: vk::ImageSubresourceRange,
        before: State,
        after: State,
    ) {
        self.leave_pass();
        let (from, from_stage, from_access) = before.means();
        let (to, to_stage, to_access) = after.means();
        let one =
            vk::ImageMemoryBarrier { from_access, to_access, from, to, image, part, ..vk::ImageMemoryBarrier::DEFAULT };
        let d = self.device();
        // SAFETY: the list is being recorded, outside of a pass, and the image is in the state `before`
        unsafe {
            (d.fns.cmd_pipeline_barrier)(self.list, from_stage, to_stage, 0, 0, null(), 0, null(), 1, &one);
        }
    }

    /// New textures have anything in them. This makes them transparent and ready to be read.
    pub(super) fn clear_new(&mut self, t: &mut Texture) {
        self.barrier(t, State::CopyDest);
        t.state = State::CopyDest;
        let d = self.device();
        let parts = vk::ImageSubresourceRange::DEFAULT;
        // SAFETY: the list is being recorded, outside of a pass, and the image is in the state for it
        unsafe {
            (d.fns.cmd_clear_color_image)(self.list, t.image, vk::LAYOUT_COPY_DEST, &[0.0; 4], 1, &parts);
        }
        self.barrier(t, State::Read);
        t.state = State::Read;
    }

    /// Nothing but painting may happen between the beginning of a pass and its end.
    fn leave_pass(&mut self) {
        if self.in_pass {
            let d = self.device();
            // SAFETY: the list is being recorded, inside of a pass
            unsafe { (d.fns.cmd_end_render_pass)(self.list) };
        }
        self.in_pass = false;
    }

    /// Draws into `w` by `h` pixels of a texture from now on, which has to be in the state for it.
    pub(super) fn set_target(&mut self, framebuffer: vk::Framebuffer, format: u32, w: u32, h: u32) {
        self.leave_pass();
        let area = vk::Area { w, h, ..vk::Area::DEFAULT };
        let view = vk::Viewport { w: w as f32, h: h as f32, ..vk::Viewport::DEFAULT };
        let begin = vk::RenderPassBeginInfo {
            pass: self.pass_for(format),
            framebuffer,
            area,
            ..vk::RenderPassBeginInfo::DEFAULT
        };
        let d = self.device();
        // SAFETY: the list is being recorded, and the framebuffer is of this format and at least as big
        unsafe {
            (d.fns.cmd_begin_render_pass)(self.list, &begin, 0);
            (d.fns.cmd_set_viewport)(self.list, 0, 1, &view);
            (d.fns.cmd_set_scissor)(self.list, 0, 1, &area);
        }
        self.in_pass = true;
    }

    /// Fills the first `w` by `h` pixels of the target.
    pub(super) fn clear_target(&self, color: [f32; 4], w: u32, h: u32) {
        let what = vk::ClearAttachment { color, ..vk::ClearAttachment::DEFAULT };
        let at = vk::ClearRect { area: vk::Area { w, h, ..vk::Area::DEFAULT }, ..vk::ClearRect::DEFAULT };
        let d = self.device();
        // SAFETY: the list is being recorded, inside of a pass that is at least as big
        unsafe { (d.fns.cmd_clear_attachments)(self.list, 1, &what, 1, &at) };
    }

    pub(super) fn set_constants(&self, c: &Constants) {
        self.push_constants(0, c);
    }

    /// `part` is what's at `at` in [`Constants`].
    fn push_constants<T: Copy>(&self, at: usize, part: &T) {
        let d = self.device();
        let (at, size) = (at as u32, size_of::<T>() as u32);
        // SAFETY: the list is being recorded, and `part` is this big
        unsafe {
            (d.fns.cmd_push_constants)(self.list, self.layout, vk::SHADERS, at, size, from_ref(part).cast());
        }
    }

    pub(super) fn set_pipeline(&self, pipeline: vk::Pipeline) {
        let d = self.device();
        // SAFETY: the list is being recorded, and the pipeline was made for passes like the one it's in
        unsafe { (d.fns.cmd_bind_pipeline)(self.list, 0, pipeline) };
    }

    /// `vertices` is 4 for quads and 3 for the triangle over everything. The first quad is in the constants.
    pub(super) fn draw(&mut self, vertices: u32, count: u32) {
        self.draw_uncounted(vertices, count);
        self.frame.drawn.draws += 1;
    }

    /// The same, but it's not in [`Drawn::draws`].
    pub(super) fn draw_uncounted(&self, vertices: u32, count: u32) {
        let d = self.device();
        // SAFETY: the list is being recorded, inside of a pass, with a pipeline, sets and constants
        unsafe { (d.fns.cmd_draw)(self.list, vertices, count, 0, 0) };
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
        self.top_layer().pool.map_or_else(|| self.targets[self.drawn], |i| self.layers[i].texture)
    }

    /// Goes on painting into the innermost layer with the main pipeline.
    pub(super) fn bind_layer(&mut self) {
        if self.is_unseen() {
            return;
        }
        let l = self.top_layer();
        let t = self.layer_texture();
        self.set_target(t.framebuffer, t.format, l.w as u32, l.h as u32);
        self.set_pipeline(self.pipelines.main);
        self.set_constants(&self.constants(0, 0));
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
        self.push_constants(std::mem::offset_of!(Constants, first), &first);
        self.draw(4, count);
    }

    fn draw_step(&mut self, scene: &Scene, step: &Step) -> Result<(), Error> {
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
    pub fn finish(&mut self) -> Result<(), Error> {
        self.wait_idle()
    }

    // ---- Reading back ----

    /// The last frame drawn as RGBA, 4 bytes a pixel from the top left, premultiplied. Waits for the card. Fails for a
    /// window, whose images belong to the compositor once they're shown.
    pub fn read_back(&mut self) -> Result<Vec<u8>, Error> {
        let t = match self.targets[..] {
            [t] if self.window.is_none() => t,
            _ => return Err(Error::new("reading what's in a window")),
        };
        let size = t.w as usize * t.h as usize * 4;
        let buffer = self.make_buffer(size, vk::BUFFER_COPY_DEST, true)?;
        let read = self.copy_to(buffer, &t).map(|()| {
            // SAFETY: the buffer has this size, it's mapped until it's dropped, and the card is done with it
            unsafe { std::slice::from_raw_parts(buffer.mapped, size) }.to_vec()
        });
        self.drop_buffer(buffer);
        let mut out = read?;
        if t.format == vk::BGRA8 {
            for pixel in out.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        Ok(out)
    }

    /// Copies a texture into a buffer and waits for it.
    fn copy_to(&mut self, buffer: Buffer, t: &Texture) -> Result<(), Error> {
        self.begin_commands()?;
        self.barrier(t, State::CopySource);
        let parts = vk::BufferImageCopy { w: t.w, h: t.h, ..vk::BufferImageCopy::DEFAULT };
        // For the CPU to see it
        let seen = vk::MemoryBarrier {
            from_access: vk::ACCESS_COPY_WRITE,
            to_access: vk::ACCESS_HOST_READ,
            ..vk::MemoryBarrier::DEFAULT
        };
        let d = self.device();
        // SAFETY: the list is being recorded, outside of a pass, and the buffer has room for all pixels
        unsafe {
            (d.fns.cmd_copy_image_to_buffer)(self.list, t.image, vk::LAYOUT_COPY_SOURCE, buffer.object, 1, &parts);
            let (from, to) = (vk::STAGE_COPY, vk::STAGE_HOST);
            (d.fns.cmd_pipeline_barrier)(self.list, from, to, 0, 1, &seen, 0, null(), 0, null());
        }
        self.barrier(&Texture { state: State::CopySource, ..*t }, t.state);
        self.submit()?;
        self.wait_idle()
    }

    // ---- Text ----

    /// DirectWrite's correction for gray text: `gamma` from 1 to 2.2 and `contrast` from 0 to 1. Until it's called it's
    /// 1.8 and 1, the usual ones on Windows.
    pub fn set_text(&mut self, gamma: f32, contrast: f32) {
        self.gamma = gamma_numbers(gamma);
        self.contrast = contrast;
    }
}

impl State {
    /// Layout, stage and what's done there, for a texture in this state.
    fn means(self) -> (u32, u32, u32) {
        match self {
            // The stage is the one that waits for the window's image
            Self::New => (vk::LAYOUT_UNDEFINED, vk::STAGE_TARGET, 0),
            Self::Target => (vk::LAYOUT_TARGET, vk::STAGE_TARGET, vk::ACCESS_TARGET),
            Self::Read => (vk::LAYOUT_READ, vk::STAGE_FRAGMENT, vk::ACCESS_SHADER_READ),
            Self::CopyDest => (vk::LAYOUT_COPY_DEST, vk::STAGE_COPY, vk::ACCESS_COPY_WRITE),
            Self::CopySource => (vk::LAYOUT_COPY_SOURCE, vk::STAGE_COPY, vk::ACCESS_COPY_READ),
            Self::Present => (vk::LAYOUT_PRESENT, vk::STAGE_END, 0),
        }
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
