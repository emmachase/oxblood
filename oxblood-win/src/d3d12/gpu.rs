//! The renderer: what lives as long as the device. Frames in flight, textures and their places in the tables.

use std::borrow::Cow;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::time::Instant;

use super::api as dx;
use super::device::Device;
use super::image::MOST_PIXELS;
use super::layers::Pooled;
use super::memory::{Download, Upload};
use super::overlay::Overlay;
use super::render::{Recording, gamma_numbers};
use super::shaders::{MAIN_PS, MAIN_VS};
use super::swap::{BUFFERS, Chain, new_event, wait};
use crate::com::{Com, Failed, check};
use crate::win32::Hwnd;

/// Which graphics card to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Card {
    /// The one the main display is connected to, so nothing has to be copied between cards
    #[default]
    Display,
    /// The one that needs the least power
    Saving,
    /// The fastest
    Fast,
    /// None: Windows' own renderer on the CPU, WARP. Also used when nothing else works.
    Warp,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub card: Card,
    /// Direct3D's checks, slow. What they say is in [`Gpu::messages`].
    pub debug: bool,
    /// Measure how long the card takes, see [`Gpu::gpu_ms`]
    pub timing: bool,
}

/// Something with pixels on the card.
pub(super) struct Texture {
    pub(super) object: Com<dx::Resource>,
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) mips: u32,
    pub(super) format: u32,
    pub(super) state: dx::State,
    /// Its place in the table of textures, 0 for none
    pub(super) slot: u32,
    /// Its place among render targets, for one that's painted into
    pub(super) view: Option<u32>,
}

impl Texture {
    /// Of a texture that's painted into
    pub(super) fn target(&self) -> u32 {
        self.view.expect("a texture to paint into")
    }

    /// All of it, for copying
    pub(super) fn whole(&self) -> dx::Box3 {
        dx::Box3 { r: self.w, b: self.h, ..dx::Box3::DEFAULT }
    }

    pub(super) fn place(&self) -> dx::TextureCopyLocation {
        dx::TextureCopyLocation { resource: &*self.object, ..dx::TextureCopyLocation::DEFAULT }
    }
}

/// One of the frames in flight. Its memory is reused when the card is done with `fence`.
#[derive(Default)]
pub(super) struct Flight {
    pub(super) fence: u64,
    /// Written by the CPU, and read by the card over the bus. Copying it to the card first, or writing straight into the
    /// card's memory, was no faster with 1,000 to 100,000 quads.
    pub(super) buffer: Option<Upload>,
    /// Two time stamps
    pub(super) times: Option<Download>,
    pub(super) timed: bool,
}

impl Flight {
    /// The memory of the frame being recorded
    pub(super) fn records(&self) -> &Upload {
        self.buffer.as_ref().expect("the frame's memory")
    }
}

/// What the card may still use. It's released when this is dropped.
pub(super) enum Garbage {
    Texture(Texture),
    /// Of one level of a picture
    Places {
        slot: u32,
        view: u32,
    },
    Buffer {
        _object: Com<dx::Resource>,
    },
    Pipeline {
        _object: Com<dx::PipelineState>,
    },
}

/// To release when the card is done with `fence`.
pub(super) struct Retired {
    pub(super) what: Garbage,
    pub(super) fence: u64,
}

impl Retired {
    /// Where a texture notes its place in the table, if it's this one.
    pub(super) fn place_of(&mut self, slot: u32) -> Option<&mut u32> {
        match &mut self.what {
            Garbage::Texture(t) if t.slot == slot => Some(&mut t.slot),
            _ => None,
        }
    }
}

pub(super) struct AppShader {
    pub(super) code: Cow<'static, [u8]>,
    /// `None` until it's drawn first
    pub(super) pipeline: Option<Com<dx::PipelineState>>,
}

/// `None` until they're needed, except for the main one.
#[derive(Default)]
pub(super) struct Pipelines {
    pub(super) main: Option<Com<dx::PipelineState>>,
    pub(super) blur: Option<Com<dx::PipelineState>>,
    pub(super) grow: Option<Com<dx::PipelineState>>,
    pub(super) copy: Option<Com<dx::PipelineState>>,
    pub(super) mips: Option<Com<dx::PipelineState>>,
}

/// The renderer. It isn't for more than one thread.
pub struct Gpu {
    /// `card` changes when it goes on without the card that was asked for
    pub(super) options: Options,
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) gpu_ms: f32,
    pub(super) losses: u32,
    pub(super) lost_at: Option<Instant>,
    /// [`Hwnd::NONE`] for one that draws into memory
    pub(super) window: Hwnd,

    /// `None` after a loss, until the next frame. All that follows down to `pool` belongs to it.
    pub(super) device: Option<Box<Device>>,
    /// Signaled when a frame is done that's waited for
    fence_event: OwnedHandle,
    /// The last one given to the queue
    pub(super) fence_value: u64,
    pub(super) flights: [Flight; IN_FLIGHT],
    pub(super) flight: usize,
    pub(super) retired: Vec<Retired>,
    /// Commands are being recorded
    pub(super) recording: bool,
    pub(super) pipelines: Pipelines,
    pub(super) free_slots: Vec<u32>,
    pub(super) next_slot: u32,
    pub(super) free_views: Vec<u32>,
    pub(super) next_view: u32,
    /// The window's swapchain, `None` for memory and while the overlay has the window's place
    pub(super) chain: Option<Chain>,
    /// Something was presented since the last wait
    pub(super) presented: bool,
    /// The color behind the window's picture, `None` when it isn't known
    pub(super) background: Option<[f32; 4]>,
    /// The window's buffers, or the one texture that is drawn to without a window
    pub(super) targets: Vec<Texture>,
    /// Which of them was drawn last
    pub(super) drawn: usize,
    pub(super) gray: Vec<Texture>,
    pub(super) color: Vec<Texture>,
    /// By [`ImageId`](oxblood_core::ImageId)
    pub(super) images: Vec<Option<Texture>>,
    pub(super) pool: Vec<Pooled>,

    // What the app turned on, empty until then. Only the functions for it name the shaders, so that programs that don't
    // call them don't contain them.
    pub(super) pass_vs: &'static [u8],
    pub(super) blur_ps: &'static [u8],
    pub(super) grow_ps: &'static [u8],
    pub(super) mips_ps: &'static [u8],
    pub(super) shaders: Vec<AppShader>,

    /// The look of text: DirectWrite's gamma correction and contrast
    pub(super) gamma: [f32; 4],
    pub(super) contrast: f32,
    pub(super) frame: Recording,
    /// For resizing by hand
    pub(super) overlay: Overlay,
}

/// The table of textures, see shaders/common.hlsl
pub(super) const TABLE_SIZE: u32 = 16384;
pub(super) const GRAY_PAGES: u32 = 1;
pub(super) const COLOR_PAGES: u32 = 65;
pub(super) const MAX_PAGES: u32 = 64;
/// The renderer's layers, then the pictures by their id
const OWN_SLOTS: u32 = 129;
pub(super) const FIRST_IMAGE: u32 = 1024;
pub(super) const VIEWS: u32 = 512;
pub(super) const IN_FLIGHT: usize = 2;

impl Gpu {
    /// A renderer for a window. `w` and `h` are the size of its inside in pixels. The window has to exist until the
    /// renderer is dropped.
    pub fn window(window: Hwnd, w: u32, h: u32, options: Options) -> Result<Self, Failed> {
        Self::open(window, w, h, options)
    }

    /// A renderer that draws into memory, see [`Gpu::read_back`].
    pub fn headless(w: u32, h: u32, options: Options) -> Result<Self, Failed> {
        Self::open(Hwnd::NONE, w, h, options)
    }

    fn open(window: Hwnd, w: u32, h: u32, options: Options) -> Result<Self, Failed> {
        let mut gpu = Self {
            options,
            w: w.max(1),
            h: h.max(1),
            gpu_ms: 0.0,
            losses: 0,
            lost_at: None,
            window,
            device: None,
            fence_event: new_event()?,
            fence_value: 0,
            flights: Default::default(),
            flight: 0,
            retired: Vec::new(),
            recording: false,
            pipelines: Pipelines::default(),
            free_slots: Vec::new(),
            next_slot: OWN_SLOTS,
            free_views: Vec::new(),
            next_view: 0,
            chain: None,
            presented: false,
            background: None,
            targets: Vec::new(),
            drawn: 0,
            gray: Vec::new(),
            color: Vec::new(),
            images: Vec::new(),
            pool: Vec::new(),
            pass_vs: &[],
            blur_ps: &[],
            grow_ps: &[],
            mips_ps: &[],
            shaders: Vec::new(),
            gamma: gamma_numbers(1.8),
            contrast: 1.0,
            frame: Recording::default(),
            overlay: Overlay::default(),
        };
        gpu.build()?;
        Ok(gpu)
    }

    /// Makes everything from the device on. What an app registered stays valid, but textures are empty. After a failure
    /// [`Gpu::let_go`] frees what there is.
    pub(super) fn build(&mut self) -> Result<(), Failed> {
        let device = Device::open(&mut self.options)?;
        let device = self.device.insert(Box::new(device));
        self.pipelines.main = Some(device.make_pipeline(MAIN_VS, MAIN_PS, dx::BGRA8, dx::OVER)?);
        if self.options.timing {
            for f in &mut self.flights {
                f.times = Some(Download::new(device, size_of::<[u64; 2]>())?);
            }
        }
        if !self.window.is_none() {
            self.chain = Some(Chain::for_window(device, self.window, self.w, self.h)?);
            // The first wait succeeds at once, as if something had been presented
            self.presented = true;
            self.background = None;
        }
        self.make_targets()
    }

    /// What everything here is made with. Only a lost device leaves none, and [`Gpu::render`] makes one before it draws.
    pub(super) fn device(&self) -> &Device {
        self.device.as_deref().expect("a device while something of it is in use")
    }

    /// Width and height in pixels
    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    /// Which card is in use. [`Card::Warp`] also when the one that was asked for doesn't work or got lost twice.
    pub fn card(&self) -> Card {
        self.options.card
    }

    /// How long the card took for the last frame it finished, in milliseconds, with [`Options::timing`]
    pub fn gpu_ms(&self) -> f32 {
        self.gpu_ms
    }

    /// How often the device was lost
    pub fn losses(&self) -> u32 {
        self.losses
    }

    /// How many targets there are when the last change of the size worked.
    pub(super) fn target_count(&self) -> usize {
        if self.chain.is_some() { BUFFERS as usize } else { 1 }
    }

    /// The buffers of the swapchain, or a texture without one.
    pub(super) fn make_targets(&mut self) -> Result<(), Failed> {
        self.drawn = 0;
        if self.chain.is_none() {
            let t = self.make_texture(self.w, self.h, 1, dx::BGRA8, true)?;
            self.targets.push(t);
            return Ok(());
        }
        for i in 0..BUFFERS {
            if let Some(chain) = &self.chain {
                let object = chain.buffer(i)?;
                let t = self.view_buffer(object, self.w, self.h)?;
                self.targets.push(t);
            }
        }
        Ok(())
    }

    /// Changes the size. Do this before rendering a scene of another size, or let [`Gpu::render`] do it.
    pub fn resize(&mut self, w: u32, h: u32) -> Result<(), Failed> {
        // Without all of them the last change of the size failed
        let whole = self.targets.len() == self.target_count();
        if w == 0 || h == 0 || (w == self.w && h == self.h && whole) {
            return Ok(());
        }
        // What comes back after a loss has the new size
        if self.device.is_none() {
            self.w = w;
            self.h = h;
            return Ok(());
        }
        self.wait_idle()?;
        // The swapchain only resizes when nobody holds its buffers, so they go now and not after the next frame
        for t in std::mem::take(&mut self.targets) {
            self.free_now(t);
        }
        self.w = w;
        self.h = h;
        self.collect();
        if let Some(chain) = &self.chain {
            chain.resize(BUFFERS, w, h)?;
        }
        self.make_targets()
    }

    // ---- Waiting for the card ----

    /// How many frames the card is done with. Everything when it's lost.
    pub(super) fn done(&self) -> u64 {
        self.device().fence.get_completed_value()
    }

    pub(super) fn wait_for(&self, value: u64) -> Result<(), Failed> {
        if self.done() >= value {
            return Ok(());
        }
        // SAFETY: the event lives as long as the renderer
        let asked = unsafe { self.device().fence.set_event_on_completion(value, self.fence_event.as_raw_handle()) };
        check(asked, "SetEventOnCompletion")?;
        // After ten seconds the card hangs, and Windows has reset it long before
        if wait(&self.fence_event, 10000) {
            Ok(())
        } else {
            Err(Failed { code: dx::HUNG, what: "waiting for the GPU" })
        }
    }

    pub(super) fn signal(&mut self) -> Result<(), Failed> {
        self.fence_value += 1;
        let d = self.device();
        check(d.queue.signal(&d.fence, self.fence_value), "Signal")
    }

    pub(super) fn wait_idle(&mut self) -> Result<(), Failed> {
        self.signal()?;
        self.wait_for(self.fence_value)
    }

    /// Frees what the card is done with.
    pub(super) fn collect(&mut self) {
        let done = self.done();
        let mut i = 0;
        while i < self.retired.len() {
            if self.retired[i].fence > done {
                i += 1;
                continue;
            }
            let (slot, view) = match &self.retired.swap_remove(i).what {
                Garbage::Texture(t) => (t.slot, t.view),
                Garbage::Places { slot, view } => (*slot, Some(*view)),
                Garbage::Buffer { .. } | Garbage::Pipeline { .. } => (0, None),
            };
            if slot != 0 {
                self.device().describe_nothing(slot);
                if slot < FIRST_IMAGE {
                    self.free_slots.push(slot);
                }
            }
            self.free_views.extend(view);
        }
    }

    /// Releases it and its places in the tables once the frame being made, and all before it, are done.
    pub(super) fn retire(&mut self, what: Garbage) {
        self.retired.push(Retired { what, fence: self.fence_value + 1 });
    }

    /// The same for one that the card doesn't use anymore. [`Gpu::collect`] does the rest.
    pub(super) fn free_now(&mut self, t: Texture) {
        self.retired.push(Retired { what: Garbage::Texture(t), fence: 0 });
    }

    // ---- Textures and their places in the tables ----

    /// A texture without a place in the tables.
    pub(super) fn make_image(&self, w: u32, h: u32, mips: u32, format: u32, target: bool) -> Result<Texture, Failed> {
        // Direct3D refuses it too, but its translation to Vulkan leaves that to the driver
        if w > MOST_PIXELS || h > MOST_PIXELS {
            return Err(Failed { code: dx::INVALID, what: "making a texture larger than 16384 pixels" });
        }
        let state = if target { dx::State::TARGET } else { dx::State::COPY_DEST };
        let desc = dx::ResourceDesc {
            dimension: 3,
            width: w.into(),
            height: h,
            mips: mips as u16,
            format,
            layout: 0,
            flags: (target || mips > 1).into(),
            ..dx::ResourceDesc::DEFAULT
        };
        let clear = dx::ClearValue { format, ..dx::ClearValue::DEFAULT };
        let object = self.device().make_resource(dx::HEAP_DEFAULT, &desc, state, target.then_some(&clear))?;
        Ok(Texture { object, w, h, mips, format, state, slot: 0, view: None })
    }

    pub(super) fn make_texture(
        &mut self,
        w: u32,
        h: u32,
        mips: u32,
        format: u32,
        target: bool,
    ) -> Result<Texture, Failed> {
        let t = self.make_image(w, h, mips, format, target)?;
        self.view_texture(t, target)
    }

    /// A buffer of a swapchain, with its places in the tables.
    pub(super) fn view_buffer(&mut self, object: Com<dx::Resource>, w: u32, h: u32) -> Result<Texture, Failed> {
        let state = dx::State::PRESENT;
        self.view_texture(Texture { object, w, h, mips: 1, format: dx::BGRA8, state, slot: 0, view: None }, true)
    }

    /// Gives a texture its places in the tables.
    fn view_texture(&mut self, mut t: Texture, target: bool) -> Result<Texture, Failed> {
        t.slot = self.take_slot()?;
        if target {
            match self.take_view() {
                Ok(view) => t.view = Some(view),
                Err(e) => {
                    self.free_slots.push(t.slot);
                    return Err(e);
                }
            }
        }
        self.describe(&t);
        if let Some(view) = t.view {
            let desc = dx::RenderTargetViewDesc { format: t.format, ..dx::RenderTargetViewDesc::DEFAULT };
            self.device().describe_target(&t.object, view, &desc);
        }
        Ok(t)
    }

    pub(super) fn take_slot(&mut self) -> Result<u32, Failed> {
        if let Some(slot) = self.free_slots.pop() {
            return Ok(slot);
        }
        if self.next_slot >= FIRST_IMAGE {
            return Err(Failed { code: dx::OUT_OF_MEMORY, what: "more than 890 layers" });
        }
        self.next_slot += 1;
        Ok(self.next_slot - 1)
    }

    pub(super) fn take_view(&mut self) -> Result<u32, Failed> {
        if let Some(view) = self.free_views.pop() {
            return Ok(view);
        }
        if self.next_view >= VIEWS {
            return Err(Failed { code: dx::OUT_OF_MEMORY, what: "more than 512 render targets" });
        }
        self.next_view += 1;
        Ok(self.next_view - 1)
    }

    /// Puts all levels of a texture into its place in the table.
    pub(super) fn describe(&self, t: &Texture) {
        let desc = dx::ShaderResourceViewDesc { format: t.format, mips: t.mips, ..dx::ShaderResourceViewDesc::DEFAULT };
        self.device().describe(&t.object, t.slot, &desc);
    }

    // ---- The end ----

    /// Releases all that belongs to the device, whether it still works or not.
    pub(super) fn let_go(&mut self) {
        self.drop_overlay();
        if self.device.is_none() {
            return;
        }
        // A device that's gone is done with everything
        let _ = self.wait_idle();
        self.targets.clear();
        self.gray.clear();
        self.color.clear();
        self.pool.clear();
        self.retired.clear();
        self.images.clear();
        for s in &mut self.shaders {
            s.pipeline = None;
        }
        self.flights = Default::default();
        self.flight = 0;
        self.free_slots.clear();
        self.next_slot = OWN_SLOTS;
        self.free_views.clear();
        self.next_view = 0;
        self.chain = None;
        self.presented = false;
        self.recording = false;
        self.pipelines = Pipelines::default();
        self.device = None;
        self.fence_value = 0;
    }

    /// What the debug layer has said since the last call, with [`Options::debug`].
    pub fn messages(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let Some(d) = self.device.as_ref().filter(|_| self.options.debug) else { return out };
        let Ok(info) = d.handle.query::<dx::InfoQueue>("ID3D12InfoQueue") else { return out };
        for i in 0..info.get_num_stored_messages() {
            let mut size = 0;
            // SAFETY: null asks for the size
            unsafe { info.get_message(i, std::ptr::null_mut(), &mut size) };
            // `D3D12_MESSAGE` begins with category, severity and id, and the text comes after its 32 bytes
            let mut raw = vec![0u64; size.div_ceil(8)];
            // SAFETY: there's room for as much as it said, aligned as the message wants it
            if size < 32 || unsafe { info.get_message(i, raw.as_mut_ptr().cast(), &mut size) } < 0 {
                continue;
            }
            let bytes: Vec<u8> = raw.iter().flat_map(|part| part.to_ne_bytes()).collect();
            let (severity, id) = ((raw[0] >> 32) as u32, raw[1] as u32);
            // 820: cleared to another color than announced, which windows do. 1424 and above are about shader caches.
            if id == 820 {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes[32..size]);
            out.push(format!("{severity} {id}: {}", text.trim_end_matches('\0')));
        }
        info.clear_stored_messages();
        out
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.let_go();
    }
}
