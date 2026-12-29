//! From a glyph to pixels.

use std::ptr;

use oxblood_core::GlyphImage;

use crate::com::{Com, Failed, check};

use super::{
    api::{ColorLayers, ColorRun, Factory, GlyphAnalysis, GlyphBox, GlyphRun, Offset, Rect},
    engine::{Engine, Face},
};

/// `DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC`
const NATURAL_SYMMETRIC: u32 = 5;
/// `DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE`
const GRAYSCALE: u32 = 1;
/// The texture with one byte per pixel. Its name in DirectWrite is about aliased text, but it's for grayscale too.
const ONE_BYTE: u32 = 0;
/// `DWRITE_E_NOCOLOR`
const NO_COLOR: i32 = 0x8898500c_u32 as i32;
/// The palette index of layers in the color of the text
const TEXT_COLOR: u16 = 0xffff;

/// DirectWrite's limit is 524288 pixels for one glyph, and larger ones are empty without an error. This leaves room for
/// boxes that turn out a little larger than the font says.
const MOST_PIXELS: f32 = 510000.0;

struct ColorLayer {
    analysis: Com<GlyphAnalysis>,
    bounds: Rect,
    bgra: [u32; 4],
}

impl Engine {
    pub fn raster(&mut self, font: u32, glyph: u32, px: f32, sub: u32, out: &mut GlyphImage) -> Result<(), Failed> {
        let mut part = 1.0;
        for _ in 0..4 {
            // `out` may be used again from another glyph.
            out.w = 0;
            out.h = 0;
            out.color = false;
            out.pixels.clear();
            out.scale = 1.0 / part;
            let fits = self.raster_part(font, glyph, px * part, sub as f32 * 0.25 * part, out)?;
            if fits >= 1.0 {
                return Ok(());
            }
            part *= fits;
        }
        Ok(())
    }

    /// Draws the glyph, or returns how much smaller it has to be.
    fn raster_part(&mut self, font: u32, glyph: u32, px: f32, x: f32, out: &mut GlyphImage) -> Result<f32, Failed> {
        let face = &self.faces[font as usize];
        // One glyph at the origin
        let (id, advance, offset) = (glyph as u16, 0.0, Offset::default());
        let run = GlyphRun {
            face: &raw const *face.face,
            size: px * face.scale,
            count: 1,
            ids: &id,
            advances: &advance,
            offsets: &offset,
            sideways: 0,
            level: 0,
        };
        if face.color {
            // SAFETY: the face and the one glyph of the run live until the end of this function
            let layers = unsafe { color_layers(&self.factory, &run, x) }?;
            if let Some(layers) = layers {
                return raster_color(&self.factory, face, &layers, &mut self.layer, out);
            }
        }
        // SAFETY: as above
        let analysis = unsafe { analyze_glyph(&self.factory, &run, x, 0.0) }?;
        let r = glyph_bounds(&analysis)?;
        if r.is_empty() {
            // SAFETY: as above
            return unsafe { part_that_fits(face, &run) };
        }
        r.place(out);
        read_coverage(&analysis, r, &mut out.pixels)?;
        Ok(1.0)
    }
}

impl Rect {
    fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// Only for those that aren't empty
    fn size(self) -> (u32, u32) {
        ((self.right - self.left) as u32, (self.bottom - self.top) as u32)
    }

    /// Gives the picture this size and place.
    fn place(self, out: &mut GlyphImage) {
        (out.w, out.h) = self.size();
        out.left = self.left;
        out.top = self.top;
    }

    /// The smallest around both
    fn around(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

/// For a glyph that came out empty: 1 if it is, otherwise how much smaller it has to be.
///
/// # Safety
///
/// The pointers of the run are good, with at least one glyph.
unsafe fn part_that_fits(face: &Face, run: &GlyphRun) -> Result<f32, Failed> {
    let mut b = GlyphBox::default();
    // SAFETY: what the caller promises, and there is room for the one box
    check(unsafe { (*run.face).glyph_boxes(run.ids, 1, &mut b, 0) }, "GetDesignGlyphMetrics")?;
    let unit = run.size / face.em;
    let w = (b.advance as i32 - b.left - b.right) as f32 * unit;
    let h = (b.height as i32 - b.top - b.bottom) as f32 * unit;
    if w <= 0.0 || h <= 0.0 || w * h < MOST_PIXELS {
        return Ok(1.0);
    }
    Ok((MOST_PIXELS / (w * h)).sqrt() * 0.99)
}

/// # Safety
///
/// The pointers of the run are good, with as many glyphs as it says.
unsafe fn analyze_glyph(factory: &Factory, run: &GlyphRun, x: f32, y: f32) -> Result<Com<GlyphAnalysis>, Failed> {
    // SAFETY: what the caller promises, and there needn't be a transform
    Com::get("CreateGlyphRunAnalysis", |out| unsafe {
        factory.analyze_glyph(run, ptr::null(), NATURAL_SYMMETRIC, 0, 0, GRAYSCALE, x, y, out)
    })
}

/// `None` if the glyph has none.
///
/// # Safety
///
/// As for [`analyze_glyph`].
unsafe fn color_layers(factory: &Factory, run: &GlyphRun, x: f32) -> Result<Option<Com<ColorLayers>>, Failed> {
    let mut out = None;
    // SAFETY: what the caller promises, and there needn't be a description or a transform
    let code = unsafe { factory.color_layers(x, 0.0, run, ptr::null(), 0, ptr::null(), 0, &mut out) };
    if code == NO_COLOR {
        return Ok(None);
    }
    check(code, "TranslateColorGlyphRun")?;
    Ok(out)
}

fn glyph_bounds(analysis: &GlyphAnalysis) -> Result<Rect, Failed> {
    let mut r = Rect::default();
    check(analysis.bounds(ONE_BYTE, &mut r), "GetAlphaTextureBounds")?;
    Ok(r)
}

fn read_coverage(analysis: &GlyphAnalysis, r: Rect, out: &mut Vec<u8>) -> Result<(), Failed> {
    let (w, h) = r.size();
    out.clear();
    out.resize(w as usize * h as usize, 0);
    // SAFETY: there is room for as many bytes as it's told
    check(unsafe { analysis.texture(ONE_BYTE, &r, out.as_mut_ptr(), out.len() as u32) }, "CreateAlphaTexture")
}

/// Draws a glyph's color layers over each other. Returns the same as [`Engine::raster_part`].
fn raster_color(
    factory: &Factory,
    face: &Face,
    steps: &ColorLayers,
    coverage: &mut Vec<u8>,
    out: &mut GlyphImage,
) -> Result<f32, Failed> {
    let (layers, fits) = read_layers(factory, face, steps)?;
    if fits >= 1.0 {
        blend_layers(&layers, coverage, out)?;
    }
    Ok(fits)
}

/// The layers from below to above, and how much smaller they have to be for all to fit.
fn read_layers(factory: &Factory, face: &Face, steps: &ColorLayers) -> Result<(Vec<ColorLayer>, f32), Failed> {
    let mut layers = Vec::new();
    let mut fits: f32 = 1.0;
    loop {
        let mut more = 0;
        check(steps.next(&mut more), "MoveNext")?;
        if more == 0 {
            return Ok((layers, fits));
        }
        let mut at = ptr::null();
        check(steps.current(&mut at), "GetCurrentRun")?;
        // SAFETY: it's there until the next `next`, and so is all it points to
        let (c, analysis) = unsafe {
            let c: &ColorRun = &*at;
            (c, analyze_glyph(factory, &c.run, c.x, c.y)?)
        };
        // There is no text color to know here, so such layers are black.
        let bgra = if c.palette == TEXT_COLOR { [0, 0, 0, 255] } else { [c.b, c.g, c.r, c.a].map(byte) };
        let bounds = glyph_bounds(&analysis)?;
        if bounds.is_empty() {
            // SAFETY: as above, and a layer has at least the one glyph
            fits = fits.min(unsafe { part_that_fits(face, &c.run) }?);
        } else {
            layers.push(ColorLayer { analysis, bounds, bgra });
        }
    }
}

fn byte(x: f32) -> u32 {
    (x * 255.0 + 0.5) as u32
}

/// `coverage` is only room to work in.
fn blend_layers(layers: &[ColorLayer], coverage: &mut Vec<u8>, out: &mut GlyphImage) -> Result<(), Failed> {
    out.color = true;
    let Some(whole) = layers.iter().map(|l| l.bounds).reduce(Rect::around) else { return Ok(()) };
    whole.place(out);
    out.pixels.resize(out.w as usize * out.h as usize * 4, 0);
    for l in layers {
        read_coverage(&l.analysis, l.bounds, coverage)?;
        blend_layer(coverage, l, whole, out);
    }
    Ok(())
}

/// `over` with premultiplied colors
fn blend_layer(coverage: &[u8], l: &ColorLayer, whole: Rect, out: &mut GlyphImage) {
    let w = l.bounds.size().0 as usize;
    let left = (l.bounds.left - whole.left) as usize;
    let top = (l.bounds.top - whole.top) as usize;
    let rows = out.pixels.chunks_exact_mut(out.w as usize * 4).skip(top);
    for (row, coverage) in rows.zip(coverage.chunks_exact(w)) {
        for (pixel, coverage) in row[left * 4..].as_chunks_mut::<4>().0.iter_mut().zip(coverage) {
            let a = over_255(u32::from(*coverage) * l.bgra[3]);
            if a == 0 {
                continue;
            }
            for (i, to) in pixel.iter_mut().enumerate() {
                let own = if i == 3 { a } else { over_255(l.bgra[i] * a) };
                *to = (own + over_255(u32::from(*to) * (255 - a))) as u8;
            }
        }
    }
}

/// Divides by 255 and rounds
fn over_255(x: u32) -> u32 {
    (x + 127) / 255
}
