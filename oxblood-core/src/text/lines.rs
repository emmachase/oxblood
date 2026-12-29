//! Where things are in a wrapped text, for painting and editing. All positions are from the text's top left, which is
//! the node's top left plus its padding.

use crate::*;

/// A glyph with its origin on the baseline.
#[derive(Clone, Copy, Debug)]
pub struct PlacedGlyph {
    /// For [`Fonts::raster`]
    pub font: u32,
    pub id: u32,
    /// In points
    pub size: f32,
    pub x: f32,
    pub y: f32,
    pub advance: f32,
    /// The byte its cluster starts at
    pub cluster: u32,
}

/// Where a caret is drawn.
#[derive(Clone, Copy, Debug)]
pub struct CaretPos {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub line: u32,
}

/// A place between two characters. Where a line was broken without a space, one offset is both the end of a line and
/// the start of the next: `upstream` means the end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSpot {
    pub at: u32,
    pub upstream: bool,
}

impl TextSpot {
    pub fn new(at: u32) -> Self {
        Self { at, upstream: false }
    }
}

/// A grapheme on its line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextCell {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) x: f32,
    pub(crate) w: f32,
    pub(crate) rtl: bool,
}

/// The part of a run that's on a line. Its glyphs are the wrong way around when `flip`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LinePart {
    pub(crate) run: u32,
    pub(crate) first: u32,
    pub(crate) last: u32,
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) level: u8,
    pub(crate) flip: bool,
}

impl LinePart {
    pub(crate) fn new(run: u32, first: u32, last: u32, from: u32, to: u32, level: u8) -> Self {
        Self { run, first, last, from, to, level, flip: false }
    }
}

impl Para {
    /// Adds the glyphs of a line to `out` from left to right.
    pub fn glyphs(&self, line: usize, out: &mut Vec<PlacedGlyph>) {
        todo!()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct GlyphLook {
    pub(crate) font: u32,
    pub(crate) size: f32,
    pub(crate) cluster: u32,
}

impl GlyphLook {
    pub(crate) fn new(font: u32, size: f32) -> Self {
        Self { font, size, cluster: NIL }
    }
}

impl Para {
    /// The line `spot` is on.
    pub fn line_of(&self, spot: TextSpot) -> usize {
        todo!()
    }

    /// Where the caret is at `spot`. Inside a grapheme it's before it, inside cut off text at the end.
    pub fn caret(&self, spot: TextSpot) -> CaretPos {
        todo!()
    }

    /// The line at height `y`, the first or last when it's outside.
    pub fn line_at(&self, y: f32) -> usize {
        todo!()
    }

    /// The place between characters that's nearest to a point.
    pub fn hit(&self, at: Vec2) -> TextSpot {
        todo!()
    }

    /// The same on a certain line, to move a caret up and down.
    pub fn hit_line(&self, line: usize, x: f32) -> TextSpot {
        todo!()
    }

    /// Where the character at `x` in a line starts.
    pub(crate) fn char_under(&self, line: usize, x: f32) -> Option<usize> {
        todo!()
    }

    /// Adds rectangles as high as their lines that cover bytes `from` to `to`, for a selection. A newline is a narrow one,
    /// also after the last line when `to` is past the end.
    pub fn rects(&self, from: u32, to: u32, out: &mut Vec<Rect>) {
        todo!()
    }
}
