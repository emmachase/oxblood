//! Metal as it's called here: an owner for every kind of object, with the methods that are used of it.
//!
//! The types in every [`msg!`] are those of the system's headers, where NSUInteger and all of Metal's enums are `u64`.
//! Unless a function says otherwise, what it's given are objects of the right kind, because only this file makes them.

use std::ffi::c_void;
use std::ptr::from_ref;

use oxblood_core::Color;

use super::{Card, Error};
use crate::objc::{Cf, Flag, Id, NsString, Obj, Receiver, class, msg, text_of};

#[cfg_attr(target_os = "macos", link(name = "Metal", kind = "framework"))]
unsafe extern "C" {
    safe fn MTLCreateSystemDefaultDevice() -> Option<Id>;
    safe fn MTLCopyAllDevices() -> Option<Id>;
}

#[cfg_attr(target_os = "macos", link(name = "CoreGraphics", kind = "framework"))]
unsafe extern "C" {
    static kCGColorSpaceSRGB: *const c_void;
    fn CGColorSpaceCreateWithName(name: *const c_void) -> Option<Cf>;
}

// Where CAMetalLayer is
#[cfg_attr(target_os = "macos", link(name = "QuartzCore", kind = "framework"))]
unsafe extern "C" {}

/// MTLPixelFormat
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Format {
    R8 = 10,
    Rgba8 = 70,
    Bgra8 = 80,
    Rgba16F = 115,
}

/// What happens to what was in a texture when a pass begins to draw into it.
#[derive(Clone, Copy)]
pub(super) enum Load {
    /// All of it is painted over
    Whatever,
    Keep,
    /// The color is premultiplied
    Clear(Color),
}

/// `struct Frame` in shaders/common.metal, 64 bytes.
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

/// MTLClearColor
#[derive(Clone, Copy)]
#[repr(C)]
struct ClearColor {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

/// MTLViewport
#[derive(Clone, Copy)]
#[repr(C)]
struct Viewport {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    near: f64,
    far: f64,
}

/// MTLScissorRect
#[derive(Clone, Copy)]
#[repr(C)]
struct Scissor {
    x: u64,
    y: u64,
    w: u64,
    h: u64,
}

/// MTLSize, and MTLOrigin where it's a place
#[derive(Clone, Copy)]
#[repr(C)]
struct Extent {
    x: u64,
    y: u64,
    z: u64,
}

/// CGSize
#[derive(Clone, Copy)]
#[repr(C)]
struct Size {
    w: f64,
    h: f64,
}

const _: () = {
    assert!(size_of::<Constants>() == 64);
    assert!(size_of::<ClearColor>() == 32);
    assert!(size_of::<Viewport>() == 48);
    assert!(size_of::<Scissor>() == 32);
    assert!(size_of::<Extent>() == 24);
    assert!(size_of::<Size>() == 16);
};

/// MTLStorageModePrivate
const PRIVATE: u64 = 2;
/// MTLResourceStorageModeShared
const SHARED: u64 = 0;
/// MTLTextureUsageShaderRead and MTLTextureUsageRenderTarget
const READ_AND_TARGET: u64 = 5;
/// MTLStoreActionStore
const STORE: u64 = 1;

// MTLPrimitiveType
const TRIANGLES: u64 = 3;
const TRIANGLE_STRIP: u64 = 4;

// MTLBlendFactor
const FACTOR_ONE: u64 = 1;
const FACTOR_NOT_SOURCE_ALPHA: u64 = 5;

// MTLCommandBufferStatus
const STATUS_COMPLETED: u64 = 4;
const STATUS_ERROR: u64 = 5;

/// What an NSError says.
///
/// # Safety
///
/// It has to be nil or an NSError that still exists.
unsafe fn error(what: &'static str, error: Obj) -> Error {
    if error.is_nil() {
        return Error::new(what);
    }
    // SAFETY: the types are those of NSError
    let (why, code) = unsafe {
        let why = text_of(msg!(error, c"localizedDescription", fn() -> Obj));
        (why, msg!(error, c"code", fn() -> i64))
    };
    Error { code, what: format!("{what}: {why}").into() }
}

/// An MTLDevice, a graphics card.
pub(super) struct Device(Id);

impl Device {
    /// `None` when there's no card with Metal.
    pub(super) fn choose(card: Card) -> Option<Self> {
        if card != Card::Display
            && let Some(all) = MTLCopyAllDevices()
        {
            // SAFETY: it's an NSArray of MTLDevices, which keeps them until one of them is kept here
            let found = unsafe {
                (0..msg!(all, c"count", fn() -> u64))
                    .map(|i| msg!(all, c"objectAtIndex:", fn(u64) -> Obj, i))
                    .find(|d| msg!(d, c"isLowPower", fn() -> Flag).is_yes() == (card == Card::Saving))
                    .and_then(|d| Id::keep(d))
            };
            if let Some(found) = found {
                return Some(Self(found));
            }
        }
        MTLCreateSystemDefaultDevice().map(Self)
    }

    pub(super) fn make_queue(&self) -> Result<Queue, Error> {
        // SAFETY: the types are those of MTLDevice, and the queue belongs to the caller
        let queue = unsafe { msg!(self.0, c"newCommandQueue", fn() -> Option<Id>) };
        queue.map(Queue).ok_or(Error::new("newCommandQueue"))
    }

    /// A buffer both sides see.
    pub(super) fn make_buffer(&self, size: usize) -> Result<Buffer, Error> {
        // SAFETY: the types are those of MTLDevice and MTLBuffer. The buffer belongs to the caller. One that both sides
        // see has its contents in one place for as long as it exists.
        unsafe {
            let made = msg!(self.0, c"newBufferWithLength:options:", fn(u64, u64) -> Option<Id>, size as u64, SHARED);
            let object = made.ok_or_else(|| Error::new(format!("a buffer of {size} bytes")))?;
            let mapped = msg!(object, c"contents", fn() -> *mut u8);
            Ok(Buffer { object, mapped, size })
        }
    }

    /// A texture only the card sees, with anything in it.
    pub(super) fn make_texture(&self, w: u32, h: u32, mips: u32, format: Format) -> Result<Texture, Error> {
        // SAFETY: the types are those of MTLTextureDescriptor and MTLDevice, and the texture belongs to the caller
        let made = unsafe {
            let desc = msg!(class(c"MTLTextureDescriptor"), c"new", fn() -> Option<Id>);
            msg!(desc, c"setPixelFormat:", fn(u64), format as u64);
            msg!(desc, c"setWidth:", fn(u64), w.into());
            msg!(desc, c"setHeight:", fn(u64), h.into());
            msg!(desc, c"setMipmapLevelCount:", fn(u64), mips.into());
            msg!(desc, c"setStorageMode:", fn(u64), PRIVATE);
            msg!(desc, c"setUsage:", fn(u64), READ_AND_TARGET);
            msg!(self.0, c"newTextureWithDescriptor:", fn(Obj) -> Option<Id>, desc.obj())
        };
        let object = made.ok_or_else(|| Error::new(format!("a texture of {w} x {h}")))?;
        Ok(Texture { object, w, h, mips, format, slot: 0 })
    }

    /// Compiles a source and puts two of its functions together. They `blend` with ONE and ONE_MINUS_SOURCE_ALPHA, or
    /// replace what's there.
    pub(super) fn make_pipeline(
        &self,
        source: &str,
        vs: &str,
        ps: &str,
        format: Format,
        blend: bool,
    ) -> Result<Pipeline, Error> {
        let source = NsString::new(source);
        let mut why = Obj::NIL;
        // SAFETY: the types are those of MTLDevice, MTLLibrary and the descriptors. What's behind `new` belongs to the
        // caller, and the errors to the pool. The descriptor keeps its attachments.
        unsafe {
            let library = msg!(
                self.0,
                c"newLibraryWithSource:options:error:",
                fn(Obj, Obj, *mut Obj) -> Option<Id>,
                source.obj(),
                Obj::NIL,
                &mut why
            );
            let Some(library) = library else { return Err(error("compiling a shader", why)) };
            let function =
                |name: &str| msg!(library, c"newFunctionWithName:", fn(Obj) -> Option<Id>, NsString::new(name).obj());
            let (Some(vertex), Some(fragment)) = (function(vs), function(ps)) else {
                return Err(Error::new("a shader without its functions"));
            };
            let desc = msg!(class(c"MTLRenderPipelineDescriptor"), c"new", fn() -> Option<Id>);
            msg!(desc, c"setVertexFunction:", fn(Obj), vertex.obj());
            msg!(desc, c"setFragmentFunction:", fn(Obj), fragment.obj());
            let target = first_attachment(desc.obj());
            msg!(target, c"setPixelFormat:", fn(u64), format as u64);
            if blend {
                msg!(target, c"setBlendingEnabled:", fn(bool), true);
                msg!(target, c"setSourceRGBBlendFactor:", fn(u64), FACTOR_ONE);
                msg!(target, c"setSourceAlphaBlendFactor:", fn(u64), FACTOR_ONE);
                msg!(target, c"setDestinationRGBBlendFactor:", fn(u64), FACTOR_NOT_SOURCE_ALPHA);
                msg!(target, c"setDestinationAlphaBlendFactor:", fn(u64), FACTOR_NOT_SOURCE_ALPHA);
            }
            let made = msg!(
                self.0,
                c"newRenderPipelineStateWithDescriptor:error:",
                fn(Obj, *mut Obj) -> Option<Id>,
                desc.obj(),
                &mut why
            );
            made.map(Pipeline).ok_or_else(|| error("making a pipeline", why))
        }
    }
}

/// # Safety
///
/// It has to be the descriptor of a pipeline or of a pass, which keeps what's returned.
unsafe fn first_attachment(desc: Obj) -> Obj {
    // SAFETY: both kinds have such an array, with the same method
    unsafe {
        let all = msg!(desc, c"colorAttachments", fn() -> Obj);
        msg!(all, c"objectAtIndexedSubscript:", fn(u64) -> Obj, 0)
    }
}

/// An MTLRenderPipelineState
pub(super) struct Pipeline(Id);

/// An MTLBuffer that both sides see.
pub(super) struct Buffer {
    object: Id,
    mapped: *mut u8,
    pub(super) size: usize,
}

impl Buffer {
    /// What the CPU sees at `at`, with room for `count` records. The card has to be done with it.
    pub(super) fn place<T>(&self, at: usize, count: usize) -> *mut T {
        assert!(at + count * size_of::<T>() <= self.size);
        // SAFETY: it's inside of the buffer
        unsafe { self.mapped.add(at) }.cast()
    }

    /// Copies records to `at`. The card has to be done with that part.
    pub(super) fn write<T: Copy>(&self, at: usize, from: &[T]) {
        // SAFETY: there's room for all of it, and what the card sees is nobody's slice
        unsafe {
            self.place::<u8>(at, size_of_val(from)).copy_from_nonoverlapping(from.as_ptr().cast(), size_of_val(from))
        }
    }

    /// All of it. The card has to be done with the buffer or not know it yet.
    pub(super) fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: the buffer is this big, and nobody else has it meanwhile
        unsafe { std::slice::from_raw_parts_mut(self.mapped, self.size) }
    }
}

/// An MTLTexture. A copy is another owner of the same one.
#[derive(Clone)]
pub(super) struct Texture {
    object: Id,
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) mips: u32,
    pub(super) format: Format,
    /// Its place in the table of textures, 0 for none
    pub(super) slot: u32,
}

impl Texture {
    /// What stands for it in the table of textures.
    pub(super) fn resource(&self) -> u64 {
        // SAFETY: an MTLResourceID is a struct of one u64, which is returned as if it were alone
        unsafe { msg!(self.object, c"gpuResourceID", fn() -> u64) }
    }

    pub(super) fn obj(&self) -> Obj {
        self.object.obj()
    }
}

/// An MTLCommandQueue
pub(super) struct Queue(Id);

impl Queue {
    pub(super) fn make_commands(&self) -> Result<Commands, Error> {
        // SAFETY: the types are those of MTLCommandQueue, and the pool still has the list
        let commands = unsafe { Id::keep(msg!(self.0, c"commandBuffer", fn() -> Obj)) };
        commands.map(Commands).ok_or(Error::new("commandBuffer"))
    }
}

/// An MTLCommandBuffer, a list of commands. It keeps everything that's used in it.
#[derive(Clone)]
pub(super) struct Commands(Id);

impl Commands {
    /// Draws into the first `w` by `h` pixels of a level of a texture until [`Painter::end`].
    pub(super) fn paint(&self, texture: &Texture, level: u32, w: u32, h: u32, load: Load) -> Painter {
        // SAFETY: the types are those of the descriptors, MTLCommandBuffer and MTLRenderCommandEncoder. The pool still
        // has the descriptor and the encoder.
        unsafe {
            let desc = msg!(class(c"MTLRenderPassDescriptor"), c"renderPassDescriptor", fn() -> Obj);
            let into = first_attachment(desc);
            msg!(into, c"setTexture:", fn(Obj), texture.obj());
            msg!(into, c"setLevel:", fn(u64), level.into());
            // MTLLoadAction
            let action = match load {
                Load::Whatever => 0,
                Load::Keep => 1,
                Load::Clear(_) => 2,
            };
            msg!(into, c"setLoadAction:", fn(u64), action);
            msg!(into, c"setStoreAction:", fn(u64), STORE);
            if let Load::Clear(Color { r, g, b, a }) = load {
                let color = ClearColor { r: r.into(), g: g.into(), b: b.into(), a: a.into() };
                msg!(into, c"setClearColor:", fn(ClearColor), color);
            }
            let painter = Id::keep(msg!(self.0, c"renderCommandEncoderWithDescriptor:", fn(Obj) -> Obj, desc));
            let view = Viewport { x: 0.0, y: 0.0, w: w.into(), h: h.into(), near: 0.0, far: 1.0 };
            msg!(painter, c"setViewport:", fn(Viewport), view);
            msg!(painter, c"setScissorRect:", fn(Scissor), Scissor { x: 0, y: 0, w: w.into(), h: h.into() });
            Painter(painter)
        }
    }

    pub(super) fn copy(&self) -> Copier {
        // SAFETY: the types are those of MTLCommandBuffer, and the pool still has the encoder
        Copier(unsafe { Id::keep(msg!(self.0, c"blitCommandEncoder", fn() -> Obj)) })
    }

    /// Sends it to the card. Nothing can be added afterwards.
    pub(super) fn commit(&self) {
        // SAFETY: the types are those of MTLCommandBuffer
        unsafe { msg!(self.0, c"commit", fn()) }
    }

    /// Whether the card is done with it, and what went wrong.
    pub(super) fn is_done(&self) -> Option<Result<(), Error>> {
        // SAFETY: the types are those of MTLCommandBuffer, and the pool has the error
        unsafe {
            match msg!(self.0, c"status", fn() -> u64) {
                status if status < STATUS_COMPLETED => None,
                STATUS_ERROR => Some(Err(error("the card", msg!(self.0, c"error", fn() -> Obj)))),
                _ => Some(Ok(())),
            }
        }
    }

    /// How long the card took for it, once it's done.
    pub(super) fn millis(&self) -> f32 {
        // SAFETY: the types are those of MTLCommandBuffer, where times are seconds
        let secs = unsafe { msg!(self.0, c"GPUEndTime", fn() -> f64) - msg!(self.0, c"GPUStartTime", fn() -> f64) };
        (secs * 1000.0) as f32
    }

    pub(super) fn wait(&self) {
        // SAFETY: the types are those of MTLCommandBuffer
        unsafe { msg!(self.0, c"waitUntilCompleted", fn()) }
    }

    pub(super) fn wait_until_scheduled(&self) {
        // SAFETY: the types are those of MTLCommandBuffer
        unsafe { msg!(self.0, c"waitUntilScheduled", fn()) }
    }

    /// Shows a drawable at the next refresh after the list is done.
    pub(super) fn present(&self, drawable: &Drawable) {
        // SAFETY: the types are those of MTLCommandBuffer
        unsafe { msg!(self.0, c"presentDrawable:", fn(Obj), drawable.0.obj()) }
    }
}

/// An MTLRenderCommandEncoder, or nil when Metal refused one: then nothing is painted, and the list ends with an error.
pub(super) struct Painter(Option<Id>);

impl Painter {
    pub(super) fn end(self) {
        // SAFETY: the types are those of MTLCommandEncoder, and this is the only one who ends it
        unsafe { msg!(self.0, c"endEncoding", fn()) }
    }

    pub(super) fn set_pipeline(&self, pipeline: &Pipeline) {
        // SAFETY: the types are those of MTLRenderCommandEncoder
        unsafe { msg!(self.0, c"setRenderPipelineState:", fn(Obj), pipeline.0.obj()) }
    }

    /// Buffer `i` for both functions, from `at` on
    pub(super) fn set_buffer(&self, i: u64, buffer: &Buffer, at: usize) {
        assert!(at < buffer.size);
        // SAFETY: the types are those of MTLRenderCommandEncoder, and `at` is inside of the buffer
        unsafe {
            let (object, at) = (buffer.object.obj(), at as u64);
            msg!(self.0, c"setVertexBuffer:offset:atIndex:", fn(Obj, u64, u64), object, at, i);
            msg!(self.0, c"setFragmentBuffer:offset:atIndex:", fn(Obj, u64, u64), object, at, i);
        }
    }

    /// The constants for both functions. They are copied at once.
    pub(super) fn set_constants(&self, c: &Constants) {
        let (bytes, size) = (from_ref(c).cast(), size_of::<Constants>() as u64);
        // SAFETY: the types are those of MTLRenderCommandEncoder, and the constants are this big
        unsafe {
            msg!(self.0, c"setVertexBytes:length:atIndex:", fn(*const c_void, u64, u64), bytes, size, 0);
            msg!(self.0, c"setFragmentBytes:length:atIndex:", fn(*const c_void, u64, u64), bytes, size, 0);
        }
    }

    /// The one texture a pass reads that doesn't use the table.
    pub(super) fn set_texture(&self, t: &Texture) {
        // SAFETY: the types are those of MTLRenderCommandEncoder
        unsafe { msg!(self.0, c"setFragmentTexture:atIndex:", fn(Obj, u64), t.obj(), 0) }
    }

    /// Announces textures that are read through the table, which Metal can't see by itself.
    ///
    /// # Safety
    ///
    /// All of them have to be textures that still exist.
    pub(super) unsafe fn use_textures(&self, list: &[Obj]) {
        if list.is_empty() {
            return;
        }
        // SAFETY: the types are those of MTLRenderCommandEncoder, `Obj` is laid out as the pointer, and the length is the
        // list's. The last two are MTLResourceUsageRead and MTLRenderStageFragment.
        unsafe {
            msg!(
                self.0,
                c"useResources:count:usage:stages:",
                fn(*const Obj, u64, u64, u64),
                list.as_ptr(),
                list.len() as u64,
                1,
                2
            );
        }
    }

    /// `vertices` is 4 for quads and 3 for the triangle over everything.
    pub(super) fn draw(&self, vertices: u64, count: u32) {
        let kind = if vertices == 3 { TRIANGLES } else { TRIANGLE_STRIP };
        // SAFETY: the types are those of MTLRenderCommandEncoder
        unsafe {
            msg!(
                self.0,
                c"drawPrimitives:vertexStart:vertexCount:instanceCount:",
                fn(u64, u64, u64, u64),
                kind,
                0,
                vertices,
                count.into()
            );
        }
    }
}

/// An MTLBlitCommandEncoder, or nil when Metal refused one, see [`Painter`].
pub(super) struct Copier(Option<Id>);

impl Copier {
    pub(super) fn end(self) {
        // SAFETY: the types are those of MTLCommandEncoder, and this is the only one who ends it
        unsafe { msg!(self.0, c"endEncoding", fn()) }
    }

    /// Copies `w` by `h` texels from `from` in a buffer, where rows are `pitch` bytes apart, to `x`, `y` in the first
    /// level of a texture.
    pub(super) fn fill(&self, t: &Texture, [x, y, w, h]: [u32; 4], buffer: &Buffer, from: usize, pitch: usize) {
        let all = pitch * h as usize;
        assert!(x + w <= t.w && y + h <= t.h && from + all <= buffer.size);
        // SAFETY: the types are those of MTLBlitCommandEncoder, and what's copied is inside of both
        unsafe {
            msg!(
                self.0,
                c"copyFromBuffer:sourceOffset:sourceBytesPerRow:sourceBytesPerImage:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:",
                fn(Obj, u64, u64, u64, Extent, Obj, u64, u64, Extent),
                buffer.object.obj(),
                from as u64,
                pitch as u64,
                all as u64,
                Extent { x: w.into(), y: h.into(), z: 1 },
                t.obj(),
                0,
                0,
                Extent { x: x.into(), y: y.into(), z: 0 }
            );
        }
    }

    /// Copies the first level of a texture into a buffer, with rows `pitch` bytes apart.
    pub(super) fn read(&self, t: &Texture, buffer: &Buffer, pitch: usize) {
        let all = pitch * t.h as usize;
        assert!(all <= buffer.size);
        // SAFETY: the types are those of MTLBlitCommandEncoder, and there's room for all of it
        unsafe {
            msg!(
                self.0,
                c"copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toBuffer:destinationOffset:destinationBytesPerRow:destinationBytesPerImage:",
                fn(Obj, u64, u64, Extent, Extent, Obj, u64, u64, u64),
                t.obj(),
                0,
                0,
                Extent { x: 0, y: 0, z: 0 },
                Extent { x: t.w.into(), y: t.h.into(), z: 1 },
                buffer.object.obj(),
                0,
                pitch as u64,
                all as u64
            );
        }
    }
}

/// A CAMetalLayer, what a window shows.
pub(super) struct Layer(Id);

impl Layer {
    /// # Safety
    ///
    /// It has to be nil or a CAMetalLayer that still exists.
    pub(super) unsafe fn keep(layer: *mut c_void) -> Option<Self> {
        // SAFETY: the caller promises it
        unsafe { Id::keep(Obj(layer)) }.map(Self)
    }

    /// Three drawables, sRGB, and readable by the backdrop blur.
    pub(super) fn set_up(&self, device: &Device) {
        // SAFETY: the types are those of CAMetalLayer, which keeps the color space. The name of that is a constant.
        unsafe {
            msg!(self.0, c"setDevice:", fn(Obj), device.0.obj());
            msg!(self.0, c"setPixelFormat:", fn(u64), Format::Bgra8 as u64);
            msg!(self.0, c"setFramebufferOnly:", fn(bool), false);
            msg!(self.0, c"setMaximumDrawableCount:", fn(u64), 3);
            // Without one the colors are the display's own, too strong on most Macs
            if let Some(space) = CGColorSpaceCreateWithName(kCGColorSpaceSRGB) {
                msg!(self.0, c"setColorspace:", fn(*const c_void), space.as_ptr());
            }
        }
    }

    pub(super) fn set_size(&self, w: u32, h: u32) {
        // SAFETY: the types are those of CAMetalLayer
        unsafe { msg!(self.0, c"setDrawableSize:", fn(Size), Size { w: w.into(), h: h.into() }) }
    }

    /// Whether drawables are shown together with the changes to the window.
    pub(super) fn set_with_window(&self, on: bool) {
        // SAFETY: the types are those of CAMetalLayer
        unsafe { msg!(self.0, c"setPresentsWithTransaction:", fn(bool), on) }
    }

    /// Waits while all three are in use, and gives up after a second.
    pub(super) fn next_drawable(&self) -> Option<Drawable> {
        // SAFETY: the types are those of CAMetalLayer, and the pool still has the drawable
        unsafe { Id::keep(msg!(self.0, c"nextDrawable", fn() -> Obj)) }.map(Drawable)
    }
}

/// A CAMetalDrawable
pub(super) struct Drawable(Id);

impl Drawable {
    /// Its texture, which has the size and the format the layer was told.
    pub(super) fn texture(&self, w: u32, h: u32) -> Option<Texture> {
        // SAFETY: the types are those of CAMetalDrawable, which has the texture
        let object = unsafe { Id::keep(msg!(self.0, c"texture", fn() -> Obj)) }?;
        Some(Texture { object, w, h, mips: 1, format: Format::Bgra8, slot: 0 })
    }

    pub(super) fn present(&self) {
        // SAFETY: the types are those of MTLDrawable
        unsafe { msg!(self.0, c"present", fn()) }
    }
}
