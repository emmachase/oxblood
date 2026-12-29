//! Nodes out of the flow. They come after everything else, in the order they were declared, except that what one is
//! declared in or next to comes before it.

use crate::*;

/// How close to the window's edges a floating node may get.
pub const WINDOW_MARGIN: f32 = 8.0;

/// How a floating node hangs on its anchor. The side is kept while it fits there so it doesn't flicker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedSide {
    pub(crate) id: u64,
    pub(crate) wanted: Place,
    pub(crate) side: Place,
    /// 0 when it's at a point of the window
    pub(crate) anchor: u64,
    pub(crate) align: Align,
}

/// Places a node that isn't in a flow, after those it depends on.
pub(crate) fn place_root(ui: &mut Ui, boxes: &mut Vec<LBox>, flex: &mut Vec<FlexItem>, r: u32) {
    todo!()
}

/// `left`, `top`, `right` and `bottom` are from the edges of the parent, over its padding. In a direction where none is
/// set, `self_align` says where it goes.
pub(crate) fn place_absolute(ui: &mut Ui, boxes: &mut Vec<LBox>, flex: &mut Vec<FlexItem>, r: u32) {
    todo!()
}

/// The same, from the edges of the window.
pub(crate) fn place_window(ui: &mut Ui, boxes: &mut Vec<LBox>, flex: &mut Vec<FlexItem>, r: u32) {
    todo!()
}

/// Where node `n` is in the window, with everything around it scrolled as it is.
pub(crate) fn window_pos(ui: &Ui, boxes: &[LBox], n: u32) -> Vec2 {
    todo!()
}

pub(crate) fn scroll_of(ui: &Ui, boxes: &[LBox], n: u32) -> Vec2 {
    todo!()
}

/// The node of this frame with this id, or [`NIL`].
pub(crate) fn node_of(ui: &Ui, id: u64) -> u32 {
    todo!()
}

/// Next to its anchor: `self_align` lines it up with the anchor's edges, where `.Stretch` makes it at least as wide.
/// `w: .Fill` is as wide as the anchor above and below it, and `h: .Fill` as high beside it. With both `left` and `top`
/// it's next to that point of the window instead, for menus at the pointer. One of them alone moves it along the anchor.
pub(crate) fn place_floating(ui: &mut Ui, boxes: &mut Vec<LBox>, flex: &mut Vec<FlexItem>, r: u32) {
    todo!()
}

/// Where a node that hangs on another is in the window while that one moves: at the edges of it that can be seen now,
/// not at those it will have. `None` when it doesn't hang on anything, or that's gone.
pub(crate) fn hangs_at(ui: &Ui, id: u64, style: &Style) -> Option<Rect> {
    todo!()
}

/// What plays its exit isn't laid out, but goes on hanging where it did.
pub(crate) fn keep_hanging(ui: &mut Ui) {
    todo!()
}

/// A floating node isn't made lower than this to fit beside its anchor.
pub(crate) const MIN_ROOM: f32 = 48.0;
