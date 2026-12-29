//! The renderer: what lives as long as the device. Frames in flight, descriptors, textures.

use std::borrow::Cow;
use std::ffi::{CStr, c_void};
use std::ptr::{from_ref, null};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::api as vk;
use super::debug::Log;
use super::device::{Device, Instance, Window};
use super::layers::Pooled;
use super::memory::{Block, Buffer, Place};
use super::render::{Recording, gamma_numbers};
use super::shaders::{MAIN_PS, MAIN_VS};
use super::swap::Swap;
use super::{Error, check};

/// Which graphics card to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Card {
    /// The one the system names first
    #[default]
    Display,
    /// The one that needs the least power
    Saving,
    /// The fastest
    Fast,
    /// None: a renderer on the CPU, like Mesa's lavapipe. Also used when there's nothing else.
    Software,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub card: Card,
    /// The checks of the Khronos validation layer if it's installed, slow. What they say is in [`Gpu::messages`].
    pub debug: bool,
    /// Measure how long the card takes, see [`Gpu::gpu_ms`]
    pub timing: bool,
}

/// Something with pixels on the card.
#[derive(Clone, Copy, Default)]
pub(super) struct Texture {
    pub(super) image: vk::Image,
    /// All levels, for shaders
    pub(super) view: vk::ImageView,
    /// For painting into it, null when that's not possible
    pub(super) framebuffer: vk::Framebuffer,
    pub(super) place: Place,
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) mips: u32,
    pub(super) format: u32,
    pub(super) state: State,
    /// Its place in the table of textures, 0 for none
    pub(super) slot: u32,
    /// The image belongs to the swapchain
    pub(super) borrowed: bool,
}

/// What a texture is ready for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum State {
    #[default]
    New,
    Target,
    Read,
    CopyDest,
    CopySource,
    Present,
}

/// One of the frames in flight. Its memory is reused when the card is done with `fence`.
#[derive(Clone, Copy, Default)]
pub(super) struct Flight {
    pub(super) pool: vk::CommandPool,
    pub(super) list: vk::CommandBuffer,
    pub(super) fence: u64,
    /// The records, which the card reads over the bus
    pub(super) buffer: Buffer,
    /// The descriptors of `buffer` and the samplers
    pub(super) set: vk::DescriptorSet,
    /// Signaled when the window's image may be painted into
    pub(super) acquired: vk::Semaphore,
    pub(super) timed: bool,
}

/// What the card may still use.
pub(super) enum Garbage {
    /// Also only a view, a framebuffer or a place in the table
    Texture(Texture),
    Buffer(Buffer),
    Pipeline(vk::Pipeline),
}

/// To free when the card is done with `fence`.
pub(super) struct Retired {
    pub(super) what: Garbage,
    pub(super) fence: u64,
}

pub(super) struct AppShader {
    pub(super) code: Cow<'static, [u8]>,
    /// Null until it's drawn first
    pub(super) pipeline: vk::Pipeline,
}

/// Null until they're needed, except for the main one.
#[derive(Clone, Copy, Default)]
pub(super) struct Pipelines {
    pub(super) main: vk::Pipeline,
    pub(super) blur: vk::Pipeline,
    pub(super) grow: vk::Pipeline,
    pub(super) copy: vk::Pipeline,
    pub(super) mips: vk::Pipeline,
}

/// Where shaders find what they read.
#[derive(Clone, Copy, Default)]
struct Descriptors {
    samplers: [vk::Sampler; 3],
    frame_sets: vk::DescriptorSetLayout,
    table_sets: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
}

/// The renderer. It isn't for more than one thread.
pub struct Gpu {
    /// `card` changes when it goes on without the card that was asked for
    pub(super) options: Options,
    pub(super) w: u32,
    pub(super) h: u32,
    card_name: String,
    pub(super) gpu_ms: f32,
    pub(super) losses: u32,
    pub(super) lost_at: Option<Instant>,
    /// `None` for one that draws into memory
    pub(super) window: Option<Window>,
    pub(super) log: Arc<Log>,

    /// `None` after a loss, until the next frame. All that follows down to `queries` belongs to it.
    pub(super) device: Option<Box<Device>>,
    pub(super) blocks: Vec<Block>,
    /// A semaphore that counts frames
    pub(super) fence: vk::Semaphore,
    /// The last one given to the queue
    pub(super) fence_value: u64,
    pub(super) flights: [Flight; IN_FLIGHT],
    pub(super) flight: usize,
    pub(super) list: vk::CommandBuffer,
    pub(super) retired: Vec<Retired>,
    /// Commands are being recorded
    pub(super) recording: bool,
    /// Between vkCmdBeginRenderPass and its end
    pub(super) in_pass: bool,
    /// The format of what is shown, and of layers. BGRA unless the window can't
    pub(super) format: u32,
    /// One for each format that is painted into: `format`, half floats for blurs and RGBA for pictures
    passes: [vk::RenderPass; 3],
    descriptors: Descriptors,
    pub(super) layout: vk::PipelineLayout,
    pub(super) table: vk::DescriptorSet,
    /// One transparent texel, in every place of the table without a texture
    pub(super) nothing: Texture,
    pub(super) pipelines: Pipelines,
    pub(super) free_slots: Vec<u32>,
    pub(super) next_slot: u32,
    pub(super) swap: Swap,
    /// The window's images, or the one texture that is drawn to without a window
    pub(super) targets: Vec<Texture>,
    /// Which of them was drawn last
    pub(super) drawn: usize,
    pub(super) gray: Vec<Texture>,
    pub(super) color: Vec<Texture>,
    /// By [`ImageId`](oxblood_core::ImageId)
    pub(super) images: Vec<Texture>,
    pub(super) layers: Vec<Pooled>,
    pub(super) queries: vk::QueryPool,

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
}

/// The table of textures, see shaders/common.hlsl
pub(super) const TABLE_SIZE: u32 = 16384;
pub(super) const GRAY_PAGES: u32 = 1;
pub(super) const COLOR_PAGES: u32 = 65;
pub(super) const MAX_PAGES: u32 = 64;
/// The renderer's layers, then the pictures by their id
const OWN_SLOTS: u32 = 129;
pub(super) const FIRST_IMAGE: u32 = 1024;
pub(super) const IN_FLIGHT: usize = 2;

impl Gpu {
    /// A renderer for a window on Wayland. `w` and `h` are its size in pixels.
    ///
    /// # Safety
    ///
    /// `display` and `surface` have to be a `wl_display` and a `wl_surface` of libwayland that exist until the renderer
    /// is dropped.
    pub unsafe fn wayland(
        display: *mut c_void,
        surface: *mut c_void,
        w: u32,
        h: u32,
        options: Options,
    ) -> Result<Self, Error> {
        Self::open(Some(Window { display, surface }), w, h, options)
    }

    /// A renderer that draws into memory, see [`Gpu::read_back`].
    pub fn headless(w: u32, h: u32, options: Options) -> Result<Self, Error> {
        Self::open(None, w, h, options)
    }

    fn open(window: Option<Window>, w: u32, h: u32, options: Options) -> Result<Self, Error> {
        let mut gpu = Self {
            options,
            w: w.max(1),
            h: h.max(1),
            card_name: String::new(),
            gpu_ms: 0.0,
            losses: 0,
            lost_at: None,
            window,
            log: Arc::default(),
            device: None,
            blocks: Vec::new(),
            fence: vk::Semaphore::NULL,
            fence_value: 0,
            flights: Default::default(),
            flight: 0,
            list: vk::CommandBuffer::NULL,
            retired: Vec::new(),
            recording: false,
            in_pass: false,
            format: vk::BGRA8,
            passes: Default::default(),
            descriptors: Descriptors::default(),
            layout: vk::PipelineLayout::NULL,
            table: vk::DescriptorSet::NULL,
            nothing: Texture::default(),
            pipelines: Pipelines::default(),
            free_slots: Vec::new(),
            next_slot: OWN_SLOTS,
            swap: Swap::default(),
            targets: Vec::new(),
            drawn: 0,
            gray: Vec::new(),
            color: Vec::new(),
            images: Vec::new(),
            layers: Vec::new(),
            queries: vk::QueryPool::NULL,
            pass_vs: &[],
            blur_ps: &[],
            grow_ps: &[],
            mips_ps: &[],
            shaders: Vec::new(),
            gamma: gamma_numbers(1.8),
            contrast: 1.0,
            frame: Recording::default(),
        };
        gpu.build()?;
        Ok(gpu)
    }

    /// Width and height in pixels
    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    /// Which card is in use. [`Card::Software`] also when that's all there is, or when the one that was asked for got
    /// lost twice.
    pub fn card(&self) -> Card {
        self.options.card
    }

    /// The name of the card in use
    pub fn card_name(&self) -> &str {
        &self.card_name
    }

    /// How long the card took for the last frame it finished, in milliseconds, with [`Options::timing`]
    pub fn gpu_ms(&self) -> f32 {
        self.gpu_ms
    }

    /// How often the device was lost
    pub fn losses(&self) -> u32 {
        self.losses
    }

    /// Makes everything from the instance on. What an app registered stays valid, but textures are empty. After a
    /// failure [`Gpu::let_go`] frees what there is.
    pub(super) fn build(&mut self) -> Result<(), Error> {
        let instance = Instance::open(self.window, self.options.debug.then_some(&*self.log))?;
        let chosen = instance.choose(self.options.card)?;
        let device = Device::open(instance, &chosen)?;
        if chosen.is_software {
            self.options.card = Card::Software;
        }
        self.card_name = chosen.name;
        self.device = Some(Box::new(device));
        self.fence = self.make_semaphore(true)?;
        self.fence_value = 0;

        if self.window.is_some() {
            self.choose_format()?;
        }
        for (i, format) in [self.format, vk::RGBA16F, vk::RGBA8].into_iter().enumerate() {
            self.passes[i] = self.make_pass(format)?;
        }
        self.make_layouts()?;
        self.make_sets()?;
        self.pipelines.main = self.make_pipeline(MAIN_VS, MAIN_PS, self.format, vk::OVER)?;

        if self.options.timing {
            let d = self.device();
            let info = vk::QueryPoolCreateInfo { count: 2 * IN_FLIGHT as u32, ..vk::QueryPoolCreateInfo::DEFAULT };
            // SAFETY: the info points at nothing
            self.queries = unsafe { d.create(d.fns.create_query_pool, &info, "vkCreateQueryPool") }?;
        }
        self.make_nothing()?;
        if self.window.is_some() {
            self.make_swapchain()?;
        } else {
            let t = self.make_texture(self.w, self.h, 1, self.format, true)?;
            self.targets.push(t);
        }
        Ok(())
    }

    /// What everything here is made with. Only a lost device leaves none, and [`Gpu::render`] makes one before it draws.
    pub(super) fn device(&self) -> &Device {
        self.device.as_deref().expect("a device while something of it is in use")
    }

    /// One that counts frames, or an ordinary one for the window.
    pub(super) fn make_semaphore(&self, counting: bool) -> Result<vk::Semaphore, Error> {
        let d = self.device();
        let counter = vk::SemaphoreTypeCreateInfo::DEFAULT;
        let next = if counting { from_ref(&counter).cast() } else { null() };
        let info = vk::SemaphoreCreateInfo { next, ..vk::SemaphoreCreateInfo::DEFAULT };
        // SAFETY: `counter` lives until the call returns
        unsafe { d.create(d.fns.create_semaphore, &info, "vkCreateSemaphore") }
    }

    // ---- Pipelines and what they read ----

    fn make_pass(&self, format: u32) -> Result<vk::RenderPass, Error> {
        let d = self.device();
        let info = vk::RenderPassCreateInfo {
            attachments: &vk::AttachmentDescription { format, ..vk::AttachmentDescription::DEFAULT },
            subpasses: &vk::SubpassDescription {
                colors: &vk::AttachmentReference::DEFAULT,
                ..vk::SubpassDescription::DEFAULT
            },
            dependencies: &vk::SubpassDependency::DEFAULT,
            ..vk::RenderPassCreateInfo::DEFAULT
        };
        // SAFETY: all that `info` points at lives as long as it
        unsafe { d.create(d.fns.create_render_pass, &info, "vkCreateRenderPass") }
    }

    pub(super) fn pass_for(&self, format: u32) -> vk::RenderPass {
        if format == vk::RGBA16F {
            self.passes[1]
        } else if format == self.format {
            self.passes[0]
        } else {
            self.passes[2]
        }
    }

    /// What the shaders find where, see the table in shaders/common.hlsl.
    fn make_layouts(&mut self) -> Result<(), Error> {
        for (i, beyond) in [2, 0, 1].into_iter().enumerate() {
            let d = self.device();
            let info = vk::SamplerCreateInfo { beyond: [beyond; 3], ..vk::SamplerCreateInfo::DEFAULT };
            // SAFETY: the info points at nothing
            self.descriptors.samplers[i] = unsafe { d.create(d.fns.create_sampler, &info, "vkCreateSampler") }?;
        }
        let binding = |at, what| vk::DescriptorSetLayoutBinding { at, what, ..vk::DescriptorSetLayoutBinding::DEFAULT };
        let samplers = &self.descriptors.samplers;
        let sampler = |at, i: usize| vk::DescriptorSetLayoutBinding {
            samplers: &samplers[i],
            ..binding(at, vk::DESCRIPTOR_SAMPLER)
        };
        let bindings = [
            binding(0, vk::DESCRIPTOR_BUFFER),
            binding(1, vk::DESCRIPTOR_BUFFER),
            binding(2, vk::DESCRIPTOR_BUFFER),
            binding(3, vk::DESCRIPTOR_BUFFER),
            sampler(4, 0),
            sampler(5, 1),
            sampler(6, 2),
        ];
        let info = vk::DescriptorSetLayoutCreateInfo {
            count: bindings.len() as u32,
            bindings: bindings.as_ptr(),
            ..vk::DescriptorSetLayoutCreateInfo::DEFAULT
        };
        let d = self.device();
        // SAFETY: the bindings live until the call returns, and so do the samplers
        let frame_sets = unsafe { d.create(d.fns.create_descriptor_set_layout, &info, "vkCreateDescriptorSetLayout") }?;
        self.descriptors.frame_sets = frame_sets;

        // Places in the table change while frames that don't look at them are on their way
        let flags = vk::DescriptorSetLayoutBindingFlagsCreateInfo {
            // UPDATE_AFTER_BIND, UPDATE_UNUSED_WHILE_PENDING and PARTIALLY_BOUND
            flags: &7,
            ..vk::DescriptorSetLayoutBindingFlagsCreateInfo::DEFAULT
        };
        let info = vk::DescriptorSetLayoutCreateInfo {
            next: from_ref(&flags).cast(),
            // UPDATE_AFTER_BIND_POOL
            flags: 2,
            count: 1,
            bindings: &vk::DescriptorSetLayoutBinding { count: TABLE_SIZE, ..binding(0, vk::DESCRIPTOR_IMAGE) },
            ..vk::DescriptorSetLayoutCreateInfo::DEFAULT
        };
        let d = self.device();
        // SAFETY: all that `info` points at lives as long as it
        let table_sets = unsafe { d.create(d.fns.create_descriptor_set_layout, &info, "vkCreateDescriptorSetLayout") }?;
        self.descriptors.table_sets = table_sets;

        let sets = [frame_sets, table_sets];
        let info = vk::PipelineLayoutCreateInfo {
            set_count: sets.len() as u32,
            sets: sets.as_ptr(),
            push_count: 1,
            push: &vk::PushConstantRange { size: 64, ..vk::PushConstantRange::DEFAULT },
            ..vk::PipelineLayoutCreateInfo::DEFAULT
        };
        let d = self.device();
        // SAFETY: all that `info` points at lives as long as it
        self.layout = unsafe { d.create(d.fns.create_pipeline_layout, &info, "vkCreatePipelineLayout") }?;
        Ok(())
    }

    /// The frames in flight with their descriptors, and the table of textures.
    fn make_sets(&mut self) -> Result<(), Error> {
        let n = IN_FLIGHT as u32;
        let sizes = [
            vk::DescriptorPoolSize { what: vk::DESCRIPTOR_BUFFER, count: 4 * n },
            vk::DescriptorPoolSize { what: vk::DESCRIPTOR_SAMPLER, count: 3 * n },
            vk::DescriptorPoolSize { what: vk::DESCRIPTOR_IMAGE, count: TABLE_SIZE },
        ];
        let info = vk::DescriptorPoolCreateInfo {
            sets: n + 1,
            count: sizes.len() as u32,
            sizes: sizes.as_ptr(),
            ..vk::DescriptorPoolCreateInfo::DEFAULT
        };
        let d = self.device();
        // SAFETY: the sizes live until the call returns
        self.descriptors.pool = unsafe { d.create(d.fns.create_descriptor_pool, &info, "vkCreateDescriptorPool") }?;

        let Descriptors { frame_sets, table_sets, pool, .. } = self.descriptors;
        let layouts = [frame_sets, frame_sets, table_sets];
        let info = vk::DescriptorSetAllocateInfo {
            pool,
            count: layouts.len() as u32,
            layouts: layouts.as_ptr(),
            ..vk::DescriptorSetAllocateInfo::DEFAULT
        };
        let mut sets = [vk::DescriptorSet::NULL; IN_FLIGHT + 1];
        let d = self.device();
        // SAFETY: there's room for as many sets as there are layouts
        let made = unsafe { (d.fns.allocate_descriptor_sets)(d.handle, &info, sets.as_mut_ptr()) };
        check(made, "vkAllocateDescriptorSets")?;
        self.table = sets[IN_FLIGHT];

        self.flights = Default::default();
        for (i, &set) in sets[..IN_FLIGHT].iter().enumerate() {
            self.flights[i].set = set;
            let d = self.device();
            let info = vk::CommandPoolCreateInfo { family: d.family, ..vk::CommandPoolCreateInfo::DEFAULT };
            // SAFETY: the info points at nothing
            let pool = unsafe { d.create(d.fns.create_command_pool, &info, "vkCreateCommandPool") }?;
            self.flights[i].pool = pool;
            let info = vk::CommandBufferAllocateInfo { pool, ..vk::CommandBufferAllocateInfo::DEFAULT };
            let mut list = vk::CommandBuffer::NULL;
            let d = self.device();
            // SAFETY: it's asked for one list
            let made = unsafe { (d.fns.allocate_command_buffers)(d.handle, &info, &mut list) };
            check(made, "vkAllocateCommandBuffers")?;
            self.flights[i].list = list;
            if self.window.is_some() {
                self.flights[i].acquired = self.make_semaphore(false)?;
            }
        }
        self.flight = 0;
        Ok(())
    }

    /// The texel for places without a texture. Reading one of those gives transparent black, as in Direct3D.
    fn make_nothing(&mut self) -> Result<(), Error> {
        self.nothing = self.make_image(1, 1, 1, vk::RGBA8, false)?;
        self.begin_commands()?;
        let mut nothing = self.nothing;
        self.clear_new(&mut nothing);
        self.nothing = nothing;
        self.submit()?;
        let images = [vk::DescriptorImageInfo { view: nothing.view, ..vk::DescriptorImageInfo::DEFAULT }; 1024];
        for first in (0..TABLE_SIZE).step_by(images.len()) {
            self.describe_all(&images, first);
        }
        Ok(())
    }

    fn make_module(&self, code: &[u8]) -> Result<vk::ShaderModule, Error> {
        // Drivers believe what they're given, so at least it has to begin like SPIR-V
        if code.len() < 20 || !code.len().is_multiple_of(4) || !code.starts_with(&[3, 2, 0x23, 7]) {
            return Err(Error::new("a shader that isn't SPIR-V"));
        }
        // SAFETY: any bytes are a number
        let words = match unsafe { code.align_to::<u32>() } {
            ([], words, []) => Cow::Borrowed(words),
            _ => code.as_chunks().0.iter().map(|&b| u32::from_ne_bytes(b)).collect(),
        };
        let d = self.device();
        let info = vk::ShaderModuleCreateInfo {
            size: code.len(),
            code: words.as_ptr(),
            ..vk::ShaderModuleCreateInfo::DEFAULT
        };
        // SAFETY: the code lives until the call returns
        unsafe { d.create(d.fns.create_shader_module, &info, "vkCreateShaderModule") }
    }

    /// The function of `vs` is called `vs` and that of `ps` is called `ps`.
    pub(super) fn make_pipeline(
        &self,
        vs: &[u8],
        ps: &[u8],
        format: u32,
        blend: vk::PipelineColorBlendAttachmentState,
    ) -> Result<vk::Pipeline, Error> {
        let d = self.device();
        // SAFETY: the module was just made, and pipelines don't need it once they are there
        let drop_module = |m| unsafe { d.destroy(d.fns.destroy_shader_module, m) };
        let vertices = self.make_module(vs)?;
        let pixels = self.make_module(ps).inspect_err(|_| drop_module(vertices))?;
        let stage = |stage, module, name: &'static CStr| vk::PipelineShaderStageCreateInfo {
            stage,
            module,
            name: name.as_ptr(),
            ..vk::PipelineShaderStageCreateInfo::DEFAULT
        };
        let stages = [stage(vk::SHADER_VERTEX, vertices, c"vs"), stage(vk::SHADER_FRAGMENT, pixels, c"ps")];
        // Viewport and scissor
        let states = [0, 1];
        let info = vk::GraphicsPipelineCreateInfo {
            stage_count: stages.len() as u32,
            stages: stages.as_ptr(),
            vertex: &vk::PipelineVertexInputStateCreateInfo::DEFAULT,
            assembly: &vk::PipelineInputAssemblyStateCreateInfo::DEFAULT,
            viewport: &vk::PipelineViewportStateCreateInfo::DEFAULT,
            raster: &vk::PipelineRasterizationStateCreateInfo::DEFAULT,
            samples: &vk::PipelineMultisampleStateCreateInfo::DEFAULT,
            blend: &vk::PipelineColorBlendStateCreateInfo {
                targets: &blend,
                ..vk::PipelineColorBlendStateCreateInfo::DEFAULT
            },
            dynamics: &vk::PipelineDynamicStateCreateInfo {
                count: states.len() as u32,
                states: states.as_ptr(),
                ..vk::PipelineDynamicStateCreateInfo::DEFAULT
            },
            layout: self.layout,
            pass: self.pass_for(format),
            ..vk::GraphicsPipelineCreateInfo::DEFAULT
        };
        let mut pipeline = vk::Pipeline::NULL;
        // SAFETY: all that `info` points at lives as long as it, and it's one pipeline
        let made = unsafe {
            (d.fns.create_graphics_pipelines)(d.handle, vk::PipelineCache::NULL, 1, &info, null(), &mut pipeline)
        };
        drop_module(vertices);
        drop_module(pixels);
        check(made, "vkCreateGraphicsPipelines")?;
        Ok(pipeline)
    }

    // ---- Waiting for the card ----

    /// How many frames the card is done with. Everything when it's lost.
    fn done(&self) -> u64 {
        let Some(d) = &self.device else { return self.fence_value };
        let mut value = 0;
        // SAFETY: the semaphore is of this device
        let asked = unsafe { (d.fns.get_semaphore_counter_value)(d.handle, self.fence, &mut value) };
        if asked < 0 { self.fence_value } else { value }
    }

    pub(super) fn wait_for(&self, value: u64) -> Result<(), Error> {
        if self.done() >= value {
            return Ok(());
        }
        let d = self.device();
        let info = vk::SemaphoreWaitInfo { semaphores: &self.fence, values: &value, ..vk::SemaphoreWaitInfo::DEFAULT };
        // After ten seconds a card hangs. A processor that draws may just be busy.
        let patience = Duration::from_secs(if self.options.card == Card::Software { 60 } else { 10 });
        // SAFETY: the semaphore and the value live until the call returns
        let waited = unsafe { (d.fns.wait_semaphores)(d.handle, &info, patience.as_nanos() as u64) };
        check(if waited == vk::TIMED_OUT { vk::DEVICE_LOST } else { waited }, "vkWaitSemaphores")
    }

    pub(super) fn wait_idle(&self) -> Result<(), Error> {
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
            let what = self.retired.swap_remove(i).what;
            if let Garbage::Texture(Texture { slot: slot @ 1.., .. }) = what {
                self.describe(self.nothing.view, slot);
                if slot < FIRST_IMAGE {
                    self.free_slots.push(slot);
                }
            }
            self.free(what);
        }
    }

    /// Frees it at once.
    fn free(&mut self, what: Garbage) {
        match what {
            Garbage::Texture(t) => self.free_texture(t),
            Garbage::Buffer(b) => self.drop_buffer(b),
            Garbage::Pipeline(p) => self.drop_pipeline(p),
        }
    }

    fn drop_pipeline(&self, pipeline: vk::Pipeline) {
        let d = self.device();
        // SAFETY: callers do this when the card is done with it, and forget it
        unsafe { d.destroy(d.fns.destroy_pipeline, pipeline) };
    }

    pub(super) fn free_texture(&mut self, t: Texture) {
        let d = self.device();
        // SAFETY: callers do this when the card is done with it, and forget it
        unsafe {
            d.destroy(d.fns.destroy_framebuffer, t.framebuffer);
            d.destroy(d.fns.destroy_image_view, t.view);
            if !t.borrowed {
                d.destroy(d.fns.destroy_image, t.image);
            }
        }
        self.give_back(t.place);
    }

    /// Frees it and its place in the table once the frame being made, and all before it, are done.
    pub(super) fn retire(&mut self, what: Garbage) {
        self.retired.push(Retired { what, fence: self.fence_value + 1 });
    }

    // ---- Textures and their places in the table ----

    /// An image with a view, and a framebuffer if it can be painted into. It's in no state yet.
    pub(super) fn make_image(
        &mut self,
        w: u32,
        h: u32,
        mips: u32,
        format: u32,
        target: bool,
    ) -> Result<Texture, Error> {
        let mut t = Texture { w, h, mips, format, ..Texture::default() };
        match self.fill_image(&mut t, target) {
            Ok(()) => Ok(t),
            Err(e) => {
                self.free_texture(t);
                Err(e)
            }
        }
    }

    fn fill_image(&mut self, t: &mut Texture, target: bool) -> Result<(), Error> {
        let mut usage = vk::IMAGE_COPY_SOURCE | vk::IMAGE_COPY_DEST | vk::IMAGE_SAMPLED;
        if target || t.mips > 1 {
            usage |= vk::IMAGE_TARGET;
        }
        let info = vk::ImageCreateInfo {
            format: t.format,
            w: t.w,
            h: t.h,
            mips: t.mips,
            usage,
            ..vk::ImageCreateInfo::DEFAULT
        };
        let mut wanted = vk::MemoryRequirements::DEFAULT;
        let d = self.device();
        // SAFETY: the info points at nothing
        unsafe {
            t.image = d.create(d.fns.create_image, &info, "vkCreateImage")?;
            (d.fns.get_image_memory_requirements)(d.handle, t.image, &mut wanted);
        }
        t.place = self.place(wanted)?;
        let d = self.device();
        // SAFETY: the place is as the image wants it, and nothing else is there
        let bound = unsafe { (d.fns.bind_image_memory)(d.handle, t.image, t.place.memory, t.place.at) };
        check(bound, "vkBindImageMemory")?;
        t.view = self.make_view(t, vk::ImageSubresourceRange::DEFAULT)?;
        if target {
            t.framebuffer = self.make_framebuffer(t.view, t.format, t.w, t.h)?;
        }
        Ok(())
    }

    pub(super) fn make_view(&self, t: &Texture, part: vk::ImageSubresourceRange) -> Result<vk::ImageView, Error> {
        let d = self.device();
        let info =
            vk::ImageViewCreateInfo { image: t.image, format: t.format, part, ..vk::ImageViewCreateInfo::DEFAULT };
        // SAFETY: the info points at nothing, and the image exists
        unsafe { d.create(d.fns.create_image_view, &info, "vkCreateImageView") }
    }

    pub(super) fn make_framebuffer(
        &self,
        view: vk::ImageView,
        format: u32,
        w: u32,
        h: u32,
    ) -> Result<vk::Framebuffer, Error> {
        let d = self.device();
        let info = vk::FramebufferCreateInfo {
            pass: self.pass_for(format),
            views: &view,
            w,
            h,
            ..vk::FramebufferCreateInfo::DEFAULT
        };
        // SAFETY: the view lives until the call returns
        unsafe { d.create(d.fns.create_framebuffer, &info, "vkCreateFramebuffer") }
    }

    /// A texture with a place in the table.
    pub(super) fn make_texture(
        &mut self,
        w: u32,
        h: u32,
        mips: u32,
        format: u32,
        target: bool,
    ) -> Result<Texture, Error> {
        // Not in the table yet, so it can go back at any time
        let slot = self.take_slot()?;
        match self.make_image(w, h, mips, format, target) {
            Ok(mut t) => {
                t.slot = slot;
                self.describe(t.view, slot);
                Ok(t)
            }
            Err(e) => {
                self.free_slots.push(slot);
                Err(e)
            }
        }
    }

    pub(super) fn take_slot(&mut self) -> Result<u32, Error> {
        if let Some(slot) = self.free_slots.pop() {
            return Ok(slot);
        }
        if self.next_slot >= FIRST_IMAGE {
            return Err(Error { code: vk::OUT_OF_MEMORY, what: "more than 890 layers".into() });
        }
        self.next_slot += 1;
        Ok(self.next_slot - 1)
    }

    /// Puts a view into the table.
    pub(super) fn describe(&self, view: vk::ImageView, slot: u32) {
        self.describe_all(&[vk::DescriptorImageInfo { view, ..vk::DescriptorImageInfo::DEFAULT }], slot);
    }

    fn describe_all(&self, images: &[vk::DescriptorImageInfo], first: u32) {
        let d = self.device();
        let write = vk::WriteDescriptorSet {
            set: self.table,
            first,
            count: images.len() as u32,
            what: vk::DESCRIPTOR_IMAGE,
            images: images.as_ptr(),
            ..vk::WriteDescriptorSet::DEFAULT
        };
        // SAFETY: the views live until the call returns, and no frame on its way looks at these places
        unsafe { (d.fns.update_descriptor_sets)(d.handle, 1, &write, 0, null()) };
    }

    // ---- The end ----

    /// Releases all that belongs to the device, whether it still works or not.
    pub(super) fn let_go(&mut self) {
        let Some(d) = &self.device else { return };
        // SAFETY: there's only this thread
        unsafe { (d.fns.wait_idle)(d.handle) };

        for list in [&mut self.targets, &mut self.gray, &mut self.color, &mut self.images].map(std::mem::take) {
            for t in list {
                self.free_texture(t);
            }
        }
        for p in std::mem::take(&mut self.layers) {
            self.free_texture(p.texture);
        }
        for r in std::mem::take(&mut self.retired) {
            self.free(r.what);
        }
        let nothing = std::mem::take(&mut self.nothing);
        self.free_texture(nothing);
        for i in 0..self.shaders.len() {
            let pipeline = std::mem::take(&mut self.shaders[i].pipeline);
            self.drop_pipeline(pipeline);
        }
        let Pipelines { main, blur, grow, copy, mips } = std::mem::take(&mut self.pipelines);
        for pipeline in [main, blur, grow, copy, mips] {
            self.drop_pipeline(pipeline);
        }
        self.drop_swapchain();
        self.swap = Swap::default();

        let flights = std::mem::take(&mut self.flights);
        let blocks = std::mem::take(&mut self.blocks);
        for f in &flights {
            self.drop_buffer(f.buffer);
        }
        for b in blocks {
            self.free_memory(b.memory);
        }
        let passes = std::mem::take(&mut self.passes);
        let Descriptors { samplers, frame_sets, table_sets, pool } = std::mem::take(&mut self.descriptors);
        let layout = std::mem::take(&mut self.layout);
        let queries = std::mem::take(&mut self.queries);
        let fence = std::mem::take(&mut self.fence);
        let d = self.device();
        // SAFETY: nothing runs anymore, and nobody knows them from now on
        unsafe {
            for f in flights {
                d.destroy(d.fns.destroy_command_pool, f.pool);
                d.destroy(d.fns.destroy_semaphore, f.acquired);
            }
            for pass in passes {
                d.destroy(d.fns.destroy_render_pass, pass);
            }
            d.destroy(d.fns.destroy_query_pool, queries);
            d.destroy(d.fns.destroy_descriptor_pool, pool);
            d.destroy(d.fns.destroy_pipeline_layout, layout);
            d.destroy(d.fns.destroy_descriptor_set_layout, frame_sets);
            d.destroy(d.fns.destroy_descriptor_set_layout, table_sets);
            for sampler in samplers {
                d.destroy(d.fns.destroy_sampler, sampler);
            }
            d.destroy(d.fns.destroy_semaphore, fence);
        }
        self.device = None;
        self.fence_value = 0;
        self.free_slots.clear();
        self.next_slot = OWN_SLOTS;
        self.recording = false;
        self.in_pass = false;
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.let_go();
    }
}
