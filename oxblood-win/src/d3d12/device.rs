//! The device, what's made once with it, and the commands of its list.

use std::ffi::c_void;
use std::mem::offset_of;
use std::ptr::{from_ref, null};

use oxblood_core::Color;

use super::api as dx;
use super::gpu::{Card, IN_FLIGHT, Options, TABLE_SIZE, VIEWS};
use super::render::Constants;
use super::shaders::MAIN_VS;
use crate::com::{Com, Failed, check};
use crate::win32::Box32;

/// Places for textures that shaders read or that are painted into.
struct Table {
    heap: Com<dx::DescriptorHeap>,
    first: usize,
    step: usize,
}

impl Table {
    fn new(device: &dx::Device, kind: u32, count: u32, flags: u32) -> Result<Self, Failed> {
        let desc = dx::DescriptorHeapDesc { kind, count, flags, ..dx::DescriptorHeapDesc::DEFAULT };
        // SAFETY: it writes a heap of the interface it's asked for
        let heap: Com<dx::DescriptorHeap> =
            unsafe { Com::make("CreateDescriptorHeap", |iid, out| device.create_descriptor_heap(&desc, iid, out)) }?;
        let mut first = 0;
        heap.get_cpu_descriptor_handle_for_heap_start(&mut first);
        Ok(Self { heap, first, step: device.get_descriptor_handle_increment_size(kind) as usize })
    }

    fn at(&self, i: u32) -> usize {
        self.first + i as usize * self.step
    }
}

/// For [`Options::timing`]: two time stamps for each frame in flight.
struct Times {
    heap: Com<dx::QueryHeap>,
    ticks_per_ms: f64,
}

/// Objects are released from the top.
pub(super) struct Device {
    /// The commands of a frame. All of them go through the functions here.
    pub(super) list: Com<dx::CommandList>,
    /// The memory of the list, one for each frame in flight
    allocators: [Com<dx::CommandAllocator>; IN_FLIGHT],
    times: Option<Times>,
    root: Com<dx::RootSignature>,
    /// The table of textures, see shaders/common.hlsl
    table: Table,
    /// Where the table is for shaders
    table_address: u64,
    /// Render targets
    views: Table,
    /// Counts frames
    pub(super) fence: Com<dx::Fence>,
    pub(super) queue: Com<dx::CommandQueue>,
    pub(super) handle: Com<dx::Device>,
    pub(super) factory: Com<dx::Factory>,
}

/// The device for `card`, or WARP, which it says in `card` then.
fn choose_device(factory: &Com<dx::Factory>, card: &mut Card) -> Result<Com<dx::Device>, Failed> {
    let device = |adapter: Option<&dx::Adapter>| {
        let level = dx::FEATURE_LEVEL_11_0;
        // SAFETY: it writes a device of the interface it's asked for
        unsafe { Com::make("D3D12CreateDevice", |iid, out| dx::create_device(adapter, level, iid, out)) }
    };
    let preference = match card {
        Card::Saving => 1,
        Card::Fast => 2,
        Card::Display | Card::Warp => 0,
    };
    let mut adapter: Option<Com<dx::Adapter>> = None;
    if preference != 0
        && let Ok(factory) = factory.query::<dx::Factory6>("IDXGIFactory6")
    {
        // SAFETY: it writes an adapter of the interface it's asked for
        let first = unsafe {
            Com::make("EnumAdapterByGpuPreference", |iid, out| {
                factory.enum_adapter_by_gpu_preference(0, preference, iid, out)
            })
        };
        adapter = first.ok();
    }
    if *card != Card::Warp
        && let Ok(device) = device(adapter.as_deref())
    {
        return Ok(device);
    }
    *card = Card::Warp;
    // SAFETY: it writes an adapter of the interface it's asked for
    let warp: Com<dx::Adapter> =
        unsafe { Com::make("EnumWarpAdapter", |iid, out| factory.enum_warp_adapter(iid, out)) }?;
    device(Some(&warp))
}

fn turn_on_checks() {
    // SAFETY: it writes an object of the interface it's asked for
    let debug =
        unsafe { Com::<dx::Debug>::make("D3D12GetDebugInterface", |iid, out| dx::get_debug_interface(iid, out)) };
    if let Ok(debug) = debug {
        debug.enable_debug_layer();
    }
}

impl Device {
    pub(super) fn open(options: &mut Options) -> Result<Self, Failed> {
        if options.debug {
            turn_on_checks();
        }
        // SAFETY: it writes a factory of the interface it's asked for
        let factory: Com<dx::Factory> =
            unsafe { Com::make("CreateDXGIFactory2", |iid, out| dx::create_factory(options.debug.into(), iid, out)) }?;
        let handle = choose_device(&factory, &mut options.card)?;
        let desc = dx::CommandQueueDesc::DEFAULT;
        // SAFETY: each writes an object of the interface it's asked for. The code is the size it says.
        let (queue, fence, root) = unsafe {
            let queue: Com<dx::CommandQueue> =
                Com::make("CreateCommandQueue", |iid, out| handle.create_command_queue(&desc, iid, out))?;
            let fence = Com::make("CreateFence", |iid, out| handle.create_fence(0, 0, iid, out))?;
            // The root signature is part of the main vertex shader
            let root = Com::make("CreateRootSignature", |iid, out| {
                handle.create_root_signature(0, MAIN_VS.as_ptr(), MAIN_VS.len(), iid, out)
            })?;
            (queue, fence, root)
        };
        let table = Table::new(&handle, dx::TEXTURE_VIEWS, TABLE_SIZE, 1)?;
        let mut table_address = 0;
        table.heap.get_gpu_descriptor_handle_for_heap_start(&mut table_address);
        let views = Table::new(&handle, dx::TARGET_VIEWS, VIEWS, 0)?;

        let allocator = || {
            // SAFETY: it writes an allocator of the interface it's asked for
            unsafe {
                Com::make("CreateCommandAllocator", |iid, out| {
                    handle.create_command_allocator(dx::LIST_DIRECT, iid, out)
                })
            }
        };
        let allocators: [Com<dx::CommandAllocator>; IN_FLIGHT] = [allocator()?, allocator()?];
        // SAFETY: it writes a list of the interface it's asked for, and nothing else uses the allocator
        let list: Com<dx::CommandList> = unsafe {
            Com::make("CreateCommandList", |iid, out| {
                handle.create_command_list(0, dx::LIST_DIRECT, &allocators[0], None, iid, out)
            })
        }?;
        // It's open when it's new
        list.close();

        let times = if options.timing {
            let desc = dx::QueryHeapDesc { count: 2 * IN_FLIGHT as u32, ..dx::QueryHeapDesc::DEFAULT };
            // SAFETY: it writes a heap of the interface it's asked for
            let heap = unsafe { Com::make("CreateQueryHeap", |iid, out| handle.create_query_heap(&desc, iid, out)) }?;
            let mut ticks = 1;
            queue.get_timestamp_frequency(&mut ticks);
            Some(Times { heap, ticks_per_ms: ticks as f64 / 1000.0 })
        } else {
            None
        };

        let device = Self { list, allocators, times, root, table, table_address, views, fence, queue, handle, factory };
        // Reading a slot without a texture gives transparent black
        for slot in 0..TABLE_SIZE {
            device.describe_nothing(slot);
        }
        Ok(device)
    }

    /// The device says that it doesn't work anymore.
    pub(super) fn is_gone(&self) -> bool {
        self.handle.get_device_removed_reason() != 0
    }

    pub(super) fn make_buffer(&self, size: usize, heap: u32, state: dx::State) -> Result<Com<dx::Resource>, Failed> {
        let desc = dx::ResourceDesc { width: size as u64, ..dx::ResourceDesc::DEFAULT };
        self.make_resource(heap, &desc, state, None)
    }

    pub(super) fn make_resource(
        &self,
        kind: u32,
        desc: &dx::ResourceDesc,
        state: dx::State,
        clear: Option<&dx::ClearValue>,
    ) -> Result<Com<dx::Resource>, Failed> {
        let heap = dx::HeapProperties { kind, ..dx::HeapProperties::DEFAULT };
        // SAFETY: it writes a resource of the interface it's asked for
        unsafe {
            Com::make("CreateCommittedResource", |iid, out| {
                self.handle.create_committed_resource(&heap, 0, desc, state, clear, iid, out)
            })
        }
    }

    pub(super) fn make_pipeline(
        &self,
        vs: &[u8],
        ps: &[u8],
        format: u32,
        blend: dx::BlendDesc,
    ) -> Result<Com<dx::PipelineState>, Failed> {
        let code = |of: &[u8]| dx::ShaderBytecode { code: of.as_ptr(), len: of.len() };
        let mut desc = dx::GraphicsPipelineStateDesc {
            root: &*self.root,
            vs: code(vs),
            ps: code(ps),
            ..dx::GraphicsPipelineStateDesc::DEFAULT
        };
        desc.blend[0] = blend;
        desc.formats[0] = format;
        // SAFETY: all that `desc` points at lives until the call returns, which writes a pipeline of the interface it's
        // asked for. The runtime checks the shaders.
        unsafe {
            Com::make("CreateGraphicsPipelineState", |iid, out| {
                self.handle.create_graphics_pipeline_state(&desc, iid, out)
            })
        }
    }

    // ---- Places in the tables ----

    pub(super) fn describe(&self, object: &dx::Resource, slot: u32, desc: &dx::ShaderResourceViewDesc) {
        // SAFETY: callers only pass slots of the table that no frame on its way looks at
        unsafe { self.handle.create_shader_resource_view(Some(object), desc, self.table.at(slot)) };
    }

    pub(super) fn describe_nothing(&self, slot: u32) {
        let desc = dx::ShaderResourceViewDesc::DEFAULT;
        // SAFETY: as in `describe`
        unsafe { self.handle.create_shader_resource_view(None, &desc, self.table.at(slot)) };
    }

    pub(super) fn describe_target(&self, object: &dx::Resource, view: u32, desc: &dx::RenderTargetViewDesc) {
        // SAFETY: callers only pass views of the table. Lists have a copy of them.
        unsafe { self.handle.create_render_target_view(object, desc, self.views.at(view)) };
    }

    // ---- Commands ----

    /// Empties the list of frame `flight`, which the card has to be done with.
    pub(super) fn start_list(&self, flight: usize) -> Result<(), Failed> {
        let allocator = &self.allocators[flight];
        // SAFETY: callers waited for the card, and the heap and the root signature live as long as the list
        unsafe {
            check(allocator.reset(), "Reset")?;
            check(self.list.reset(allocator, None), "Reset")?;
            self.list.set_descriptor_heaps(1, &self.table.heap);
            self.list.set_graphics_root_signature(&self.root);
            self.list.set_graphics_root_descriptor_table(5, self.table_address);
        }
        Ok(())
    }

    /// Gives the list to the card.
    pub(super) fn send_list(&self) -> Result<(), Failed> {
        check(self.list.close(), "Close")?;
        // SAFETY: it's one list and it's closed. What it uses is retired, not released, until the card is done.
        unsafe { self.queue.execute_command_lists(1, &self.list) };
        Ok(())
    }

    /// Notes when the card begins with a frame.
    pub(super) fn begin_time(&self, flight: usize) {
        if let Some(t) = &self.times {
            // SAFETY: there are two stamps for each frame
            unsafe { self.list.end_query(&t.heap, dx::QUERY_TIMESTAMP, flight as u32 * 2) };
        }
    }

    /// Notes when the card is done with a frame, and puts both times into `to`, which has room for them. False when
    /// nobody asked for them.
    pub(super) fn end_time(&self, flight: usize, to: &dx::Resource) -> bool {
        let Some(t) = &self.times else { return false };
        let first = flight as u32 * 2;
        // SAFETY: there are two stamps for each frame, and callers keep `to` until the card is done
        unsafe {
            self.list.end_query(&t.heap, dx::QUERY_TIMESTAMP, first + 1);
            self.list.resolve_query_data(&t.heap, dx::QUERY_TIMESTAMP, first, 2, to, 0);
        }
        true
    }

    pub(super) fn ms(&self, ticks: u64) -> f32 {
        self.times.as_ref().map_or(0.0, |t| (ticks as f64 / t.ticks_per_ms) as f32)
    }

    /// Gets a resource ready for something else.
    pub(super) fn barrier(&self, resource: &dx::Resource, before: dx::State, after: dx::State) {
        self.barrier_of_part(resource, dx::ResourceBarrier::DEFAULT.part, before, after);
    }

    /// The same for one level.
    pub(super) fn barrier_of_part(&self, resource: &dx::Resource, part: u32, before: dx::State, after: dx::State) {
        if before == after {
            return;
        }
        let one = dx::ResourceBarrier { resource, part, before, after, ..dx::ResourceBarrier::DEFAULT };
        // SAFETY: it's one barrier, and callers keep the resource until the card is done
        unsafe { self.list.resource_barrier(1, &one) };
    }

    /// Draws into `w` by `h` pixels of a texture from now on.
    pub(super) fn set_target(&self, view: u32, w: u32, h: u32) {
        let area = dx::Viewport { w: w as f32, h: h as f32, ..dx::Viewport::DEFAULT };
        // SAFETY: it's one of each. Callers only pass views of textures that they keep until the card is done.
        unsafe {
            self.list.om_set_render_targets(1, &self.views.at(view), 0, null());
            self.list.rs_set_viewports(1, &area);
        }
        self.set_scissor(Box32 { l: 0, t: 0, r: w as i32, b: h as i32 });
    }

    pub(super) fn set_scissor(&self, area: Box32) {
        // SAFETY: it's one rectangle
        unsafe { self.list.rs_set_scissor_rects(1, &area) };
    }

    /// Fills a part of a texture, which has to be a target now.
    pub(super) fn clear(&self, view: u32, color: Color, area: Box32) {
        // SAFETY: it's one rectangle. Callers only pass views of textures that they keep until the card is done.
        unsafe { self.list.clear_render_target_view(self.views.at(view), &color, 1, &area) };
    }

    pub(super) fn set_constants(&self, c: &Constants) {
        let count = (size_of::<Constants>() / 4) as u32;
        // SAFETY: `c` is this many numbers, and so are the root signature's
        unsafe { self.list.set_graphics_root_32bit_constants(0, count, from_ref(c).cast::<c_void>(), 0) };
    }

    /// Changes only [`Constants::first`].
    pub(super) fn set_first(&self, first: u32) {
        let at = (offset_of!(Constants, first) / 4) as u32;
        // SAFETY: this is one of the root signature's numbers
        unsafe { self.list.set_graphics_root_32bit_constant(0, first, at) };
    }

    /// Lets shaders read records from an address of the card on. `i` is their place in the root signature.
    pub(super) fn set_records(&self, i: u32, address: u64) {
        // SAFETY: callers keep the buffer until the card is done with it
        unsafe { self.list.set_graphics_root_shader_resource_view(i, address) };
    }

    /// `pipeline` is one that was made before it's needed.
    pub(super) fn set_pipeline(&self, pipeline: Option<&Com<dx::PipelineState>>) {
        let pipeline = pipeline.expect("a pipeline that was made before");
        // SAFETY: callers keep it until the card is done with it
        unsafe { self.list.set_pipeline_state(pipeline) };
    }

    /// Two triangles for each quad, or the one over everything that has 3 vertices.
    pub(super) fn draw(&self, vertices: u32, count: u32) {
        // SAFETY: a pipeline, a target and what the shaders read were set before
        unsafe { self.list.draw_instanced(vertices, count, 0, 0) };
    }

    /// Copies a part of `from`. Both are in the states for it.
    pub(super) fn copy(
        &self,
        to: &dx::TextureCopyLocation,
        [x, y]: [u32; 2],
        from: &dx::TextureCopyLocation,
        part: &dx::Box3,
    ) {
        // SAFETY: callers keep both until the card is done. The runtime leaves out what's outside of them.
        unsafe { self.list.copy_texture_region(to, x, y, 0, from, part) };
    }
}
