//! Puts carets where they belong once their text is laid out, so that a caret is never a frame behind what was typed.

use crate::*;

/// What a field wants from the layout, of this pass only.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EditPin {
    /// The pass it was made in
    pub(crate) frame: u64,
    /// The nodes of the field, of what scrolls in it, of the text with the caret and of the caret, [`NIL`] for none
    pub(crate) field: u32,
    pub(crate) area: u32,
    pub(crate) text: u32,
    pub(crate) caret: u32,
    pub(crate) spot: TextSpot,
    /// Scroll so that the caret can be seen
    pub(crate) reveal: bool,
    /// Text is typed here, so the input method has to know the place
    pub(crate) types: bool,
    /// Something was declared from an older layout, so it has to be declared again
    pub(crate) stale: bool,
    /// For long texts: a node that should stay where it was seen, and where that was in the area
    pub(crate) anchor: u32,
    pub(crate) anchor_y: f32,
    /// Only this part of the area has text in it, from top to bottom
    pub(crate) from: f32,
    pub(crate) to: f32,
}

impl EditPin {
    pub(crate) fn new(frame: u64, field: u32, area: u32) -> Self {
        Self {
            frame,
            field,
            area,
            text: NIL,
            caret: NIL,
            spot: TextSpot { at: 0, ..TextSpot { at: 0, upstream: false } },
            reveal: false,
            types: false,
            stale: false,
            anchor: NIL,
            anchor_y: 0.0,
            from: 0.0,
            to: f32::INFINITY,
        }
    }
}

pub const CARET_W: f32 = 1.5;

/// After layout and before motion.
pub(crate) fn settle_edits(ui: &mut Ui) {
    todo!()
}
