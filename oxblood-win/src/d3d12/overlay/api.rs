//! What the overlay of a drag needs besides Direct3D 12: a picture of the window as Windows shows it, text as Windows
//! draws it into title bars, and a window with transparent pixels. All of it is loaded when a drag is near, not when the
//! program starts. Named as in the headers without the prefixes, and the numbers are from SDK 10.0.26100.

use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};

use oxblood_core::Color;

use super::super::api::{BGRA8, Box3, SwapChain, structs};
use crate::com::{Com, Guid, interface};
use crate::win32::{Box32, Hwnd};

type Out = *mut *mut c_void;

/// `DWMWA_CLOAK`
pub const CLOAK: u32 = 13;
/// `SW_HIDE`
pub const HIDE: i32 = 0;
/// `SW_SHOWNA`: as it is, without activating it
pub const SHOW: i32 = 8;

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const std::ffi::c_char) -> *mut c_void;
}

// SAFETY: windows are numbers that Windows looks up, so a wrong one is only an error
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    pub safe fn ShowWindow(window: Hwnd, how: i32) -> i32;
}

#[link(name = "dwmapi", kind = "raw-dylib")]
unsafe extern "system" {
    pub safe fn DwmFlush() -> i32;
    pub fn DwmSetWindowAttribute(window: Hwnd, n: u32, value: *const c_void, size: u32) -> i32;
}

#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    pub fn CreateCompatibleDC(dc: *mut c_void) -> *mut c_void;
    pub fn CreateDIBSection(
        dc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut u8,
        section: *mut c_void,
        at: u32,
    ) -> *mut c_void;
    pub fn SelectObject(dc: *mut c_void, object: *mut c_void) -> *mut c_void;
    pub fn DeleteObject(object: *mut c_void) -> i32;
    pub fn DeleteDC(dc: *mut c_void) -> i32;
}

// Functions of libraries that are loaded when they're needed
pub type RoInitialize = unsafe extern "system" fn(kind: u32) -> i32;
pub type RoUninitialize = unsafe extern "system" fn();
pub type CoIncrementMTAUsage = unsafe extern "system" fn(cookie: &mut usize) -> i32;
pub type WindowsCreateString = unsafe extern "system" fn(text: *const u16, len: u32, out: &mut *mut c_void) -> i32;
pub type WindowsDeleteString = unsafe extern "system" fn(text: *mut c_void) -> i32;
pub type RoGetActivationFactory = unsafe extern "system" fn(name: *mut c_void, iid: &Guid, out: Out) -> i32;
pub type D3D11CreateDevice = unsafe extern "system" fn(
    adapter: *mut c_void,
    kind: u32,
    module: *mut c_void,
    flags: u32,
    levels: *const u32,
    level_count: u32,
    sdk: u32,
    device: &mut Option<Com<Device11>>,
    level: *mut u32,
    context: &mut Option<Com<Context11>>,
) -> i32;
pub type CreateDirect3D11DeviceFromDXGIDevice =
    unsafe extern "system" fn(device: &DxgiDevice, out: &mut Option<Com<Inspectable>>) -> i32;
pub type DCompositionCreateDevice = unsafe extern "system" fn(device: *mut c_void, iid: &Guid, out: Out) -> i32;
pub type D2D1CreateFactory = unsafe extern "system" fn(kind: u32, iid: &Guid, options: *const c_void, out: Out) -> i32;
pub type DWriteCreateFactory = unsafe extern "system" fn(kind: u32, iid: &Guid, out: Out) -> i32;

/// A library of the system's, never one next to the program. It stays loaded until the program ends.
#[derive(Clone, Copy)]
pub struct Library(*mut c_void);

impl Library {
    pub fn open(name: &str) -> Option<Self> {
        /// `LOAD_LIBRARY_SEARCH_SYSTEM32`
        const ONLY_SYSTEM: u32 = 0x800;
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: the name ends with a zero, and libraries of the system can be loaded into any program
        let library = unsafe { LoadLibraryExW(name.as_ptr(), null_mut(), ONLY_SYSTEM) };
        (!library.is_null()).then_some(Self(library))
    }

    /// # Safety
    ///
    /// `F` has to be the type of the function with this name.
    pub unsafe fn function<F: Copy>(self, name: &CStr) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<*mut c_void>()) }
        // SAFETY: the library is loaded
        let address = unsafe { GetProcAddress(self.0, name.as_ptr()) };
        // SAFETY: both are one pointer, and the caller says that it's this type
        (!address.is_null()).then(|| unsafe { std::mem::transmute_copy(&address) })
    }
}

structs! {
    /// `D3D11_TEXTURE2D_DESC`
    struct Texture2DDesc [44] {
        w: u32 = 0,
        h: u32 = 0,
        mips: u32 = 1,
        layers: u32 = 1,
        format: u32 = BGRA8,
        samples: u32 = 1,
        quality: u32 = 0,
        /// Staging, which the CPU reads
        usage: u32 = 3,
        bind: u32 = 0,
        cpu: u32 = 0x20000,
        misc: u32 = 0,
    }

    /// `D3D11_MAPPED_SUBRESOURCE`
    struct MappedSubresource [16] {
        at: *const u8 = null(),
        pitch: u32 = 0,
        depth: u32 = 0,
    }

    /// `BITMAPINFOHEADER` and one color
    struct BitmapInfo [44] {
        size: u32 = 40,
        w: i32 = 0,
        /// Negative when it begins at the top
        h: i32 = 0,
        planes: u16 = 1,
        bits: u16 = 32,
        rest: [u32; 7] = [0; 7],
    }

    /// `D2D1_RENDER_TARGET_PROPERTIES`: BGRA without alpha at 96 dpi
    struct RenderTargetProperties [28] {
        /// Software, because a target of the card takes 30 ms to make
        kind: u32 = 1,
        format: u32 = BGRA8,
        alpha: u32 = 3,
        dpi_x: f32 = 96.0,
        dpi_y: f32 = 96.0,
        usage: u32 = 0,
        level: u32 = 0,
    }

    /// `DWRITE_TRIMMING`, by the letter
    struct Trimming [12] {
        by: u32 = 1,
        delimiter: u32 = 0,
        count: u32 = 0,
    }

    /// `DWRITE_TEXT_METRICS`
    struct TextMetrics [36] {
        left: f32 = 0.0,
        top: f32 = 0.0,
        inner: f32 = 0.0,
        w: f32 = 0.0,
        h: f32 = 0.0,
        box_w: f32 = 0.0,
        box_h: f32 = 0.0,
        depth: u32 = 0,
        lines: u32 = 0,
    }

    /// `D2D1_RECT_F` and `DWRITE_OVERHANG_METRICS`
    struct RectF [16] {
        l: f32 = 0.0,
        t: f32 = 0.0,
        r: f32 = 0.0,
        b: f32 = 0.0,
    }

    /// `SizeInt32`, which is passed in one register
    struct Size [8] {
        w: i32 = 0,
        h: i32 = 0,
    }
}

// The swapchain of a composition
interface! {
    /// `IDCompositionDevice`
    pub CompositionDevice(0xc37ea93a_e7aa_450d_b16f_9746cb0407f3) {
        3 safe fn commit() -> i32;
        6 safe fn create_target_for_hwnd(window: Hwnd, on_top: i32, out: &mut Option<Com<CompositionTarget>>) -> i32;
        7 safe fn create_visual(out: &mut Option<Com<CompositionVisual>>) -> i32;
    }

    /// `IDCompositionTarget`
    pub CompositionTarget(0xeacdd04c_117e_4e17_88f4_d1b12b0e3d89) {
        3 safe fn set_root(visual: &CompositionVisual) -> i32;
    }

    /// `IDCompositionVisual`
    pub CompositionVisual(0x4d93059d_097b_4651_9a60_f0f25116e2f3) {
        15 safe fn set_content(content: &SwapChain) -> i32;
    }
}

// Direct3D 11
interface! {
    /// `ID3D11Device`
    pub Device11(0xdb6f6ddb_ac77_4e88_8253_819df9bbf140) {
        5 unsafe fn create_texture2d(
            desc: &Texture2DDesc, data: *const c_void, out: &mut Option<Com<Texture11>>,
        ) -> i32;
    }

    /// `ID3D11DeviceContext`
    pub Context11(0xc0bfa96c_e089_44fb_8eaf_26f8796190da) {
        14 unsafe fn map(texture: &Texture11, part: u32, kind: u32, flags: u32, out: &mut MappedSubresource) -> i32;
        15 unsafe fn unmap(texture: &Texture11, part: u32);
        46 safe fn copy_subresource_region(
            to: &Texture11, to_part: u32, x: u32, y: u32, z: u32, from: &Texture11, from_part: u32, part: &Box3,
        );
    }

    /// `ID3D11Texture2D`
    pub Texture11(0x6f15aaf2_d208_4e89_9ab4_489535d34f9c) {}

    /// `ID3D11Multithread`
    pub Multithread(0x9b7e4e00_342c_4106_a19f_4f2704f689f0) {
        5 safe fn set_multithread_protected(on: i32) -> i32;
    }

    /// `IDXGIDevice`
    pub DxgiDevice(0x54ec77fa_1377_44e6_8c32_88fd5f44c84c) {}
}

// Capturing
interface! {
    /// `IInspectable`
    pub Inspectable(0xaf86e2e0_b12d_4c6a_9c5a_d7aa65101e90) {}

    /// `IDirect3DDevice`
    pub RtDevice(0xa37624ab_8d5f_4650_9d3e_9eae3d9bc670) {}

    /// `IDirect3DSurface`
    pub RtSurface(0x0bf4a146_13c1_4694_bee3_7abf15eaf586) {}

    /// `IDirect3DDxgiInterfaceAccess`
    pub InterfaceAccess(0xa9b3d012_3df2_4ee3_b8d1_8695f457d3c1) {
        3 unsafe fn get_interface(iid: &Guid, out: Out) -> i32;
    }

    /// `IGraphicsCaptureItemInterop`
    pub CaptureItemInterop(0x3628e81b_3cac_4c60_b7f4_23ce0e0c3356) {
        3 unsafe fn create_for_window(window: Hwnd, iid: &Guid, out: Out) -> i32;
    }

    /// `IGraphicsCaptureItem`
    pub CaptureItem(0x79c3f95b_31f7_4ec2_a464_632ef5d30760) {
        7 safe fn get_size(out: &mut Size) -> i32;
    }

    /// `IDirect3D11CaptureFramePoolStatics2`
    pub FramePoolStatics(0x589b103f_6bbc_5df5_a991_02e28b3b66d5) {
        6 safe fn create_free_threaded(
            device: &RtDevice, format: u32, count: i32, size: Size, out: &mut Option<Com<FramePool>>,
        ) -> i32;
    }

    /// `IDirect3D11CaptureFramePool`
    pub FramePool(0x24eb6d22_1975_422e_82e7_780dbd8ddf24) {
        7 safe fn try_get_next_frame(out: &mut Option<Com<CaptureFrame>>) -> i32;
        10 safe fn create_capture_session(item: &CaptureItem, out: &mut Option<Com<CaptureSession>>) -> i32;
    }

    /// `IDirect3D11CaptureFrame`
    pub CaptureFrame(0xfa50c623_38da_4b32_acf3_fa9734ad800e) {
        6 safe fn get_surface(out: &mut Option<Com<RtSurface>>) -> i32;
        8 safe fn get_content_size(out: &mut Size) -> i32;
    }

    /// `IGraphicsCaptureSession`
    pub CaptureSession(0x814e42a9_f70f_4ad7_939b_fddcc6eb880d) {
        6 safe fn start_capture() -> i32;
    }

    /// `IGraphicsCaptureSession2`
    pub CaptureSession2(0x2c39ae40_7d2e_5044_804e_8b6799d4cf9e) {
        7 safe fn put_is_cursor_capture_enabled(on: u8) -> i32;
    }

    /// `IGraphicsCaptureSession3`
    pub CaptureSession3(0xf2cdd966_22ae_5ea1_9596_3a289344c3be) {
        7 safe fn put_is_border_required(on: u8) -> i32;
    }

    /// `IClosable`
    pub Closable(0x30d5a829_7fa4_4026_83bb_d75bae4ea99e) {
        6 safe fn close() -> i32;
    }
}

// Text
interface! {
    /// `IDWriteFactory`
    pub DWriteFactory(0xb859ee5a_d838_4b5b_a2e8_1adc7d93db48) {
        15 unsafe fn create_text_format(
            face: *const u16, fonts: *mut c_void, weight: i32, style: u32, stretch: u32, size: f32, locale: *const u16,
            out: &mut Option<Com<TextFormat>>,
        ) -> i32;
        18 unsafe fn create_text_layout(
            text: *const u16, len: u32, format: &TextFormat, w: f32, h: f32, out: &mut Option<Com<TextLayout>>,
        ) -> i32;
        20 safe fn create_ellipsis_trimming_sign(format: &TextFormat, out: &mut Option<Com<InlineObject>>) -> i32;
    }

    /// `IDWriteTextFormat`
    pub TextFormat(0x9c906818_31d7_4fd3_a151_7c5e225db55a) {
        4 safe fn set_paragraph_alignment(value: u32) -> i32;
        5 safe fn set_word_wrapping(value: u32) -> i32;
        9 safe fn set_trimming(by: &Trimming, sign: &InlineObject) -> i32;
    }

    /// `IDWriteTextLayout`
    pub TextLayout(0x53737037_6d14_410b_9bfe_0b182bb70961) {
        60 safe fn get_metrics(out: &mut TextMetrics) -> i32;
        61 safe fn get_overhang_metrics(out: &mut RectF) -> i32;
    }

    /// `IDWriteInlineObject`
    pub InlineObject(0x8339fde3_106f_47ab_8373_1c6295eb10b3) {}

    /// `ID2D1Factory`
    pub D2dFactory(0x06152247_6f50_465a_9245_118bfd3b6007) {
        16 safe fn create_dc_render_target(how: &RenderTargetProperties, out: &mut Option<Com<DcRenderTarget>>) -> i32;
    }

    /// `ID2D1DCRenderTarget`
    pub DcRenderTarget(0x1c51bc64_de61_46fd_9899_63a5d8f03950) {
        8 unsafe fn create_solid_color_brush(
            color: &Color, how: *const c_void, out: &mut Option<Com<SolidColorBrush>>,
        ) -> i32;
        27 unsafe fn draw_text(
            text: *const u16, len: u32, format: &TextFormat, area: &RectF, brush: &SolidColorBrush, options: u32,
            measuring: u32,
        );
        34 safe fn set_text_antialias_mode(value: u32);
        47 unsafe fn clear(color: &Color);
        48 safe fn begin_draw();
        49 unsafe fn end_draw(tag1: *mut u64, tag2: *mut u64) -> i32;
        57 unsafe fn bind_dc(dc: *mut c_void, area: &Box32) -> i32;
    }

    /// `ID2D1SolidColorBrush`
    pub SolidColorBrush(0x2cd906a9_12e2_11dc_9fed_001143a055f9) {}
}
