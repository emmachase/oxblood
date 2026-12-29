//! The only thing the tree needs from the platform while it lays out: shaped text. Breaking lines, aligning, carets
//! and caching happen in the core, so text behaves the same everywhere and wrapping again needs no shaping.

use crate::*;

options! {
    /// Everything that changes which glyphs come out.
    #[derive(Clone, Debug)]
    pub struct TextSpec {
        /// A family, empty for the system's
        pub font: Str = Str::EMPTY,
        pub size: f32 = 14.0,
        /// 100 to 900
        pub weight: u32 = 400,
        pub italic: bool = false,
        /// As in [`Style::features`]
        pub features: Str = Str::EMPTY,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub id: u32,
    /// How far to move the pen, in points
    pub advance: f32,
    /// From the pen to the glyph's origin
    pub dx: f32,
    pub dy: f32,
    /// The byte its cluster starts at. Glyphs of a run are in visual order.
    pub cluster: u32,
}

impl Glyph {
    pub fn new(id: u32, advance: f32, cluster: u32) -> Self {
        Self { id, advance, dx: 0.0, dy: 0.0, cluster }
    }
}

/// Glyphs of one font and direction.
#[derive(Clone, Copy, Debug)]
pub struct TextRun {
    /// Made up by the [`Fonts`] layer, passed back to [`Fonts::raster`]
    pub font: u32,
    /// Range in [`Shaped::glyphs`]
    pub first: u32,
    pub count: u32,
    /// Range of bytes
    pub start: u32,
    pub end: u32,
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    /// The bidi level, odd is right to left
    pub level: u8,
}

impl TextRun {
    pub fn new(
        font: u32,
        first: u32,
        count: u32,
        start: u32,
        end: u32,
        ascent: f32,
        descent: f32,
        line_gap: f32,
    ) -> Self {
        Self { font, first, count, start, end, ascent, descent, line_gap, level: 0 }
    }
}

defaults! {
    /// Text as one endless line, runs in logical order.
    #[derive(Clone, Debug)]
    pub struct Shaped {
        pub glyphs: Vec<Glyph> = Vec::new(),
        pub runs: Vec<TextRun> = Vec::new(),
        /// Nobody has the family that was asked for, so this is in the system's font. The lint tells.
        pub missing: bool = false,
    }
}

defaults! {
    /// One rasterized glyph.
    #[derive(Clone, Debug)]
    pub struct GlyphImage {
        pub w: u32 = 0,
        pub h: u32 = 0,
        /// From the origin on the baseline to the top left pixel, y down
        pub left: i32 = 0,
        pub top: i32 = 0,
        /// `pixels` is premultiplied BGRA, otherwise one byte of coverage per pixel
        pub color: bool = false,
        pub pixels: Vec<u8> = Vec::new(),
        /// More than 1 when the glyph is too large for the system: then this is a smaller picture of it, and `w`, `h`, `left`
        /// and `top` have to be multiplied by this when it's drawn.
        pub scale: f32 = 1.0,
    }
}

/// Shapes and rasterizes text for one platform. Implementations keep what they load behind a `RefCell`.
pub trait Fonts {
    /// `text` has no line breaks in it. Fills `out`, which is empty.
    fn shape(&self, text: &str, spec: &TextSpec, out: &mut Shaped);

    /// `px` is the size in pixels, `sub` the horizontal position in quarters of a pixel.
    fn raster(&self, font: u32, glyph: u32, px: f32, sub: u32, out: &mut GlyphImage);

    /// Makes the fonts in a TTF, OTF or TTC file usable for this program only, together with those of other files, so a
    /// family can come as one file for each weight. Returns the names for [`Style::font`], see [`font_families`], or none
    /// when the file can't be read. Call it before the first frame.
    fn add(&self, file: &[u8]) -> Vec<String>;
}

/// Every character is a box 0.6 em wide, for tests that shouldn't depend on installed fonts.
#[derive(Clone, Copy, Debug, Default)]
pub struct MonoFonts;

impl Fonts for MonoFonts {
    fn shape(&self, text: &str, spec: &TextSpec, out: &mut Shaped) {
        out.glyphs.extend(text.char_indices().map(|(at, c)| Glyph {
            id: c.into(),
            advance: spec.size * 0.6,
            dx: 0.0,
            dy: 0.0,
            cluster: at as u32,
        }));
        out.runs.push(TextRun {
            font: 0,
            first: 0,
            count: out.glyphs.len() as u32,
            start: 0,
            end: text.len() as u32,
            ascent: spec.size * 0.8,
            descent: spec.size * 0.2,
            line_gap: spec.size * 0.2,
            level: 0,
        });
    }

    fn raster(&self, _font: u32, glyph: u32, px: f32, _sub: u32, out: &mut GlyphImage) {
        if glyph == u32::from(' ') {
            return;
        }
        out.w = (px * 0.5) as u32;
        out.h = (px * 0.7) as u32;
        out.top = -(out.h as i32);
        out.pixels.resize((out.w * out.h) as usize, 255);
    }

    fn add(&self, _file: &[u8]) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests;
