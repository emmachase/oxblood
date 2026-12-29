//! Shapes for boxes that aren't rounded rectangles: `style.outline`, made of [`SdfOp`]s that follow the box's size.

use crate::*;

defaults! {
    /// From `ui.outline`, valid until the end of the frame. 0 is the rounded box.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct OutlineId {
        pub n: u32 = 0,
    }
}

/// An operation in points from the box's top left. To every number in `a` and `b` that of `part` is added, times the
/// box's width where it's the first or third of four and times the height where it's the second or fourth. So
/// `op.a = [-8, 8, 6, 0]`, `part.a = [1, 0, 0, 0]` is a circle of radius 6, 8 points from the top right corner.
#[derive(Clone, Copy, Debug)]
pub struct OutlineOp {
    pub op: SdfOp,
    pub part: SdfOp,
    /// 0, or it's about the node inside with the key before this one in [`Outline::keys`]
    pub child: u32,
    /// That node is next to this one and not inside
    pub beside: bool,
}

impl OutlineOp {
    pub fn new(op: SdfOp, part: SdfOp) -> Self {
        Self { op, part, child: 0, beside: false }
    }
}

options! {
    /// How a blur grows: nothing up to the edge of `from`, then along a smooth step, and from `reach` points away as much as
    /// `blur` or `backdrop` say. With a negative `reach` it grows inside the shape instead.
    /// ```ignore
    /// let near = ui.outline { s => s.beside("picture") { s => s.fill(16.0) } }
    /// ui.block(image: photo, blur: 32.0, blur_by: .{ from: near, reach: 500.0 }, ..)
    /// ```
    /// A bar at the top that what scrolls under it fades into has `s.beyond(.Bottom)` and its height, negative, as the reach.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct BlurBy {
        /// From [`Ui::outline`]. Without one it's the box itself.
        pub from: OutlineId = OutlineId { ..OutlineId::DEFAULT },
        pub reach: f32 = 0.0,
    }
}

defaults! {
    #[derive(Clone, Debug)]
    pub struct Outline {
        pub ops: Vec<OutlineOp> = Vec::new(),
        pub keys: Vec<String> = Vec::new(),
    }
}

impl OutlineOp {
    /// The operation for this box, in points from where 0, 0 is.
    pub fn at(self, boxed: Rect) -> SdfOp {
        todo!()
    }
}

impl Ui {
    /// What an operation is about: `box`, which is all of node `n`, or a node inside or next to it as it's painted now.
    /// Nothing while that one isn't there.
    pub(crate) fn outline_box(&self, n: u32, o: &Outline, op: OutlineOp, boxed: Rect) -> Option<Rect> {
        todo!()
    }
}
