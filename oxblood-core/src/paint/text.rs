//! Text of a [`Para`] as glyphs from the atlas, with what lies under it and the lines through it.

use crate::*;

/// Glyphs larger than this many pixels don't get a copy for each quarter pixel, which nobody would see
pub(crate) const BIG_GLYPH: f32 = 96.0;

/// and larger than this they are rasterized at this size and drawn larger, so that a few can't fill the atlas.
pub(crate) const HUGE_GLYPH: f32 = 320.0;

/// How a run of glyphs is drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlyphInk {
    /// The size to rasterize, in sixteenths of a pixel
    pub(crate) px16: u32,
    /// How much larger it's drawn than rasterized
    pub(crate) grow: f32,
    pub(crate) quarters: bool,
    pub(crate) color: u32,
    /// All of it can be seen, with this clip
    pub(crate) inside: bool,
    pub(crate) clip: u32,
}

impl GlyphInk {
    pub(crate) fn new(px16: u32, color: u32) -> Self {
        Self { px16, grow: 1.0, quarters: true, color, inside: false, clip: 0 }
    }
}

/// Baselines are on whole pixels at rest and glyphs on quarters. While the scale animates, glyphs come in sizes a
/// quarter octave apart and are drawn a little larger or smaller, so not every frame makes new ones.
pub(crate) fn glyph_ink(s: Spot, size: f32, color: Color) -> GlyphInk {
    todo!()
}

/// Which lines of a text can be seen, and where it is in pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextView {
    pub(crate) origin: Vec2,
    pub(crate) inside: bool,
    pub(crate) clip: u32,
    pub(crate) from: usize,
    pub(crate) to: usize,
}

/// The text of node `n`, with its spans and what's selected. `at` is the text's box, in points.
pub(crate) fn paint_text(ui: &Ui, b: &mut Brush, s: Spot, n: u32, para: &Para, at: Rect) {
    todo!()
}

/// How much of the accent color lies under selected text
pub(crate) const SELECTION_ALPHA: f32 = 0.35;

/// Those of lines `first` to `end` that can be seen, in one color.
pub(crate) fn paint_lines(fonts: &dyn Fonts, b: &mut Brush, s: Spot, para: &Para, at: Rect, first: usize, end: usize) {
    todo!()
}

/// Glyphs of one span next to each other on a line, in points from the left of the text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextPiece {
    pub(crate) span: u32,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) x: f32,
    pub(crate) end: f32,
}
