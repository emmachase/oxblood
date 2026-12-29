//! The renderer: what lives as long as the device. Frames in flight, the table of textures, the window's layer.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::time::Instant;

use super::Error;
use super::api::{Buffer, Commands, Copier, Device, Drawable, Format, Layer, Painter, Pipeline, Queue, Texture};
use super::layers::Pooled;
use super::render::{Recording, gamma_numbers};
use super::shaders::{COMMON, MAIN};
use crate::objc::{Obj, Pool};

/// Which graphics card to use. A Mac with Apple's chip has only one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Card {
    /// The one the system prefers
    #[default]
    Display,
    /// The one that needs the least power
    Saving,
    /// The fastest
    Fast,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub card: Card,
    /// Keeps what Metal says, see [`Gpu::messages`]. Its own checks are turned on from outside, with `MTL_DEBUG_LAYER=1`.
    pub debug: bool,
    /// Measure how long the card takes, see [`Gpu::gpu_ms`]
    pub timing: bool,
}

/// One of the frames in flight. Its memory is reused when the card is done with `fence`.
#[derive(Default)]
pub(super) struct Flight {
    pub(super) fence: u64,
    /// Written by the CPU, read by the card where it is
    pub(super) buffer: Option<Buffer>,
}

/// A list of commands the card may still be working on.
pub(super) struct Sent {
    pub(super) commands: Commands,
    pub(super) fence: u64,
}

/// What the card may still use. Dropping it lets go of it.
pub(super) enum Garbage {
    /// Also its place in the table
    Texture(Texture),
    #[expect(dead_code, reason = "it's only kept")]
    Buffer(Buffer),
    #[expect(dead_code, reason = "it's only kept")]
    Pipeline(Pipeline),
}

/// To release when the card is done with `fence`.
pub(super) struct Retired {
    pub(super) what: Garbage,
    pub(super) fence: u64,
}

pub(super) struct AppShader {
    pub(super) code: Cow<'static, str>,
    /// `None` until it's drawn first
    pub(super) pipeline: Option<Pipeline>,
}

/// What everything else is made with. It's there as long as the device.
pub(super) struct Machine {
    pub(super) device: Device,
    pub(super) queue: Queue,
    pub(super) main: Pipeline,
    /// A buffer with the resource id of a texture for every slot
    pub(super) table: Buffer,
    /// One transparent pixel, for all slots without a texture
    pub(super) nothing: Texture,
}

/// Made when they're needed first.
#[derive(Default)]
pub(super) struct Pipelines {
    pub(super) blur: Option<Pipeline>,
    pub(super) grow: Option<Pipeline>,
    pub(super) copy: Option<Pipeline>,
    pub(super) mips: Option<Pipeline>,
}

/// What records into the list of commands.
#[derive(Default)]
pub(super) enum Encoding {
    #[default]
    Nothing,
    Painting(Painter),
    Copying(Copier),
}

/// The parts of a shader, which are compiled as one text. Empty for one that isn't turned on.
pub(super) type Source = &'static [&'static str];

/// The renderer. It isn't for more than one thread.
pub struct Gpu {
    options: Options,
    pub(super) w: u32,
    pub(super) h: u32,
    gpu_ms: f32,
    pub(super) losses: u32,
    /// Show frames together with the changes to the window made by the same turn of the run loop. For while its size
    /// changes, because it waits longer.
    pub with_window: bool,
    /// Whether nobody can see the window. Only the window knows, so it says so here, and [`Drawn::hidden`](super::Drawn)
    /// passes it on.
    pub hidden: bool,
    pub(super) lost_at: Option<Instant>,

    /// What it shows frames in, `None` for one that draws into memory
    pub(super) layer: Option<Layer>,
    /// `None` after a loss, until the next frame
    machine: Option<Machine>,
    /// The list being recorded
    pub(super) commands: Option<Commands>,
    pub(super) encoding: Encoding,
    /// The oldest first
    pub(super) sent: VecDeque<Sent>,
    /// The last one given to a list, and the last one the card is done with
    pub(super) fence_value: u64,
    fence_done: u64,
    pub(super) flights: [Flight; IN_FLIGHT],
    pub(super) flight: usize,
    pub(super) retired: Vec<Retired>,
    /// A list ended with this error since the last look
    pub(super) broken: Option<Error>,

    pub(super) pipelines: Pipelines,
    // What the app turned on. Only the functions for it name the shaders, so that programs that don't call them don't
    // contain them.
    pub(super) blur_code: Source,
    pub(super) grow_code: Source,
    pub(super) mips_code: Source,
    pub(super) shaders: Vec<AppShader>,

    free_slots: Vec<u32>,
    next_slot: u32,

    /// What the last frame was drawn into: the layer's, or the one texture that is drawn to without a window
    pub(super) target: Option<Texture>,
    pub(super) drawable: Option<Drawable>,
    pub(super) gray: Vec<Texture>,
    pub(super) color: Vec<Texture>,
    /// By [`ImageId`](oxblood_core::ImageId)
    pub(super) images: Vec<Option<Texture>>,
    pub(super) layers: Vec<Option<Pooled>>,
    /// Everything a frame may read through the table. Only used while the frame is recorded, when nothing of it goes.
    pub(super) readable: Vec<Obj>,

    /// The look of text: DirectWrite's gamma correction and contrast
    pub(super) gamma: [f32; 4],
    pub(super) contrast: f32,
    said: Vec<String>,
    pub(super) frame: Recording,
}

/// The table of textures, see shaders/common.metal
pub(super) const TABLE_SIZE: u32 = 16384;
pub(super) const GRAY_PAGES: u32 = 1;
pub(super) const COLOR_PAGES: u32 = 65;
pub(super) const MAX_PAGES: u32 = 64;
/// The renderer's layers, then the pictures by their id
const OWN_SLOTS: u32 = 129;
pub(super) const FIRST_IMAGE: u32 = 1024;
pub(super) const IN_FLIGHT: usize = 2;

impl Gpu {
    /// A renderer for a CAMetalLayer, which it keeps. `w` and `h` are its size in pixels.
    ///
    /// # Safety
    ///
    /// `layer` has to be a CAMetalLayer that exists, and only one renderer may draw into it.
    pub unsafe fn window(layer: *mut c_void, w: u32, h: u32, options: Options) -> Result<Self, Error> {
        // SAFETY: the caller promises it
        let layer = unsafe { Layer::keep(layer) }.ok_or(Error::new("a window without a layer"))?;
        Self::open(Some(layer), w, h, options)
    }

    /// A renderer that draws into memory, see [`Gpu::read_back`].
    pub fn headless(w: u32, h: u32, options: Options) -> Result<Self, Error> {
        Self::open(None, w, h, options)
    }

    fn open(layer: Option<Layer>, w: u32, h: u32, options: Options) -> Result<Self, Error> {
        let mut gpu = Self {
            options,
            w: w.max(1),
            h: h.max(1),
            gpu_ms: 0.0,
            losses: 0,
            with_window: false,
            hidden: false,
            lost_at: None,
            layer,
            machine: None,
            commands: None,
            encoding: Encoding::Nothing,
            sent: VecDeque::new(),
            fence_value: 0,
            fence_done: 0,
            flights: Default::default(),
            flight: 0,
            retired: Vec::new(),
            broken: None,
            pipelines: Pipelines::default(),
            blur_code: &[],
            grow_code: &[],
            mips_code: &[],
            shaders: Vec::new(),
            free_slots: Vec::new(),
            next_slot: OWN_SLOTS,
            target: None,
            drawable: None,
            gray: Vec::new(),
            color: Vec::new(),
            images: Vec::new(),
            layers: Vec::new(),
            readable: Vec::new(),
            gamma: gamma_numbers(1.8),
            contrast: 1.0,
            said: Vec::new(),
            frame: Recording::default(),
        };
        gpu.come_back()?;
        Ok(gpu)
    }

    /// Width and height in pixels
    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    /// How long the card took for the last frame it finished, in milliseconds, with [`Options::timing`]
    pub fn gpu_ms(&self) -> f32 {
        self.gpu_ms
    }

    /// How often the device was lost
    pub fn losses(&self) -> u32 {
        self.losses
    }

    /// Makes everything from the device on, if it isn't there. What an app registered stays valid, but textures are
    /// empty.
    pub(super) fn come_back(&mut self) -> Result<(), Error> {
        if self.machine.is_some() {
            return Ok(());
        }
        let _pool = Pool::open();
        self.build().inspect_err(|_| self.let_go())
    }

    fn build(&mut self) -> Result<(), Error> {
        let device = Device::choose(self.options.card).ok_or(Error::new("no graphics card with Metal"))?;
        let machine = Machine {
            queue: device.make_queue()?,
            main: device.make_pipeline(&[COMMON, MAIN].concat(), "main_vs", "main_ps", Format::Bgra8, true)?,
            table: device.make_buffer(TABLE_SIZE as usize * size_of::<u64>())?,
            nothing: device.make_texture(1, 1, 1, Format::Rgba8)?,
            device,
        };
        machine.table.write(0, &[machine.nothing.resource(); TABLE_SIZE as usize]);
        if let Some(layer) = &self.layer {
            layer.set_up(&machine.device);
            layer.set_size(self.w, self.h);
        }
        let nothing = machine.nothing.clone();
        self.machine = Some(machine);
        if self.layer.is_none() {
            self.target = Some(self.make_texture(self.w, self.h, 1, Format::Bgra8)?);
        }
        self.begin_commands()?;
        self.clear_texture(&nothing);
        self.submit();
        Ok(())
    }

    /// What everything here is made with. Only a loss leaves none, and [`Gpu::render`] makes one before it draws.
    pub(super) fn machine(&self) -> &Machine {
        self.machine.as_ref().expect("a device while something of it is in use")
    }

    pub(super) fn device(&self) -> &Device {
        &self.machine().device
    }

    /// Changes the size. Do this before rendering a scene of another size, or let [`Gpu::render`] do it.
    pub fn resize(&mut self, w: u32, h: u32) -> Result<(), Error> {
        if w == 0 || h == 0 || (w == self.w && h == self.h) {
            return Ok(());
        }
        if let Some(layer) = &self.layer {
            layer.set_size(w, h);
        } else if self.machine.is_some() {
            // Otherwise what comes back after a loss has the new size
            if w > MOST_PIXELS || h > MOST_PIXELS {
                return Err(Error::new(format!("making a picture of {w} x {h} pixels")));
            }
            let t = self.make_texture(w, h, 1, Format::Bgra8)?;
            if let Some(old) = self.target.replace(t) {
                self.retire(Garbage::Texture(old));
            }
        }
        self.w = w;
        self.h = h;
        Ok(())
    }

    /// Waits until at most one frame is on its way to the display. Call it before reading input, so what's drawn is as
    /// new as possible. When the display is ready for the next one is what the window's display link says. It can't give
    /// up: Metal has no wait with a limit, and a card that hangs is reset by the system.
    pub fn wait_for_frame(&mut self) {
        if self.fence_value > 1 {
            // Every fence below the last was sent
            let _ = self.wait_for(self.fence_value - 1);
        }
    }

    // ---- Waiting for the card ----

    /// The last fence the card is done with. Lets go of the lists before it.
    pub(super) fn done(&mut self) -> u64 {
        while let Some(s) = self.sent.front() {
            // For what an error says
            let _pool = Pool::open();
            let Some(done) = s.commands.is_done() else { break };
            if self.options.timing {
                self.gpu_ms = s.commands.millis();
            }
            self.fence_done = s.fence;
            self.sent.pop_front();
            if let Err(e) = done {
                if self.options.debug {
                    self.said.push(e.what.clone().into_owned());
                }
                self.broken = Some(e);
            }
        }
        self.fence_done
    }

    pub(super) fn wait_for(&mut self, value: u64) -> Result<(), Error> {
        if self.done() >= value {
            return Ok(());
        }
        for s in self.sent.iter().take_while(|s| s.fence <= value) {
            s.commands.wait();
        }
        if self.done() < value {
            return Err(Error::new(format!("waiting for frame {value}, which was never sent")));
        }
        Ok(())
    }

    pub(super) fn wait_idle(&mut self) -> Result<(), Error> {
        self.wait_for(self.fence_value)
    }

    /// Releases what the card is done with.
    pub(super) fn collect(&mut self) {
        let done = self.done();
        let mut i = 0;
        while i < self.retired.len() {
            if self.retired[i].fence > done {
                i += 1;
                continue;
            }
            let what = self.retired.swap_remove(i).what;
            if let Garbage::Texture(Texture { slot: slot @ 1.., .. }) = what {
                self.describe(&self.machine().nothing, slot);
                if slot < FIRST_IMAGE {
                    self.free_slots.push(slot);
                }
            }
        }
    }

    /// Releases it and its place in the table once the frame being made, and all before it, are done.
    pub(super) fn retire(&mut self, what: Garbage) {
        self.retired.push(Retired { what, fence: self.fence_value + 1 });
    }

    // ---- Textures and their places in the table ----

    /// A texture with one of the renderer's own slots.
    pub(super) fn make_texture(&mut self, w: u32, h: u32, mips: u32, format: Format) -> Result<Texture, Error> {
        let mut t = self.device().make_texture(w, h, mips, format)?;
        t.slot = self.take_slot()?;
        self.describe(&t, t.slot);
        Ok(t)
    }

    fn take_slot(&mut self) -> Result<u32, Error> {
        if let Some(slot) = self.free_slots.pop() {
            return Ok(slot);
        }
        if self.next_slot >= FIRST_IMAGE {
            return Err(Error::new("more than 890 layers"));
        }
        self.next_slot += 1;
        Ok(self.next_slot - 1)
    }

    /// Puts a texture into the table. No frame on its way may look at this place.
    pub(super) fn describe(&self, t: &Texture, slot: u32) {
        self.machine().table.write(slot as usize * size_of::<u64>(), &[t.resource()]);
    }

    // ---- The end ----

    /// Releases all that belongs to the device, whether it still works or not.
    pub(super) fn let_go(&mut self) {
        self.stop_encoding();
        self.commands = None;
        // What can't be waited for was never sent
        let _ = self.wait_idle();
        self.sent.clear();
        self.retired.clear();
        self.gray.clear();
        self.color.clear();
        self.images.clear();
        self.layers.clear();
        self.readable.clear();
        for s in &mut self.shaders {
            s.pipeline = None;
        }
        self.pipelines = Pipelines::default();
        self.flights = Default::default();
        self.target = None;
        self.drawable = None;
        self.machine = None;
        self.free_slots.clear();
        self.next_slot = OWN_SLOTS;
        self.broken = None;
    }

    /// What Metal has said since the last call, with [`Options::debug`].
    pub fn messages(&mut self) -> Vec<String> {
        self.done();
        std::mem::take(&mut self.said)
    }
}

/// The biggest side every Mac can do
pub(super) const MOST_PIXELS: u32 = 16384;

impl Drop for Gpu {
    fn drop(&mut self) {
        self.let_go();
    }
}
