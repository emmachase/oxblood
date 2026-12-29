//! Columns, rows and stacks, and what grids share with them, for one direction at a time: `a` is 0 for x and 1 for y.

use crate::*;

/// Something that gets a part of a line: a child, or a column or row of a grid.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FlexItem {
    pub(crate) node: u32,
    /// What it wants, and what's left of it when there's too little room
    pub(crate) basis: f32,
    pub(crate) low: f32,
    pub(crate) max: f32,
    /// Its share of the space that's left, 0 for none
    pub(crate) weight: f32,
    pub(crate) size: f32,
    pub(crate) done: bool,
    pub(crate) at: f32,
    /// How far below the top of a row its texts stand
    pub(crate) base: f32,
    /// Gets larger for a cell that needs more
    pub(crate) grows: bool,
}

impl FlexItem {
    pub(crate) fn new(node: u32, basis: f32, low: f32, max: f32, weight: f32) -> Self {
        Self { node, basis, low, max, weight, size: 0.0, done: false, at: 0.0, base: 0.0, grows: false }
    }
}

impl LBox {
    pub(crate) fn limit(&self, a: usize, size: f32) -> f32 {
        todo!()
    }
}

impl Len {
    /// The share of the space that's left which a child wants.
    #[inline]
    pub(crate) fn weight(self) -> f32 {
        todo!()
    }

    #[inline]
    pub(crate) fn is_share(self) -> bool {
        todo!()
    }
}

/// Works out `low` and `fit` of nodes `from` to `to` that are in `layer`, or in any when that's [`NIL`].
/// With `bases` also where the first line of text is.
pub(crate) fn measure(
    boxes: &mut Vec<LBox>,
    flex: &mut Vec<FlexItem>,
    work: &mut GridWork,
    a: usize,
    from: usize,
    to: usize,
    layer: u32,
    bases: bool,
) {
    todo!()
}

/// The first of these siblings that says its line is the one that counts.
pub(crate) fn leading(boxes: &[LBox], first: u32) -> u32 {
    todo!()
}

impl LBox {
    /// How narrow a child gets when it isn't next to others.
    #[inline]
    pub(crate) fn low_across(&self, a: usize) -> f32 {
        todo!()
    }
}

/// Gives the children of node `i` their size and place, now that it has its own.
pub(crate) fn arrange_inside(boxes: &mut Vec<LBox>, flex: &mut Vec<FlexItem>, work: &mut GridWork, a: usize, i: u32) {
    todo!()
}

impl LBox {
    /// From its top to the line it stands on.
    #[inline]
    pub(crate) fn stands(&self) -> f32 {
        todo!()
    }

    /// Sizes a child across the flow and places it in `room` from `start` on. `inner` is what a [`Len::Part`] is of.
    pub(crate) fn put(&mut self, a: usize, start: f32, room: f32, inner: f32, align: Align, stretches: bool) {
        todo!()
    }
}

/// Sizes the items for `room` and returns how much they take.
///
/// Those with a weight share what the others leave. Whoever ends up under its smallest or over its largest size gets
/// just that, and the rest is shared again among the others. If it's too little even so, the others shrink in
/// proportion to what they can give, so all of them reach their smallest size at the same time.
pub(crate) fn distribute(items: &mut Vec<FlexItem>, room: f32, shrinks: bool) -> f32 {
    todo!()
}
