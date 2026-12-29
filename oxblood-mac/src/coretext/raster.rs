//! From a glyph to pixels.

use std::{
    ptr::{null, null_mut},
    slice,
};

use oxblood_core::GlyphImage;

use super::{
    FontsError,
    api::{
        CGBitmapContextCreate, CGBitmapContextGetBytesPerRow, CGBitmapContextGetData, CGColorSpaceCreateWithName,
        CGContextClearRect, CGContextScaleCTM, CGContextSetAllowsFontSmoothing,
        CGContextSetAllowsFontSubpixelPositioning, CGContextSetAllowsFontSubpixelQuantization,
        CGContextSetShouldAntialias, CGContextSetShouldSmoothFonts, CGContextSetShouldSubpixelPositionFonts,
        CGContextSetShouldSubpixelQuantizeFonts, CGContextTranslateCTM, CTFontCreateCopyWithAttributes,
        CTFontDrawGlyphs, CTFontGetBoundingRectsForGlyphs, kCGColorSpaceSRGB, ref_of,
    },
    engine::{Engine, Sized},
    picture::{PixelArea, drop_black, pixel_area, trim},
};
use crate::geometry::{Bounds, Pair};
use crate::objc::Cf;

/// The glyph Core Text puts where nothing is to be seen
const NO_GLYPH: u16 = 0xffff;

// CGImageAlphaInfo and CGBitmapInfo
const ALPHA_ONLY: u32 = 7;
/// Alpha first and premultiplied, in numbers with the lowest byte first: blue, green, red, alpha
const BGRA: u32 = 0x2002;

/// Larger glyphs come as a smaller picture. Core Graphics could do more, but nobody has room for it.
const MOST_PIXELS: f32 = 4000000.0;

impl Engine {
    pub fn raster(&mut self, font: u32, glyph: u32, px: f32, sub: u32, out: &mut GlyphImage) -> Result<(), FontsError> {
        // `out` may be used again from another glyph
        out.w = 0;
        out.h = 0;
        out.color = false;
        out.scale = 1.0;
        out.pixels.clear();
        let Some(id) = u16::try_from(glyph).ok().filter(|id| *id != NO_GLYPH && px > 0.0) else { return Ok(()) };
        let Some(face) = self.faces.get(font as usize) else {
            return Err(FontsError::new(format!("There's no font {font}")));
        };
        let (lean, color) = (face.lean, face.color);
        let (font, mut zoom) = self.font_for(font, px)?;
        // SAFETY: it's a font, there's one glyph, and nobody wants the box of each
        let bounds = unsafe { CTFontGetBoundingRectsForGlyphs(font.as_ptr(), 0, &id, null_mut(), 1) };
        let mut x = f64::from(sub & 3) * 0.25;
        let mut area = pixel_area(bounds, zoom, x, lean);
        let pixels = area.w as f32 * area.h as f32;
        if pixels == 0.0 {
            return Ok(());
        }
        if pixels > MOST_PIXELS {
            let part = (MOST_PIXELS / pixels).sqrt();
            out.scale = 1.0 / part;
            zoom *= f64::from(part);
            x *= f64::from(part);
            area = pixel_area(bounds, zoom, x, lean);
        }
        draw(font, id, zoom, x, area, color, out)?;
        trim(out);
        drop_black(out);
        Ok(())
    }

    /// The font to draw with, and how much larger it has to be drawn. A new one for the size lets fonts made of pictures
    /// choose the right one, but where shapes depend on the size they have to stay those the text was shaped with.
    fn font_for(&mut self, face: u32, px: f32) -> Result<(&Cf, f64), FontsError> {
        let f = &self.faces[face as usize];
        if f.optical {
            return Ok((&f.font, f64::from(px) / f.size));
        }
        if !self.sized.as_ref().is_some_and(|s| s.face == face && s.px == px) {
            // SAFETY: it's a font, and the copy is ours
            let font = unsafe { CTFontCreateCopyWithAttributes(f.font.as_ptr(), px.into(), null(), null()) }
                .ok_or_else(|| FontsError::new("CTFontCreateCopyWithAttributes"))?;
            self.sized = Some(Sized { font, face, px });
        }
        let sized = self.sized.as_ref().expect("made if it wasn't there");
        Ok((&sized.font, 1.0))
    }
}

fn draw(
    font: &Cf,
    id: u16,
    zoom: f64,
    x: f64,
    a: PixelArea,
    color: bool,
    out: &mut GlyphImage,
) -> Result<(), FontsError> {
    let (w, h) = (a.w as usize, a.h as usize);
    let row = w * if color { 4 } else { 1 };
    // SAFETY: the name is a string that always exists. The context keeps the space, makes its own memory, and is ours.
    let context = unsafe {
        let space = if color { CGColorSpaceCreateWithName(kCGColorSpaceSRGB) } else { None };
        CGBitmapContextCreate(null_mut(), w, h, 8, row, ref_of(&space), if color { BGRA } else { ALPHA_ONLY })
    };
    let context = context.ok_or_else(|| FontsError::new(format!("CGBitmapContextCreate for {} x {}", a.w, a.h)))?;
    let c = context.as_ptr();
    // SAFETY: `c` is a context until the end of this function and `font` a font. The context has `h` rows of `row` bytes,
    // which is checked, and nothing draws into them while they are copied.
    unsafe {
        CGContextClearRect(c, Bounds { x: 0.0, y: 0.0, w: a.w.into(), h: a.h.into() });
        CGContextSetShouldAntialias(c, true);
        // Smoothing makes letters bolder, which is for the renderer to do
        CGContextSetAllowsFontSmoothing(c, false);
        CGContextSetShouldSmoothFonts(c, false);
        // Quarters of a pixel stay quarters
        CGContextSetAllowsFontSubpixelPositioning(c, true);
        CGContextSetShouldSubpixelPositionFonts(c, true);
        CGContextSetAllowsFontSubpixelQuantization(c, false);
        CGContextSetShouldSubpixelQuantizeFonts(c, false);
        // The origin of a context is its lower left corner
        CGContextTranslateCTM(c, x - f64::from(a.left), f64::from(a.h) + f64::from(a.top));
        CGContextScaleCTM(c, zoom, zoom);
        CTFontDrawGlyphs(font.as_ptr(), &id, &Pair::default(), 1, c);
        let from = CGBitmapContextGetData(c).cast::<u8>().cast_const();
        if from.is_null() || CGBitmapContextGetBytesPerRow(c) != row {
            return Err(FontsError::new("CGBitmapContextGetData"));
        }
        out.pixels.extend_from_slice(slice::from_raw_parts(from, row * h));
    }
    out.w = a.w;
    out.h = a.h;
    out.left = a.left;
    out.top = a.top;
    out.color = color;
    Ok(())
}
