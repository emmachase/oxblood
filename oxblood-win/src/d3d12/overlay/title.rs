//! The text of a title bar as Windows draws it: in the title bar's font, gray, on one line, centered in the bar's height
//! and cut with an ellipsis where it doesn't fit.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use oxblood_core::Color;

use super::api::{self as dx, Library};
use crate::com::{Com, Failed, check};
use crate::win32::{Box32, TitleBar};

/// The factories for text.
pub(in crate::d3d12) struct Texts {
    d2d: Com<dx::D2dFactory>,
    dwrite: Com<dx::DWriteFactory>,
}

// SAFETY: DirectWrite's shared factory is for any thread. Direct2D's is for one thread at a time, which owning it means.
unsafe impl Send for Texts {}

const LOCALE: &[u16] = &[b'e' as u16, b'n' as u16, b'-' as u16, b'u' as u16, b's' as u16, 0];

/// `DWRITE_WORD_WRAPPING_NO_WRAP`
const NO_WRAP: u32 = 1;
/// `DWRITE_PARAGRAPH_ALIGNMENT_CENTER`
const CENTER: u32 = 2;
/// `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`
const GRAY: u32 = 2;

/// The width and height of the box a line of text is in.
#[derive(Clone, Copy)]
pub(super) struct Room {
    pub(super) w: f32,
    pub(super) h: f32,
}

pub(super) struct TitleText {
    /// How wide `pixels` is, BGRA
    pub(super) w: i32,
    pub(super) pixels: Vec<u8>,
    /// The text is whole, so it's the same in any wider box
    pub(super) whole: bool,
}

impl Texts {
    /// Loads Direct2D and DirectWrite, which stay loaded.
    pub(super) fn open() -> Option<Self> {
        // SAFETY: these are the types of the functions in d2d1.h and dwrite.h, and they write the factories they're
        // asked for
        let texts = unsafe {
            let make_d2d: dx::D2D1CreateFactory = Library::open("d2d1.dll")?.function(c"D2D1CreateFactory")?;
            let make_dwrite: dx::DWriteCreateFactory = Library::open("dwrite.dll")?.function(c"DWriteCreateFactory")?;
            let d2d = Com::make("D2D1CreateFactory", |iid, out| make_d2d(0, iid, null(), out)).ok()?;
            let dwrite = Com::make("DWriteCreateFactory", |iid, out| make_dwrite(0, iid, out)).ok()?;
            Self { d2d, dwrite }
        };
        // The first text of a program looks for the font, which takes long
        let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        if let Ok(format) = texts.format(&face, 400, 12.0)
            && let Ok(layout) = texts.layout(&face[..8], &format, Room { w: 1000.0, h: 20.0 })
        {
            layout.get_metrics(&mut dx::TextMetrics::DEFAULT.clone());
        }
        Some(texts)
    }

    /// `face` ends with a 0.
    fn format(&self, face: &[u16], weight: i32, size: f32) -> Result<Com<dx::TextFormat>, Failed> {
        assert_eq!(face.last(), Some(&0));
        Com::get("CreateTextFormat", |out| {
            // SAFETY: both names end with a zero, and null are the system's fonts
            unsafe {
                self.dwrite.create_text_format(face.as_ptr(), null_mut(), weight, 0, 5, size, LOCALE.as_ptr(), out)
            }
        })
    }

    fn layout(
        &self,
        text: &[u16],
        format: &dx::TextFormat,
        Room { w, h }: Room,
    ) -> Result<Com<dx::TextLayout>, Failed> {
        Com::get("CreateTextLayout", |out| {
            // SAFETY: the text is as long as it says
            unsafe { self.dwrite.create_text_layout(text.as_ptr(), text.len() as u32, format, w, h, out) }
        })
    }

    /// Draws a title on `behind`. Windows doesn't begin at the edge of the box but two pixels in, less what the first
    /// letter keeps free at its left, so that every text begins at the same place.
    pub(super) fn draw(&self, title: &TitleBar, room: Room, ink: Color, behind: Color) -> Result<TitleText, Failed> {
        let format = self.format(&title.face, title.weight, title.size)?;
        format.set_word_wrapping(NO_WRAP);
        let Room { w: room, h } = room;
        let room = room.max(0.0);
        let mut natural = room + 1.0;
        let mut origin = 0.0;
        if let Ok(layout) = self.layout(&title.text, &format, Room { w: 100000.0, h }) {
            let mut m = dx::TextMetrics::DEFAULT;
            if layout.get_metrics(&mut m) >= 0 {
                natural = m.w;
            }
        }
        if let Ok(layout) = self.layout(&title.text, &format, Room { w: room, h }) {
            let mut over = dx::RectF::DEFAULT;
            if layout.get_overhang_metrics(&mut over) >= 0 {
                origin = 2.0 + over.l.floor();
            }
        }
        let whole = natural <= room;
        let w = if whole { ((natural.ceil() + origin.max(0.0) + 2.0) as i32).min(room as i32) } else { room as i32 };
        if w <= 0 || title.text.is_empty() {
            return Ok(TitleText { w: 0, pixels: Vec::new(), whole });
        }
        format.set_paragraph_alignment(CENTER);
        if let Ok(sign) =
            Com::get("CreateEllipsisTrimmingSign", |out| self.dwrite.create_ellipsis_trimming_sign(&format, out))
        {
            format.set_trimming(&dx::Trimming::DEFAULT, &sign);
        }
        let area = dx::RectF { l: origin, t: 0.0, r: origin + room, b: h };
        let pixels = self.paint(&format, &title.text, [w, h as i32], &area, ink, behind)?;
        Ok(TitleText { w, pixels, whole })
    }

    fn paint(
        &self,
        format: &dx::TextFormat,
        text: &[u16],
        [w, h]: [i32; 2],
        area: &dx::RectF,
        ink: Color,
        behind: Color,
    ) -> Result<Vec<u8>, Failed> {
        let canvas = Canvas::new(w, h)?;
        let how = dx::RenderTargetProperties::DEFAULT;
        let target = Com::get("CreateDCRenderTarget", |out| self.d2d.create_dc_render_target(&how, out))?;
        // SAFETY: the canvas is this big and outlives the target. The text is as long as it says, and null are no
        // properties and no tags.
        unsafe {
            check(target.bind_dc(canvas.dc, &Box32 { l: 0, t: 0, r: w, b: h }), "BindDC")?;
            let brush = Com::get("CreateSolidColorBrush", |out| target.create_solid_color_brush(&ink, null(), out))?;
            target.begin_draw();
            target.clear(&behind);
            target.set_text_antialias_mode(GRAY);
            target.draw_text(text.as_ptr(), text.len() as u32, format, area, &brush, 0, 0);
            check(target.end_draw(null_mut(), null_mut()), "EndDraw")?;
        }
        Ok(canvas.pixels().to_vec())
    }
}

/// A picture in memory that GDI and Direct2D draw into, BGRA.
struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    /// What the context had before
    before: *mut c_void,
    bits: *const u8,
    len: usize,
}

impl Canvas {
    fn new(w: i32, h: i32) -> Result<Self, Failed> {
        let info = dx::BitmapInfo { w, h: -h, ..dx::BitmapInfo::DEFAULT };
        let mut bits = null_mut();
        // SAFETY: `info` lives until the calls return. What's made is deleted by `drop`, or here when there's no bitmap.
        unsafe {
            let dc = dx::CreateCompatibleDC(null_mut());
            let bitmap = dx::CreateDIBSection(dc, &info, 0, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                dx::DeleteDC(dc);
                return Err(Failed { code: 0x80004005, what: "CreateDIBSection" });
            }
            let before = dx::SelectObject(dc, bitmap);
            Ok(Self { dc, bitmap, before, bits, len: w as usize * h as usize * 4 })
        }
    }

    /// Only after everything was drawn.
    fn pixels(&self) -> &[u8] {
        // SAFETY: the bitmap has this many bytes and lives as long as `self`
        unsafe { std::slice::from_raw_parts(self.bits, self.len) }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: all three are from `new`, and a bitmap can be deleted once it isn't selected
        unsafe {
            dx::SelectObject(self.dc, self.before);
            dx::DeleteObject(self.bitmap);
            dx::DeleteDC(self.dc);
        }
    }
}
