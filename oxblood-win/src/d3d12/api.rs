//! Direct3D 12 and DXGI as they are called here, named as in d3d12.h and dxgi1_6.h without the prefixes.

use std::ffi::c_void;
use std::ptr::null;

use oxblood_core::Color;

use crate::com::{Com, Guid, interface};
use crate::win32::{Box32, Hwnd};

pub const FORMAT_NONE: u32 = 0;
pub const RGBA16F: u32 = 10;
pub const RGBA8: u32 = 28;
pub const R32F: u32 = 41;
pub const R8: u32 = 61;
pub const BGRA8: u32 = 87;

pub const HEAP_DEFAULT: u32 = 1;
pub const HEAP_UPLOAD: u32 = 2;
pub const HEAP_READBACK: u32 = 3;

/// `D3D12_DESCRIPTOR_HEAP_TYPE`
pub const TEXTURE_VIEWS: u32 = 0;
pub const TARGET_VIEWS: u32 = 2;

pub const LIST_DIRECT: u32 = 0;
pub const QUERY_TIMESTAMP: u32 = 2;

/// `D3D_PRIMITIVE_TOPOLOGY`
pub const TRIANGLES: u32 = 4;
pub const TRIANGLE_STRIP: u32 = 5;

pub const FEATURE_LEVEL_11_0: u32 = 0xb000;

pub const REMOVED: u32 = 0x887a0005;
pub const HUNG: u32 = 0x887a0006;
pub const RESET: u32 = 0x887a0007;
/// `E_INVALIDARG`
pub const INVALID: u32 = 0x80070057;
pub const OUT_OF_MEMORY: u32 = 0x8007000e;
/// Nobody sees the window, which isn't a failure
pub const OCCLUDED: i32 = 0x087a0001;

/// `DXGI_PRESENT_TEST`
pub const PRESENT_TEST: u32 = 1;
/// `DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT`
pub const WAITABLE: u32 = 0x40;
/// `DXGI_MWA_NO_ALT_ENTER`
pub const NO_ALT_ENTER: u32 = 2;

/// What a resource is ready for, `D3D12_RESOURCE_STATES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct State(u32);

impl State {
    pub const PRESENT: Self = Self(0);
    pub const TARGET: Self = Self(4);
    /// Read by the pixel shader
    pub const READ: Self = Self(0x80);
    pub const COPY_DEST: Self = Self(0x400);
    pub const COPY_SOURCE: Self = Self(0x800);
    /// What memory the CPU writes is always in
    pub const GENERIC_READ: Self = Self(0xac3);
}

/// A struct with `DEFAULT` from the values written next to its fields, as big as in the headers.
macro_rules! structs {
    ($($(#[$m:meta])* struct $name:ident [$size:literal] { $($(#[$fm:meta])* $f:ident: $t:ty = $d:expr),* $(,)? })*) => {
        $($(#[$m])*
        #[derive(Clone, Copy)]
        #[repr(C)]
        pub struct $name { $($(#[$fm])* pub $f: $t),* }

        impl $name {
            pub const DEFAULT: Self = Self { $($f: $d),* };
        }

        const _: () = assert!(size_of::<$name>() == $size);)*
    };
}
pub(super) use structs;

structs! {
    struct CommandQueueDesc [16] {
        kind: u32 = LIST_DIRECT,
        priority: i32 = 0,
        flags: u32 = 0,
        node: u32 = 0,
    }

    struct DescriptorHeapDesc [16] {
        kind: u32 = TEXTURE_VIEWS,
        count: u32 = 0,
        /// 1 when shaders read it
        flags: u32 = 0,
        node: u32 = 0,
    }

    struct HeapProperties [20] {
        kind: u32 = HEAP_DEFAULT,
        page: u32 = 0,
        pool: u32 = 0,
        create: u32 = 1,
        visible: u32 = 1,
    }

    /// `DEFAULT` is a buffer.
    struct ResourceDesc [56] {
        /// 1 for a buffer, 3 for a texture
        dimension: u32 = 1,
        align: u64 = 0,
        width: u64 = 0,
        height: u32 = 1,
        depth: u16 = 1,
        mips: u16 = 1,
        format: u32 = FORMAT_NONE,
        samples: u32 = 1,
        quality: u32 = 0,
        /// 1 is by rows, which buffers are
        layout: u32 = 1,
        /// 1 when it's painted into
        flags: u32 = 0,
    }

    /// For textures that are cleared to nothing.
    struct ClearValue [20] {
        format: u32 = FORMAT_NONE,
        color: [f32; 4] = [0.0; 4],
    }

    /// `D3D12_RESOURCE_BARRIER` of the kind that changes the state.
    struct ResourceBarrier [32] {
        kind: u32 = 0,
        flags: u32 = 0,
        resource: *const Resource = null(),
        /// A level, or all
        part: u32 = 0xffffffff,
        before: State = State::PRESENT,
        after: State = State::PRESENT,
    }

    /// `D3D12_TEXTURE_COPY_LOCATION`
    struct TextureCopyLocation [48] {
        resource: *const Resource = null(),
        /// 0 is a texture, for which `offset` is the level, and 1 a buffer with rows of pixels
        kind: u32 = 0,
        offset: u64 = 0,
        format: u32 = FORMAT_NONE,
        w: u32 = 0,
        h: u32 = 0,
        depth: u32 = 0,
        pitch: u32 = 0,
    }

    struct Box3 [24] {
        l: u32 = 0,
        t: u32 = 0,
        front: u32 = 0,
        r: u32 = 0,
        b: u32 = 0,
        back: u32 = 1,
    }

    /// `D3D12_SHADER_RESOURCE_VIEW_DESC` of a texture
    struct ShaderResourceViewDesc [40] {
        format: u32 = RGBA8,
        dimension: u32 = 4,
        /// `D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING`
        mapping: u32 = 5768,
        pad: u32 = 0,
        first_mip: u32 = 0,
        mips: u32 = 1,
        plane: u32 = 0,
        min_lod: f32 = 0.0,
        /// The union this is in has bigger parts
        rest: u64 = 0,
    }

    /// `D3D12_RENDER_TARGET_VIEW_DESC` of a texture
    struct RenderTargetViewDesc [24] {
        format: u32 = RGBA8,
        dimension: u32 = 4,
        mip: u32 = 0,
        plane: u32 = 0,
        rest: u64 = 0,
    }

    struct ShaderBytecode [16] {
        code: *const u8 = null(),
        len: usize = 0,
    }

    /// `DEFAULT` replaces what's there.
    struct BlendDesc [40] {
        on: u32 = 0,
        logic: u32 = 0,
        src: u32 = 2,
        dest: u32 = 1,
        op: u32 = 1,
        src_alpha: u32 = 2,
        dest_alpha: u32 = 1,
        op_alpha: u32 = 1,
        logic_op: u32 = 4,
        mask: u32 = 15,
    }

    struct StreamOutputDesc [32] {
        entries: *const c_void = null(),
        entry_count: u32 = 0,
        strides: *const u32 = null(),
        stride_count: u32 = 0,
        raster: u32 = 0,
    }

    /// Solid, no culling
    struct RasterizerDesc [44] {
        fill: u32 = 3,
        cull: u32 = 1,
        counter_clockwise: u32 = 0,
        bias: i32 = 0,
        bias_clamp: f32 = 0.0,
        bias_slope: f32 = 0.0,
        depth_clip: u32 = 1,
        multisample: u32 = 0,
        smooth_lines: u32 = 0,
        forced_samples: u32 = 0,
        conservative: u32 = 0,
    }

    struct GraphicsPipelineStateDesc [656] {
        root: *const RootSignature = null(),
        vs: ShaderBytecode = ShaderBytecode::DEFAULT,
        ps: ShaderBytecode = ShaderBytecode::DEFAULT,
        ds: ShaderBytecode = ShaderBytecode::DEFAULT,
        hs: ShaderBytecode = ShaderBytecode::DEFAULT,
        gs: ShaderBytecode = ShaderBytecode::DEFAULT,
        stream: StreamOutputDesc = StreamOutputDesc::DEFAULT,
        alpha_to_coverage: u32 = 0,
        independent: u32 = 0,
        blend: [BlendDesc; 8] = [BlendDesc::DEFAULT; 8],
        sample_mask: u32 = 0xffffffff,
        raster: RasterizerDesc = RasterizerDesc::DEFAULT,
        /// Depth and stencil, all off
        depth: [u32; 13] = [0; 13],
        input: [*const c_void; 2] = [null(); 2],
        strip_cut: u32 = 0,
        /// Triangles
        topology: u32 = 3,
        target_count: u32 = 1,
        formats: [u32; 8] = [FORMAT_NONE; 8],
        depth_format: u32 = FORMAT_NONE,
        samples: u32 = 1,
        quality: u32 = 0,
        node: u32 = 0,
        cached: *const c_void = null(),
        cached_len: usize = 0,
        flags: u32 = 0,
    }

    struct QueryHeapDesc [12] {
        /// Time stamps
        kind: u32 = 1,
        count: u32 = 0,
        node: u32 = 0,
    }

    struct Viewport [24] {
        x: f32 = 0.0,
        y: f32 = 0.0,
        w: f32 = 0.0,
        h: f32 = 0.0,
        near: f32 = 0.0,
        far: f32 = 1.0,
    }

    /// `DXGI_SWAP_CHAIN_DESC1`
    struct SwapChainDesc [48] {
        w: u32 = 0,
        h: u32 = 0,
        format: u32 = BGRA8,
        stereo: u32 = 0,
        samples: u32 = 1,
        quality: u32 = 0,
        usage: u32 = 0,
        buffers: u32 = 0,
        scaling: u32 = 0,
        /// `DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL`
        effect: u32 = 3,
        alpha: u32 = 0,
        flags: u32 = WAITABLE,
    }

    struct PresentParameters [32] {
        dirty_count: u32 = 0,
        dirty: *const Box32 = null(),
        scroll_rect: *const Box32 = null(),
        scroll_offset: *const c_void = null(),
    }
}

/// ONE and INV_SRC_ALPHA, for color and alpha
pub const OVER: BlendDesc = BlendDesc { on: 1, dest: 6, dest_alpha: 6, ..BlendDesc::DEFAULT };
pub const REPLACE: BlendDesc = BlendDesc::DEFAULT;

type Out = *mut *mut c_void;

#[link(name = "d3d12", kind = "raw-dylib")]
unsafe extern "system" {
    #[link_name = "D3D12CreateDevice"]
    pub fn create_device(adapter: Option<&Adapter>, level: u32, iid: &Guid, out: Out) -> i32;
    #[link_name = "D3D12GetDebugInterface"]
    pub fn get_debug_interface(iid: &Guid, out: Out) -> i32;
}

#[link(name = "dxgi", kind = "raw-dylib")]
unsafe extern "system" {
    #[link_name = "CreateDXGIFactory2"]
    pub fn create_factory(flags: u32, iid: &Guid, out: Out) -> i32;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    #[link_name = "CreateEventW"]
    pub fn create_event(security: *const c_void, manual: i32, set: i32, name: *const u16) -> *mut c_void;
    #[link_name = "WaitForSingleObject"]
    pub fn wait_for_single_object(handle: *mut c_void, ms: u32) -> u32;
}

interface! {
    /// `IDXGIFactory4`
    pub Factory(0x1bc6ea02_ef36_464f_bf0c_21ca39e5168a) {
        8 safe fn make_window_association(window: Hwnd, flags: u32) -> i32;
        15 unsafe fn create_swap_chain_for_hwnd(
            queue: &CommandQueue, window: Hwnd, desc: &SwapChainDesc, full: *const c_void, output: *const c_void,
            out: &mut Option<Com<SwapChain1>>,
        ) -> i32;
        24 unsafe fn create_swap_chain_for_composition(
            queue: &CommandQueue, desc: &SwapChainDesc, output: *const c_void, out: &mut Option<Com<SwapChain1>>,
        ) -> i32;
        27 unsafe fn enum_warp_adapter(iid: &Guid, out: Out) -> i32;
    }

    /// `IDXGIFactory6`
    pub Factory6(0xc1b6694f_ff09_44a9_b03c_77900a0a1d17) {
        29 unsafe fn enum_adapter_by_gpu_preference(i: u32, preference: u32, iid: &Guid, out: Out) -> i32;
    }

    /// `IDXGIAdapter1`
    pub Adapter(0x29038f61_3839_4626_91fd_086879011a05) {}

    /// `IDXGISwapChain1`
    pub SwapChain1(0x790a45f7_0d42_4876_983a_0a55cfe6f4aa) {}

    /// `IDXGISwapChain3`
    pub SwapChain(0x94d99bdb_f1f8_4ab0_b236_7da0170edab1) {
        8 safe fn present(interval: u32, flags: u32) -> i32;
        9 unsafe fn get_buffer(i: u32, iid: &Guid, out: Out) -> i32;
        13 safe fn resize_buffers(count: u32, w: u32, h: u32, format: u32, flags: u32) -> i32;
        22 unsafe fn present1(interval: u32, flags: u32, what: &PresentParameters) -> i32;
        25 safe fn set_background_color(color: &Color) -> i32;
        31 safe fn set_maximum_frame_latency(frames: u32) -> i32;
        /// A new handle for each call.
        33 safe fn get_frame_latency_waitable_object() -> *mut c_void;
        36 safe fn get_current_back_buffer_index() -> u32;
    }

    /// `ID3D12Device`
    pub Device(0x189819f1_1db6_4b57_be54_1821339b85f7) {
        8 unsafe fn create_command_queue(desc: &CommandQueueDesc, iid: &Guid, out: Out) -> i32;
        9 unsafe fn create_command_allocator(kind: u32, iid: &Guid, out: Out) -> i32;
        10 unsafe fn create_graphics_pipeline_state(desc: &GraphicsPipelineStateDesc, iid: &Guid, out: Out) -> i32;
        12 unsafe fn create_command_list(
            node: u32, kind: u32, allocator: &CommandAllocator, pipeline: Option<&PipelineState>, iid: &Guid, out: Out,
        ) -> i32;
        14 unsafe fn create_descriptor_heap(desc: &DescriptorHeapDesc, iid: &Guid, out: Out) -> i32;
        15 safe fn get_descriptor_handle_increment_size(kind: u32) -> u32;
        16 unsafe fn create_root_signature(node: u32, code: *const u8, len: usize, iid: &Guid, out: Out) -> i32;
        18 unsafe fn create_shader_resource_view(resource: Option<&Resource>, desc: &ShaderResourceViewDesc, at: usize);
        20 unsafe fn create_render_target_view(resource: &Resource, desc: &RenderTargetViewDesc, at: usize);
        27 unsafe fn create_committed_resource(
            heap: &HeapProperties, flags: u32, desc: &ResourceDesc, state: State, clear: Option<&ClearValue>, iid: &Guid,
            out: Out,
        ) -> i32;
        36 unsafe fn create_fence(value: u64, flags: u32, iid: &Guid, out: Out) -> i32;
        37 safe fn get_device_removed_reason() -> i32;
        39 unsafe fn create_query_heap(desc: &QueryHeapDesc, iid: &Guid, out: Out) -> i32;
    }

    /// `ID3D12CommandQueue`
    pub CommandQueue(0x0ec870a6_5d7e_4c22_8cfc_5baae07616ed) {
        10 unsafe fn execute_command_lists(count: u32, lists: *const Com<CommandList>);
        14 safe fn signal(fence: &Fence, value: u64) -> i32;
        16 safe fn get_timestamp_frequency(out: &mut u64) -> i32;
    }

    /// `ID3D12CommandAllocator`
    pub CommandAllocator(0x6102dee4_af59_4b09_b999_b44d73f09b24) {
        8 unsafe fn reset() -> i32;
    }

    /// `ID3D12Fence`
    pub Fence(0x0a753dcf_c4d8_4b91_adf6_be5a60d95a76) {
        8 safe fn get_completed_value() -> u64;
        9 unsafe fn set_event_on_completion(value: u64, event: *mut c_void) -> i32;
    }

    /// `ID3D12Resource`
    pub Resource(0x696442be_a72e_4059_bc79_5b5c98040fad) {
        8 unsafe fn map(part: u32, read: *const c_void, out: &mut *mut u8) -> i32;
        9 unsafe fn unmap(part: u32, written: *const c_void);
        11 safe fn get_gpu_virtual_address() -> u64;
    }

    /// `ID3D12DescriptorHeap`. Methods that return a struct get the room for it, even for 8 bytes.
    pub DescriptorHeap(0x8efb471d_616c_4f49_90f7_127bb763fa51) {
        9 safe fn get_cpu_descriptor_handle_for_heap_start(out: &mut usize) -> *mut usize;
        10 safe fn get_gpu_descriptor_handle_for_heap_start(out: &mut u64) -> *mut u64;
    }

    /// `ID3D12RootSignature`
    pub RootSignature(0xc54a6b66_72df_4ee8_8be5_a946a1429214) {}

    /// `ID3D12PipelineState`
    pub PipelineState(0x765a30f3_f624_4c6f_a828_ace948622445) {}

    /// `ID3D12QueryHeap`
    pub QueryHeap(0x0d9658ae_ed45_469e_a61d_970ec583cab4) {}

    /// `ID3D12GraphicsCommandList`
    pub CommandList(0x5b160d0f_ac1b_4185_8ba8_b3ae42a5a455) {
        9 safe fn close() -> i32;
        10 unsafe fn reset(allocator: &CommandAllocator, pipeline: Option<&PipelineState>) -> i32;
        12 unsafe fn draw_instanced(vertices: u32, instances: u32, first_vertex: u32, first_instance: u32);
        16 unsafe fn copy_texture_region(
            to: &TextureCopyLocation, x: u32, y: u32, z: u32, from: &TextureCopyLocation, part: &Box3,
        );
        20 safe fn ia_set_primitive_topology(topology: u32);
        21 unsafe fn rs_set_viewports(count: u32, views: *const Viewport);
        22 unsafe fn rs_set_scissor_rects(count: u32, rects: *const Box32);
        25 unsafe fn set_pipeline_state(pipeline: &PipelineState);
        26 unsafe fn resource_barrier(count: u32, barriers: *const ResourceBarrier);
        28 unsafe fn set_descriptor_heaps(count: u32, heaps: *const Com<DescriptorHeap>);
        30 unsafe fn set_graphics_root_signature(root: &RootSignature);
        32 unsafe fn set_graphics_root_descriptor_table(i: u32, table: u64);
        34 unsafe fn set_graphics_root_32bit_constant(i: u32, value: u32, at: u32);
        36 unsafe fn set_graphics_root_32bit_constants(i: u32, count: u32, values: *const c_void, at: u32);
        40 unsafe fn set_graphics_root_shader_resource_view(i: u32, address: u64);
        46 unsafe fn om_set_render_targets(count: u32, views: *const usize, single: i32, depth: *const usize);
        48 unsafe fn clear_render_target_view(view: usize, color: &Color, count: u32, rects: *const Box32);
        53 unsafe fn end_query(heap: &QueryHeap, kind: u32, i: u32);
        54 unsafe fn resolve_query_data(heap: &QueryHeap, kind: u32, first: u32, count: u32, to: &Resource, at: u64);
    }

    /// `ID3D12Debug`
    pub Debug(0x344488b7_6846_474b_b989_f027448245e0) {
        3 safe fn enable_debug_layer();
    }

    /// `ID3D12InfoQueue`
    pub InfoQueue(0x0742a90b_c387_483f_b946_30a7e4e61458) {
        4 safe fn clear_stored_messages();
        /// `out` can be null to ask for the length.
        5 unsafe fn get_message(i: u64, out: *mut c_void, len: &mut usize) -> i32;
        8 safe fn get_num_stored_messages() -> u64;
    }
}
