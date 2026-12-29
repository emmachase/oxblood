//! The part of Vulkan 1.2 that the renderer uses, named as in vulkan_core.h without the prefixes. `kind` is `sType`.

use std::ffi::{CStr, c_char, c_void};
use std::ptr::null;

use super::Error;

pub const API_1_2: u32 = 0x402000;

pub const R8: u32 = 9;
pub const RGBA8: u32 = 37;
pub const BGRA8: u32 = 44;
pub const RGBA16F: u32 = 97;

pub const LAYOUT_UNDEFINED: u32 = 0;
pub const LAYOUT_TARGET: u32 = 2;
pub const LAYOUT_READ: u32 = 5;
pub const LAYOUT_COPY_SOURCE: u32 = 6;
pub const LAYOUT_COPY_DEST: u32 = 7;
pub const LAYOUT_PRESENT: u32 = 1000001002;

pub const STAGE_TOP: u32 = 1;
pub const STAGE_FRAGMENT: u32 = 0x80;
pub const STAGE_TARGET: u32 = 0x400;
pub const STAGE_COPY: u32 = 0x1000;
pub const STAGE_END: u32 = 0x2000;
pub const STAGE_HOST: u32 = 0x4000;

pub const ACCESS_SHADER_READ: u32 = 0x20;
pub const ACCESS_TARGET_WRITE: u32 = 0x100;
/// Reading and writing
pub const ACCESS_TARGET: u32 = 0x180;
pub const ACCESS_COPY_READ: u32 = 0x800;
pub const ACCESS_COPY_WRITE: u32 = 0x1000;
pub const ACCESS_HOST_READ: u32 = 0x2000;

pub const NOT_READY: i32 = 1;
pub const TIMED_OUT: i32 = 2;
pub const SUBOPTIMAL: i32 = 1000001003;
pub const OUT_OF_MEMORY: i32 = -2;
pub const DEVICE_LOST: i32 = -4;
pub const SURFACE_LOST: i32 = -1000000000;
pub const OUT_OF_DATE: i32 = -1000001004;

pub const SHADER_VERTEX: u32 = 1;
pub const SHADER_FRAGMENT: u32 = 0x10;
/// For vertices and pixels
pub const SHADERS: u32 = SHADER_VERTEX | SHADER_FRAGMENT;

pub const IMAGE_COPY_SOURCE: u32 = 1;
pub const IMAGE_COPY_DEST: u32 = 2;
pub const IMAGE_SAMPLED: u32 = 4;
pub const IMAGE_TARGET: u32 = 0x10;

pub const BUFFER_COPY_SOURCE: u32 = 1;
pub const BUFFER_COPY_DEST: u32 = 2;
pub const BUFFER_STORAGE: u32 = 0x20;

pub const MEMORY_DEVICE_LOCAL: u32 = 1;
/// HOST_VISIBLE and HOST_COHERENT
pub const MEMORY_MAPPED: u32 = 6;
pub const MEMORY_HOST_CACHED: u32 = 8;

pub const DESCRIPTOR_SAMPLER: u32 = 0;
pub const DESCRIPTOR_IMAGE: u32 = 2;
pub const DESCRIPTOR_BUFFER: u32 = 7;

pub const PRESENT_IMMEDIATE: u32 = 0;
pub const PRESENT_MAILBOX: u32 = 1;
pub const PRESENT_FIFO: u32 = 2;

/// VkPhysicalDeviceType
pub const TYPE_INTEGRATED: u32 = 1;
pub const TYPE_DISCRETE: u32 = 2;
pub const TYPE_VIRTUAL: u32 = 3;
pub const TYPE_CPU: u32 = 4;

pub const IGNORED: u32 = 0xffffffff;

macro_rules! handles {
    ($($name:ident($raw:ty)),* $(,)?) => {
        $(#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[repr(transparent)]
        pub struct $name($raw);

        impl $name {
            #[allow(dead_code, reason = "some are never compared or left out")]
            pub const NULL: Self = Self(0);
        })*
    };
}

// The first ones are pointers, the others always have 64 bits
handles! { Instance(usize), PhysicalDevice(usize), Device(usize), Queue(usize), CommandBuffer(usize) }
handles! {
    Buffer(u64), CommandPool(u64), DescriptorPool(u64), DescriptorSet(u64), DescriptorSetLayout(u64), DeviceMemory(u64),
    Fence(u64), Framebuffer(u64), Image(u64), ImageView(u64), Messenger(u64), Pipeline(u64), PipelineCache(u64),
    PipelineLayout(u64), QueryPool(u64), RenderPass(u64), Sampler(u64), Semaphore(u64), ShaderModule(u64), Surface(u64),
    Swapchain(u64),
}

/// A struct with `DEFAULT` from the values written next to its fields.
macro_rules! structs {
    ($($(#[$m:meta])* struct $name:ident { $($(#[$fm:meta])* $f:ident: $t:ty = $d:expr),* $(,)? })*) => {
        $($(#[$m])*
        #[derive(Clone, Copy)]
        #[repr(C)]
        pub struct $name { $($(#[$fm])* pub $f: $t),* }

        impl $name {
            pub const DEFAULT: Self = Self { $($f: $d),* };
        })*
    };
}

structs! {
    struct ApplicationInfo {
        kind: u32 = 0,
        next: *const c_void = null(),
        name: *const c_char = null(),
        version: u32 = 0,
        engine: *const c_char = null(),
        engine_version: u32 = 0,
        api: u32 = API_1_2,
    }

    struct InstanceCreateInfo {
        kind: u32 = 1,
        next: *const c_void = null(),
        flags: u32 = 0,
        app: *const ApplicationInfo = null(),
        layer_count: u32 = 0,
        layers: *const *const c_char = null(),
        extension_count: u32 = 0,
        extensions: *const *const c_char = null(),
    }

    struct MessengerCreateInfo {
        kind: u32 = 1000128004,
        next: *const c_void = null(),
        flags: u32 = 0,
        /// Warnings and errors
        severity: u32 = 0x1100,
        /// About how Vulkan is used, and how fast that is
        types: u32 = 6,
        call: Option<MessengerCallback> = None,
        data: *const c_void = null(),
    }

    struct DeviceQueueCreateInfo {
        kind: u32 = 2,
        next: *const c_void = null(),
        flags: u32 = 0,
        family: u32 = 0,
        count: u32 = 1,
        priorities: *const f32 = null(),
    }

    struct DeviceCreateInfo {
        kind: u32 = 3,
        next: *const c_void = null(),
        flags: u32 = 0,
        queue_count: u32 = 1,
        queues: *const DeviceQueueCreateInfo = null(),
        layer_count: u32 = 0,
        layers: *const *const c_char = null(),
        extension_count: u32 = 0,
        extensions: *const *const c_char = null(),
        features: *const c_void = null(),
    }

    /// Which number is what: see [`SAMPLED_IMAGE_ARRAY_DYNAMIC_INDEXING`].
    struct PhysicalDeviceFeatures2 {
        kind: u32 = 1000059000,
        next: *mut c_void = std::ptr::null_mut(),
        on: [u32; 55] = [0; 55],
    }

    struct PhysicalDeviceVulkan12Features {
        kind: u32 = 51,
        next: *mut c_void = std::ptr::null_mut(),
        on: [u32; 47] = [0; 47],
    }

    struct SubmitInfo {
        kind: u32 = 4,
        next: *const c_void = null(),
        wait_count: u32 = 0,
        waits: *const Semaphore = null(),
        wait_stages: *const u32 = null(),
        list_count: u32 = 1,
        lists: *const CommandBuffer = null(),
        signal_count: u32 = 0,
        signals: *const Semaphore = null(),
    }

    struct TimelineSemaphoreSubmitInfo {
        kind: u32 = 1000207003,
        next: *const c_void = null(),
        wait_count: u32 = 0,
        waits: *const u64 = null(),
        signal_count: u32 = 0,
        signals: *const u64 = null(),
    }

    struct SemaphoreCreateInfo {
        kind: u32 = 9,
        next: *const c_void = null(),
        flags: u32 = 0,
    }

    /// A semaphore that counts
    struct SemaphoreTypeCreateInfo {
        kind: u32 = 1000207002,
        next: *const c_void = null(),
        timeline: u32 = 1,
        first: u64 = 0,
    }

    struct SemaphoreWaitInfo {
        kind: u32 = 1000207004,
        next: *const c_void = null(),
        flags: u32 = 0,
        count: u32 = 1,
        semaphores: *const Semaphore = null(),
        values: *const u64 = null(),
    }

    struct MemoryAllocateInfo {
        kind: u32 = 5,
        next: *const c_void = null(),
        size: u64 = 0,
        memory_kind: u32 = 0,
    }

    struct MemoryRequirements {
        size: u64 = 0,
        align: u64 = 0,
        /// A bit for each kind of memory it can be in
        kinds: u32 = 0,
    }

    struct MemoryType { flags: u32 = 0, heap: u32 = 0 }
    struct MemoryHeap { size: u64 = 0, flags: u32 = 0 }

    struct PhysicalDeviceMemoryProperties {
        count: u32 = 0,
        kinds: [MemoryType; 32] = [MemoryType::DEFAULT; 32],
        heap_count: u32 = 0,
        heaps: [MemoryHeap; 16] = [MemoryHeap::DEFAULT; 16],
    }

    struct QueryPoolCreateInfo {
        kind: u32 = 11,
        next: *const c_void = null(),
        flags: u32 = 0,
        /// Timestamps
        what: u32 = 2,
        count: u32 = 0,
        statistics: u32 = 0,
    }

    struct BufferCreateInfo {
        kind: u32 = 12,
        next: *const c_void = null(),
        flags: u32 = 0,
        size: u64 = 0,
        usage: u32 = 0,
        sharing: u32 = 0,
        family_count: u32 = 0,
        families: *const u32 = null(),
    }

    struct ImageCreateInfo {
        kind: u32 = 14,
        next: *const c_void = null(),
        flags: u32 = 0,
        /// Flat
        dimension: u32 = 1,
        format: u32 = 0,
        w: u32 = 0,
        h: u32 = 0,
        depth: u32 = 1,
        mips: u32 = 1,
        layers: u32 = 1,
        samples: u32 = 1,
        tiling: u32 = 0,
        usage: u32 = 0,
        sharing: u32 = 0,
        family_count: u32 = 0,
        families: *const u32 = null(),
        layout: u32 = LAYOUT_UNDEFINED,
    }

    /// All levels unless it says otherwise
    struct ImageSubresourceRange {
        aspect: u32 = 1,
        first_mip: u32 = 0,
        mips: u32 = 0xffffffff,
        first_layer: u32 = 0,
        layers: u32 = 1,
    }

    struct ImageViewCreateInfo {
        kind: u32 = 15,
        next: *const c_void = null(),
        flags: u32 = 0,
        image: Image = Image::NULL,
        /// Flat
        dimension: u32 = 1,
        format: u32 = 0,
        swizzle: [u32; 4] = [0; 4],
        part: ImageSubresourceRange = ImageSubresourceRange::DEFAULT,
    }

    struct ShaderModuleCreateInfo {
        kind: u32 = 16,
        next: *const c_void = null(),
        flags: u32 = 0,
        /// In bytes
        size: usize = 0,
        code: *const u32 = null(),
    }

    struct PipelineShaderStageCreateInfo {
        kind: u32 = 18,
        next: *const c_void = null(),
        flags: u32 = 0,
        stage: u32 = 0,
        module: ShaderModule = ShaderModule::NULL,
        name: *const c_char = null(),
        constants: *const c_void = null(),
    }

    struct PipelineVertexInputStateCreateInfo {
        kind: u32 = 19,
        next: *const c_void = null(),
        flags: u32 = 0,
        binding_count: u32 = 0,
        bindings: *const c_void = null(),
        attribute_count: u32 = 0,
        attributes: *const c_void = null(),
    }

    /// A strip of triangles
    struct PipelineInputAssemblyStateCreateInfo {
        kind: u32 = 20,
        next: *const c_void = null(),
        flags: u32 = 0,
        topology: u32 = 4,
        restart: u32 = 0,
    }

    struct PipelineViewportStateCreateInfo {
        kind: u32 = 22,
        next: *const c_void = null(),
        flags: u32 = 0,
        viewport_count: u32 = 1,
        viewports: *const Viewport = null(),
        scissor_count: u32 = 1,
        scissors: *const Area = null(),
    }

    /// Solid, no culling
    struct PipelineRasterizationStateCreateInfo {
        kind: u32 = 23,
        next: *const c_void = null(),
        flags: u32 = 0,
        clamp: u32 = 0,
        discard: u32 = 0,
        fill: u32 = 0,
        cull: u32 = 0,
        front: u32 = 0,
        bias: u32 = 0,
        bias_numbers: [f32; 3] = [0.0; 3],
        line_width: f32 = 1.0,
    }

    struct PipelineMultisampleStateCreateInfo {
        kind: u32 = 24,
        next: *const c_void = null(),
        flags: u32 = 0,
        samples: u32 = 1,
        shading: u32 = 0,
        least: f32 = 0.0,
        mask: *const u32 = null(),
        alpha_to_coverage: u32 = 0,
        alpha_to_one: u32 = 0,
    }

    struct PipelineColorBlendAttachmentState {
        on: u32 = 0,
        src: u32 = 1,
        dest: u32 = 0,
        op: u32 = 0,
        src_a: u32 = 1,
        dest_a: u32 = 0,
        op_a: u32 = 0,
        mask: u32 = 15,
    }

    struct PipelineColorBlendStateCreateInfo {
        kind: u32 = 26,
        next: *const c_void = null(),
        flags: u32 = 0,
        logic: u32 = 0,
        logic_op: u32 = 0,
        count: u32 = 1,
        targets: *const PipelineColorBlendAttachmentState = null(),
        constants: [f32; 4] = [0.0; 4],
    }

    struct PipelineDynamicStateCreateInfo {
        kind: u32 = 27,
        next: *const c_void = null(),
        flags: u32 = 0,
        count: u32 = 0,
        states: *const u32 = null(),
    }

    struct GraphicsPipelineCreateInfo {
        kind: u32 = 28,
        next: *const c_void = null(),
        flags: u32 = 0,
        stage_count: u32 = 0,
        stages: *const PipelineShaderStageCreateInfo = null(),
        vertex: *const PipelineVertexInputStateCreateInfo = null(),
        assembly: *const PipelineInputAssemblyStateCreateInfo = null(),
        tessellation: *const c_void = null(),
        viewport: *const PipelineViewportStateCreateInfo = null(),
        raster: *const PipelineRasterizationStateCreateInfo = null(),
        samples: *const PipelineMultisampleStateCreateInfo = null(),
        depth: *const c_void = null(),
        blend: *const PipelineColorBlendStateCreateInfo = null(),
        dynamics: *const PipelineDynamicStateCreateInfo = null(),
        layout: PipelineLayout = PipelineLayout::NULL,
        pass: RenderPass = RenderPass::NULL,
        subpass: u32 = 0,
        base: Pipeline = Pipeline::NULL,
        base_index: i32 = -1,
    }

    struct PipelineLayoutCreateInfo {
        kind: u32 = 30,
        next: *const c_void = null(),
        flags: u32 = 0,
        set_count: u32 = 0,
        sets: *const DescriptorSetLayout = null(),
        push_count: u32 = 0,
        push: *const PushConstantRange = null(),
    }

    struct PushConstantRange { stages: u32 = SHADERS, at: u32 = 0, size: u32 = 0 }

    /// Linear between texels and levels
    struct SamplerCreateInfo {
        kind: u32 = 31,
        next: *const c_void = null(),
        flags: u32 = 0,
        larger: u32 = 1,
        smaller: u32 = 1,
        mips: u32 = 1,
        /// 0 repeat, 1 mirror, 2 clamp
        beyond: [u32; 3] = [0; 3],
        bias: f32 = 0.0,
        anisotropy: u32 = 0,
        most_anisotropy: f32 = 1.0,
        compare: u32 = 0,
        compare_op: u32 = 0,
        min_lod: f32 = 0.0,
        max_lod: f32 = 1000.0,
        border: u32 = 0,
        in_texels: u32 = 0,
    }

    struct DescriptorSetLayoutBinding {
        at: u32 = 0,
        what: u32 = 0,
        count: u32 = 1,
        stages: u32 = SHADERS,
        samplers: *const Sampler = null(),
    }

    struct DescriptorSetLayoutCreateInfo {
        kind: u32 = 32,
        next: *const c_void = null(),
        flags: u32 = 0,
        count: u32 = 0,
        bindings: *const DescriptorSetLayoutBinding = null(),
    }

    struct DescriptorSetLayoutBindingFlagsCreateInfo {
        kind: u32 = 1000161000,
        next: *const c_void = null(),
        count: u32 = 1,
        flags: *const u32 = null(),
    }

    struct DescriptorPoolCreateInfo {
        kind: u32 = 33,
        next: *const c_void = null(),
        /// Its sets can change after they're bound
        flags: u32 = 2,
        sets: u32 = 0,
        count: u32 = 0,
        sizes: *const DescriptorPoolSize = null(),
    }

    struct DescriptorSetAllocateInfo {
        kind: u32 = 34,
        next: *const c_void = null(),
        pool: DescriptorPool = DescriptorPool::NULL,
        count: u32 = 0,
        layouts: *const DescriptorSetLayout = null(),
    }

    struct WriteDescriptorSet {
        kind: u32 = 35,
        next: *const c_void = null(),
        set: DescriptorSet = DescriptorSet::NULL,
        binding: u32 = 0,
        first: u32 = 0,
        count: u32 = 1,
        what: u32 = 0,
        images: *const DescriptorImageInfo = null(),
        buffers: *const DescriptorBufferInfo = null(),
        texels: *const c_void = null(),
    }

    struct DescriptorImageInfo { sampler: Sampler = Sampler::NULL, view: ImageView = ImageView::NULL, layout: u32 = LAYOUT_READ }

    struct FramebufferCreateInfo {
        kind: u32 = 37,
        next: *const c_void = null(),
        flags: u32 = 0,
        pass: RenderPass = RenderPass::NULL,
        count: u32 = 1,
        views: *const ImageView = null(),
        w: u32 = 0,
        h: u32 = 0,
        layers: u32 = 1,
    }

    /// What was there stays
    struct AttachmentDescription {
        flags: u32 = 0,
        format: u32 = 0,
        samples: u32 = 1,
        load: u32 = 0,
        store: u32 = 0,
        stencil_load: u32 = 2,
        stencil_store: u32 = 1,
        before: u32 = LAYOUT_TARGET,
        after: u32 = LAYOUT_TARGET,
    }

    struct AttachmentReference { attachment: u32 = 0, layout: u32 = LAYOUT_TARGET }

    struct SubpassDescription {
        flags: u32 = 0,
        bind: u32 = 0,
        input_count: u32 = 0,
        inputs: *const AttachmentReference = null(),
        color_count: u32 = 1,
        colors: *const AttachmentReference = null(),
        resolves: *const AttachmentReference = null(),
        depth: *const AttachmentReference = null(),
        keep_count: u32 = 0,
        keeps: *const u32 = null(),
    }

    /// From what was painted before into the same texture to what's painted now
    struct SubpassDependency {
        from: u32 = 0xffffffff,
        to: u32 = 0,
        from_stage: u32 = STAGE_TARGET,
        to_stage: u32 = STAGE_TARGET,
        from_access: u32 = ACCESS_TARGET_WRITE,
        to_access: u32 = ACCESS_TARGET,
        flags: u32 = 0,
    }

    struct RenderPassCreateInfo {
        kind: u32 = 38,
        next: *const c_void = null(),
        flags: u32 = 0,
        attachment_count: u32 = 1,
        attachments: *const AttachmentDescription = null(),
        subpass_count: u32 = 1,
        subpasses: *const SubpassDescription = null(),
        dependency_count: u32 = 1,
        dependencies: *const SubpassDependency = null(),
    }

    struct CommandPoolCreateInfo { kind: u32 = 39, next: *const c_void = null(), flags: u32 = 0, family: u32 = 0 }

    struct CommandBufferAllocateInfo {
        kind: u32 = 40,
        next: *const c_void = null(),
        pool: CommandPool = CommandPool::NULL,
        level: u32 = 0,
        count: u32 = 1,
    }

    /// Recorded for one use
    struct CommandBufferBeginInfo {
        kind: u32 = 42,
        next: *const c_void = null(),
        flags: u32 = 1,
        inherit: *const c_void = null(),
    }

    struct RenderPassBeginInfo {
        kind: u32 = 43,
        next: *const c_void = null(),
        pass: RenderPass = RenderPass::NULL,
        framebuffer: Framebuffer = Framebuffer::NULL,
        area: Area = Area::DEFAULT,
        clear_count: u32 = 0,
        clears: *const [f32; 4] = null(),
    }

    struct ImageMemoryBarrier {
        kind: u32 = 45,
        next: *const c_void = null(),
        from_access: u32 = 0,
        to_access: u32 = 0,
        from: u32 = LAYOUT_UNDEFINED,
        to: u32 = LAYOUT_UNDEFINED,
        from_family: u32 = IGNORED,
        to_family: u32 = IGNORED,
        image: Image = Image::NULL,
        part: ImageSubresourceRange = ImageSubresourceRange::DEFAULT,
    }

    struct MemoryBarrier { kind: u32 = 46, next: *const c_void = null(), from_access: u32 = 0, to_access: u32 = 0 }

    struct BufferImageCopy {
        /// In the buffer
        at: u64 = 0,
        /// Texels of a row in the buffer, 0 when they are close together
        row: u32 = 0,
        rows: u32 = 0,
        aspect: u32 = 1,
        mip: u32 = 0,
        first_layer: u32 = 0,
        layers: u32 = 1,
        x: i32 = 0,
        y: i32 = 0,
        z: i32 = 0,
        w: u32 = 0,
        h: u32 = 0,
        depth: u32 = 1,
    }

    struct Viewport { x: f32 = 0.0, y: f32 = 0.0, w: f32 = 0.0, h: f32 = 0.0, near: f32 = 0.0, far: f32 = 1.0 }

    /// VkRect2D
    struct Area { x: i32 = 0, y: i32 = 0, w: u32 = 0, h: u32 = 0 }

    struct ClearAttachment { aspect: u32 = 1, target: u32 = 0, color: [f32; 4] = [0.0; 4] }

    struct ClearRect { area: Area = Area::DEFAULT, first_layer: u32 = 0, layers: u32 = 1 }

    struct WaylandSurfaceCreateInfo {
        kind: u32 = 1000006000,
        next: *const c_void = null(),
        flags: u32 = 0,
        display: *mut c_void = std::ptr::null_mut(),
        surface: *mut c_void = std::ptr::null_mut(),
    }

    struct SurfaceCapabilities {
        least_images: u32 = 0,
        /// 0 for no limit
        most_images: u32 = 0,
        /// 0xffffffff when it's as big as the swapchain
        w: u32 = 0,
        h: u32 = 0,
        least: [u32; 2] = [0; 2],
        most: [u32; 2] = [0; 2],
        layers: u32 = 0,
        transforms: u32 = 0,
        transform: u32 = 0,
        alphas: u32 = 0,
        usages: u32 = 0,
    }

    struct SwapchainCreateInfo {
        kind: u32 = 1000001000,
        next: *const c_void = null(),
        flags: u32 = 0,
        surface: Surface = Surface::NULL,
        images: u32 = 0,
        format: u32 = 0,
        /// The numbers are sRGB, whatever the format is called
        space: u32 = 0,
        w: u32 = 0,
        h: u32 = 0,
        layers: u32 = 1,
        usage: u32 = 0,
        sharing: u32 = 0,
        family_count: u32 = 0,
        families: *const u32 = null(),
        transform: u32 = 0,
        alpha: u32 = 0,
        mode: u32 = 0,
        clipped: u32 = 1,
        old: Swapchain = Swapchain::NULL,
    }

    struct PresentInfo {
        kind: u32 = 1000001001,
        next: *const c_void = null(),
        wait_count: u32 = 1,
        waits: *const Semaphore = null(),
        count: u32 = 1,
        swapchains: *const Swapchain = null(),
        images: *const u32 = null(),
        results: *mut i32 = std::ptr::null_mut(),
    }

    struct PhysicalDeviceProperties {
        api: u32 = 0,
        driver: u32 = 0,
        vendor: u32 = 0,
        device: u32 = 0,
        device_type: u32 = 0,
        name: [u8; 256] = [0; 256],
        cache_id: [u8; 16] = [0; 16],
        limits: PhysicalDeviceLimits = PhysicalDeviceLimits::DEFAULT,
        sparse: [u32; 5] = [0; 5],
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct DescriptorPoolSize {
    pub what: u32,
    pub count: u32,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct DescriptorBufferInfo {
    pub buffer: Buffer,
    pub at: u64,
    pub size: u64,
}

// Only Vulkan fills these

#[derive(Clone, Copy)]
#[repr(C)]
pub struct QueueFamilyProperties {
    /// 1 is VK_QUEUE_GRAPHICS_BIT
    pub flags: u32,
    count: u32,
    timestamp_bits: u32,
    granularity: [u32; 3],
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct SurfaceFormat {
    pub format: u32,
    pub space: u32,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct LayerProperties {
    pub name: [u8; 256],
    spec: u32,
    version: u32,
    description: [u8; 256],
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct ExtensionProperties {
    pub name: [u8; 256],
    version: u32,
}

/// The beginning of what a [`MessengerCallback`] gets.
#[repr(C)]
pub struct MessengerCallbackData {
    kind: u32,
    next: *const c_void,
    flags: u32,
    id_name: *const c_char,
    id: i32,
    pub message: *const c_char,
}

/// Only what's looked at has a name.
#[derive(Clone, Copy)]
#[repr(C, align(8))]
pub struct PhysicalDeviceLimits {
    pub image_1d: u32,
    /// The biggest side of a texture
    pub image_2d: u32,
    others: [u32; 104],
    pub ns_per_tick: f32,
    more: [u32; 19],
}

impl PhysicalDeviceLimits {
    pub const DEFAULT: Self = Self { image_1d: 0, image_2d: 0, others: [0; 104], ns_per_tick: 0.0, more: [0; 19] };
}

/// ONE and ONE_MINUS_SRC_ALPHA, for color and alpha
pub const OVER: PipelineColorBlendAttachmentState =
    PipelineColorBlendAttachmentState { on: 1, dest: 7, dest_a: 7, ..PipelineColorBlendAttachmentState::DEFAULT };
pub const REPLACE: PipelineColorBlendAttachmentState = PipelineColorBlendAttachmentState::DEFAULT;

/// shaderSampledImageArrayDynamicIndexing in [`PhysicalDeviceFeatures2`]
pub const SAMPLED_IMAGE_ARRAY_DYNAMIC_INDEXING: usize = 34;
/// In [`PhysicalDeviceVulkan12Features`]: shaderSampledImageArrayNonUniformIndexing,
/// descriptorBindingSampledImageUpdateAfterBind, descriptorBindingUpdateUnusedWhilePending,
/// descriptorBindingPartiallyBound, runtimeDescriptorArray, timelineSemaphore
pub const NEEDED_1_2: [usize; 6] = [14, 21, 26, 27, 29, 37];

pub type MessengerCallback = unsafe extern "C" fn(u32, u32, *const MessengerCallbackData, *mut c_void) -> u32;

/// A function of some type, before it's known which.
pub type Function = unsafe extern "C" fn();
pub type GetProcAddr<P> = unsafe extern "C" fn(P, *const c_char) -> Option<Function>;

type Allocator = *const c_void;
pub type Create<P, I, H> = unsafe extern "C" fn(P, *const I, Allocator, *mut H) -> i32;
pub type Destroy<P, H> = unsafe extern "C" fn(P, H, Allocator);

/// Makes a struct of functions that are looked up by their names.
macro_rules! functions {
    ($($(#[$m:meta])* struct $table:ident { $($f:ident: $t:ty = $name:literal,)* })*) => {
        $($(#[$m])*
        #[derive(Clone, Copy)]
        pub struct $table { $(pub $f: $t),* }

        impl $table {
            /// # Safety
            ///
            /// `get` has to be `vkGetInstanceProcAddr` or `vkGetDeviceProcAddr`, and `of` what it wants, still existing.
            pub unsafe fn load<P: Copy>(get: GetProcAddr<P>, of: P) -> Result<Self, Error> {
                // SAFETY: the types are those of vulkan_core.h for these names, and the caller promises the rest
                Ok(unsafe { Self { $($f: look_up::<P, $t>(get, of, $name)?),* } })
            }
        })*
    };
}

/// # Safety
///
/// The same as for `load`, and `F` has to be the type of the function with this name.
pub unsafe fn look_up<P, F: Copy>(get: GetProcAddr<P>, of: P, name: &CStr) -> Result<F, Error> {
    const { assert!(size_of::<F>() == size_of::<Function>()) }
    // SAFETY: the caller promises it
    match unsafe { get(of, name.as_ptr()) } {
        // SAFETY: both are pointers to functions, and the caller promises that it's this type
        Some(found) => Ok(unsafe { std::mem::transmute_copy(&found) }),
        None => Err(Error { code: 0, what: format!("finding {}", name.to_string_lossy()).into() }),
    }
}

functions! {
    struct LoaderFns {
        enumerate_instance_layer_properties:
            unsafe extern "C" fn(*mut u32, *mut LayerProperties) -> i32 = c"vkEnumerateInstanceLayerProperties",
        create_instance:
            unsafe extern "C" fn(*const InstanceCreateInfo, Allocator, *mut Instance) -> i32 = c"vkCreateInstance",
    }

    struct InstanceFns {
        get_device_proc_addr: GetProcAddr<Device> = c"vkGetDeviceProcAddr",
        destroy_instance: unsafe extern "C" fn(Instance, Allocator) = c"vkDestroyInstance",
        enumerate_physical_devices:
            unsafe extern "C" fn(Instance, *mut u32, *mut PhysicalDevice) -> i32 = c"vkEnumeratePhysicalDevices",
        get_physical_device_properties:
            unsafe extern "C" fn(PhysicalDevice, *mut PhysicalDeviceProperties) = c"vkGetPhysicalDeviceProperties",
        get_physical_device_features2:
            unsafe extern "C" fn(PhysicalDevice, *mut PhysicalDeviceFeatures2) = c"vkGetPhysicalDeviceFeatures2",
        get_physical_device_queue_family_properties:
            unsafe extern "C" fn(PhysicalDevice, *mut u32, *mut QueueFamilyProperties)
            = c"vkGetPhysicalDeviceQueueFamilyProperties",
        get_physical_device_memory_properties:
            unsafe extern "C" fn(PhysicalDevice, *mut PhysicalDeviceMemoryProperties)
            = c"vkGetPhysicalDeviceMemoryProperties",
        enumerate_device_extension_properties:
            unsafe extern "C" fn(PhysicalDevice, *const c_char, *mut u32, *mut ExtensionProperties) -> i32
            = c"vkEnumerateDeviceExtensionProperties",
        create_device: Create<PhysicalDevice, DeviceCreateInfo, Device> = c"vkCreateDevice",
    }

    /// Of the instance, only with a window
    struct SurfaceFns {
        create_wayland_surface: Create<Instance, WaylandSurfaceCreateInfo, Surface> = c"vkCreateWaylandSurfaceKHR",
        destroy_surface: Destroy<Instance, Surface> = c"vkDestroySurfaceKHR",
        get_support:
            unsafe extern "C" fn(PhysicalDevice, u32, Surface, *mut u32) -> i32 = c"vkGetPhysicalDeviceSurfaceSupportKHR",
        get_capabilities:
            unsafe extern "C" fn(PhysicalDevice, Surface, *mut SurfaceCapabilities) -> i32
            = c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR",
        get_formats:
            unsafe extern "C" fn(PhysicalDevice, Surface, *mut u32, *mut SurfaceFormat) -> i32
            = c"vkGetPhysicalDeviceSurfaceFormatsKHR",
        get_present_modes:
            unsafe extern "C" fn(PhysicalDevice, Surface, *mut u32, *mut u32) -> i32
            = c"vkGetPhysicalDeviceSurfacePresentModesKHR",
    }

    /// Only with a window
    struct SwapchainFns {
        create_swapchain: Create<Device, SwapchainCreateInfo, Swapchain> = c"vkCreateSwapchainKHR",
        destroy_swapchain: Destroy<Device, Swapchain> = c"vkDestroySwapchainKHR",
        get_images: unsafe extern "C" fn(Device, Swapchain, *mut u32, *mut Image) -> i32 = c"vkGetSwapchainImagesKHR",
        acquire_next_image:
            unsafe extern "C" fn(Device, Swapchain, u64, Semaphore, Fence, *mut u32) -> i32 = c"vkAcquireNextImageKHR",
        queue_present: unsafe extern "C" fn(Queue, *const PresentInfo) -> i32 = c"vkQueuePresentKHR",
    }

    struct DeviceFns {
        destroy_device: unsafe extern "C" fn(Device, Allocator) = c"vkDestroyDevice",
        get_queue: unsafe extern "C" fn(Device, u32, u32, *mut Queue) = c"vkGetDeviceQueue",
        wait_idle: unsafe extern "C" fn(Device) -> i32 = c"vkDeviceWaitIdle",
        queue_submit: unsafe extern "C" fn(Queue, u32, *const SubmitInfo, Fence) -> i32 = c"vkQueueSubmit",
        create_semaphore: Create<Device, SemaphoreCreateInfo, Semaphore> = c"vkCreateSemaphore",
        destroy_semaphore: Destroy<Device, Semaphore> = c"vkDestroySemaphore",
        wait_semaphores: unsafe extern "C" fn(Device, *const SemaphoreWaitInfo, u64) -> i32 = c"vkWaitSemaphores",
        get_semaphore_counter_value:
            unsafe extern "C" fn(Device, Semaphore, *mut u64) -> i32 = c"vkGetSemaphoreCounterValue",
        allocate_memory: Create<Device, MemoryAllocateInfo, DeviceMemory> = c"vkAllocateMemory",
        free_memory: Destroy<Device, DeviceMemory> = c"vkFreeMemory",
        map_memory:
            unsafe extern "C" fn(Device, DeviceMemory, u64, u64, u32, *mut *mut c_void) -> i32 = c"vkMapMemory",
        create_buffer: Create<Device, BufferCreateInfo, Buffer> = c"vkCreateBuffer",
        destroy_buffer: Destroy<Device, Buffer> = c"vkDestroyBuffer",
        get_buffer_memory_requirements:
            unsafe extern "C" fn(Device, Buffer, *mut MemoryRequirements) = c"vkGetBufferMemoryRequirements",
        bind_buffer_memory: unsafe extern "C" fn(Device, Buffer, DeviceMemory, u64) -> i32 = c"vkBindBufferMemory",
        create_image: Create<Device, ImageCreateInfo, Image> = c"vkCreateImage",
        destroy_image: Destroy<Device, Image> = c"vkDestroyImage",
        get_image_memory_requirements:
            unsafe extern "C" fn(Device, Image, *mut MemoryRequirements) = c"vkGetImageMemoryRequirements",
        bind_image_memory: unsafe extern "C" fn(Device, Image, DeviceMemory, u64) -> i32 = c"vkBindImageMemory",
        create_image_view: Create<Device, ImageViewCreateInfo, ImageView> = c"vkCreateImageView",
        destroy_image_view: Destroy<Device, ImageView> = c"vkDestroyImageView",
        create_framebuffer: Create<Device, FramebufferCreateInfo, Framebuffer> = c"vkCreateFramebuffer",
        destroy_framebuffer: Destroy<Device, Framebuffer> = c"vkDestroyFramebuffer",
        create_render_pass: Create<Device, RenderPassCreateInfo, RenderPass> = c"vkCreateRenderPass",
        destroy_render_pass: Destroy<Device, RenderPass> = c"vkDestroyRenderPass",
        create_shader_module: Create<Device, ShaderModuleCreateInfo, ShaderModule> = c"vkCreateShaderModule",
        destroy_shader_module: Destroy<Device, ShaderModule> = c"vkDestroyShaderModule",
        create_graphics_pipelines:
            unsafe extern "C" fn(
                Device, PipelineCache, u32, *const GraphicsPipelineCreateInfo, Allocator, *mut Pipeline,
            ) -> i32 = c"vkCreateGraphicsPipelines",
        destroy_pipeline: Destroy<Device, Pipeline> = c"vkDestroyPipeline",
        create_pipeline_layout: Create<Device, PipelineLayoutCreateInfo, PipelineLayout> = c"vkCreatePipelineLayout",
        destroy_pipeline_layout: Destroy<Device, PipelineLayout> = c"vkDestroyPipelineLayout",
        create_sampler: Create<Device, SamplerCreateInfo, Sampler> = c"vkCreateSampler",
        destroy_sampler: Destroy<Device, Sampler> = c"vkDestroySampler",
        create_descriptor_set_layout:
            Create<Device, DescriptorSetLayoutCreateInfo, DescriptorSetLayout> = c"vkCreateDescriptorSetLayout",
        destroy_descriptor_set_layout: Destroy<Device, DescriptorSetLayout> = c"vkDestroyDescriptorSetLayout",
        create_descriptor_pool: Create<Device, DescriptorPoolCreateInfo, DescriptorPool> = c"vkCreateDescriptorPool",
        destroy_descriptor_pool: Destroy<Device, DescriptorPool> = c"vkDestroyDescriptorPool",
        allocate_descriptor_sets:
            unsafe extern "C" fn(Device, *const DescriptorSetAllocateInfo, *mut DescriptorSet) -> i32
            = c"vkAllocateDescriptorSets",
        update_descriptor_sets:
            unsafe extern "C" fn(Device, u32, *const WriteDescriptorSet, u32, *const c_void) = c"vkUpdateDescriptorSets",
        create_query_pool: Create<Device, QueryPoolCreateInfo, QueryPool> = c"vkCreateQueryPool",
        destroy_query_pool: Destroy<Device, QueryPool> = c"vkDestroyQueryPool",
        get_query_pool_results:
            unsafe extern "C" fn(Device, QueryPool, u32, u32, usize, *mut c_void, u64, u32) -> i32
            = c"vkGetQueryPoolResults",
        create_command_pool: Create<Device, CommandPoolCreateInfo, CommandPool> = c"vkCreateCommandPool",
        destroy_command_pool: Destroy<Device, CommandPool> = c"vkDestroyCommandPool",
        reset_command_pool: unsafe extern "C" fn(Device, CommandPool, u32) -> i32 = c"vkResetCommandPool",
        allocate_command_buffers:
            unsafe extern "C" fn(Device, *const CommandBufferAllocateInfo, *mut CommandBuffer) -> i32
            = c"vkAllocateCommandBuffers",

        begin_command_buffer:
            unsafe extern "C" fn(CommandBuffer, *const CommandBufferBeginInfo) -> i32 = c"vkBeginCommandBuffer",
        end_command_buffer: unsafe extern "C" fn(CommandBuffer) -> i32 = c"vkEndCommandBuffer",
        cmd_begin_render_pass:
            unsafe extern "C" fn(CommandBuffer, *const RenderPassBeginInfo, u32) = c"vkCmdBeginRenderPass",
        cmd_end_render_pass: unsafe extern "C" fn(CommandBuffer) = c"vkCmdEndRenderPass",
        cmd_draw: unsafe extern "C" fn(CommandBuffer, u32, u32, u32, u32) = c"vkCmdDraw",
        cmd_bind_pipeline: unsafe extern "C" fn(CommandBuffer, u32, Pipeline) = c"vkCmdBindPipeline",
        cmd_bind_descriptor_sets:
            unsafe extern "C" fn(CommandBuffer, u32, PipelineLayout, u32, u32, *const DescriptorSet, u32, *const u32)
            = c"vkCmdBindDescriptorSets",
        cmd_push_constants:
            unsafe extern "C" fn(CommandBuffer, PipelineLayout, u32, u32, u32, *const c_void) = c"vkCmdPushConstants",
        cmd_set_viewport: unsafe extern "C" fn(CommandBuffer, u32, u32, *const Viewport) = c"vkCmdSetViewport",
        cmd_set_scissor: unsafe extern "C" fn(CommandBuffer, u32, u32, *const Area) = c"vkCmdSetScissor",
        cmd_clear_attachments:
            unsafe extern "C" fn(CommandBuffer, u32, *const ClearAttachment, u32, *const ClearRect)
            = c"vkCmdClearAttachments",
        cmd_clear_color_image:
            unsafe extern "C" fn(CommandBuffer, Image, u32, *const [f32; 4], u32, *const ImageSubresourceRange)
            = c"vkCmdClearColorImage",
        cmd_pipeline_barrier:
            unsafe extern "C" fn(
                CommandBuffer, u32, u32, u32, u32, *const MemoryBarrier, u32, *const c_void, u32, *const ImageMemoryBarrier,
            ) = c"vkCmdPipelineBarrier",
        cmd_copy_buffer_to_image:
            unsafe extern "C" fn(CommandBuffer, Buffer, Image, u32, u32, *const BufferImageCopy)
            = c"vkCmdCopyBufferToImage",
        cmd_copy_image_to_buffer:
            unsafe extern "C" fn(CommandBuffer, Image, u32, Buffer, u32, *const BufferImageCopy)
            = c"vkCmdCopyImageToBuffer",
        cmd_reset_query_pool: unsafe extern "C" fn(CommandBuffer, QueryPool, u32, u32) = c"vkCmdResetQueryPool",
        cmd_write_timestamp: unsafe extern "C" fn(CommandBuffer, u32, QueryPool, u32) = c"vkCmdWriteTimestamp",
    }
}
