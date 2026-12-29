//! Shapes made of distances, which can melt into each other and cut each other: [`Painter::sdf`] for drawings and
//! [`Ui::outline`] for boxes that aren't rounded rectangles.

use crate::*;

/// How a shape is joined to the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdfHow {
    Union,
    Subtract,
    Intersect,
    Exclude,
}

options! {
    #[derive(Clone, Copy, Debug)]
    pub struct SdfJoin {
        pub how: SdfHow = SdfHow::Union,
        /// How far the two melt into each other, in points
        pub smooth: f32 = 0.0,
        /// Rounds the shape by growing it this much
        pub round: f32 = 0.0,
        /// For boxes, instead of the radius
        pub corners: Option<Corners> = None,
    }
}

/// A place in a box that points can be measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

pub(crate) const SDF_CIRCLE: f32 = 0.0;

pub(crate) const SDF_BOX: f32 = 1.0;

pub(crate) const SDF_LINE: f32 = 2.0;

pub(crate) const SDF_ELLIPSE: f32 = 3.0;

pub(crate) const SDF_STAR: f32 = 4.0;

pub(crate) const SDF_TRIANGLE: f32 = 5.0;

pub(crate) const SDF_ARC: f32 = 6.0;

defaults! {
    /// Collects shapes, in points. `s.circle(..)` adds one. `s.join_circle(.., smooth: 8.0)` is the same and reads better for
    /// what melts into the rest, `s.cut_circle(..)` takes it away, and `how:` has the other ways to join.
    ///
    /// Points are from the top left of the box, or from elsewhere inside [`Sdf::from`]. [`Sdf::fill`] and [`Sdf::oval`] follow
    /// the size of the box.
    #[derive(Clone, Debug)]
    pub struct Sdf {
        pub(crate) ops: Vec<OutlineOp> = Vec::new(),
        pub(crate) keys: Vec<String> = Vec::new(),
        /// Added to points, as a part of the box
        pub(crate) origin: Vec2 = Vec2::DEFAULT,
        /// The node that shapes are about, see [`Sdf::child`] and [`Sdf::beside`]
        pub(crate) child: u32 = 0,
        pub(crate) beside: bool = false,
    }
}

impl Ui {
    /// Makes a shape for `outline:` in a style, for this frame. It follows the size of the box it's used for:
    /// ```ignore
    /// let ticket = ui.outline { s =>
    ///     s.fill(8.0)
    ///     s.from(.Left) { s => s.cut_circle(vec2(0.0, 0.0), 6.0) }
    ///     s.from(.Right) { s => s.cut_circle(vec2(0.0, 0.0), 6.0) }
    /// }
    /// ui.row(outline: ticket, bg: t.panel) { ui => .. }
    /// ```
    pub fn outline(&mut self, body: impl FnOnce(&mut Sdf)) -> OutlineId {
        todo!()
    }
}

impl Sdf {
    /// Points in the body are from this place of the box: `s.from(.TopRight) { s => s.circle(vec2(-8.0, 8.0), 6.0) }`
    pub fn from(&mut self, place: From, body: impl FnOnce(&mut Sdf)) {
        todo!()
    }

    /// The same for any place, 0 to 1 across and down.
    pub fn from_part(&mut self, part: Vec2, body: impl FnOnce(&mut Sdf)) {
        todo!()
    }

    /// Shapes in the body are about the node with this key right inside of the box, wherever layout and motion have it, and
    /// not about the box. For an avatar with room for the dot on it:
    /// ```ignore
    /// let cut = ui.outline { s =>
    ///     s.oval(.{})
    ///     s.child("dot") { s => s.cut_oval(sp.edges(-3.0)) }
    /// }
    /// ```
    /// They're left out while it isn't there. Only for boxes, a drawing has nothing inside.
    pub fn child(&mut self, key: &str, body: impl FnOnce(&mut Sdf)) {
        todo!()
    }

    /// The same about the node with this key that has the same parent as the box.
    pub fn beside(&mut self, key: &str, body: impl FnOnce(&mut Sdf)) {
        todo!()
    }

    /// The whole box with round corners.
    pub fn fill(&mut self, radius: f32, join: SdfJoin) {
        todo!()
    }

    /// A box that keeps these distances from the sides, whatever the size.
    pub fn fill_inside(&mut self, sides: Edges, radius: f32, join: SdfJoin) {
        todo!()
    }

    /// Everything beyond a side of the box, or beyond a line this far outside of it. For cutting, and for a blur that grows
    /// in one direction, see [`BlurBy`].
    pub fn beyond(&mut self, side: Edge, by: f32, join: SdfJoin) {
        todo!()
    }
}

/// Farther than any window
pub(crate) const FAR: f32 = 32768.0;

impl Sdf {
    /// The ellipse that touches all sides, or keeps these distances from them.
    pub fn oval(&mut self, sides: Edges, join: SdfJoin) {
        todo!()
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, join: SdfJoin) {
        todo!()
    }

    pub fn rounded_box(&mut self, r: Rect, radius: f32, join: SdfJoin) {
        todo!()
    }

    /// A line with round ends.
    pub fn line(&mut self, from: Vec2, to: Vec2, width: f32, join: SdfJoin) {
        todo!()
    }

    pub fn ellipse(&mut self, center: Vec2, radii: Vec2, join: SdfJoin) {
        todo!()
    }

    /// A part of a circle as a line with round ends. `start` and `sweep` are in turns, clockwise from the right, as in
    /// [`Painter::arc`]. A gradient goes over the whole circle, so it stays where it is when the sweep changes.
    pub fn arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, width: f32, join: SdfJoin) {
        todo!()
    }

    /// `turn` is in turns, clockwise. 0 has a point on the right, -0.25 one at the top.
    pub fn star(&mut self, center: Vec2, outer: f32, inner: f32, points: u32, turn: f32, join: SdfJoin) {
        todo!()
    }

    pub fn triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, join: SdfJoin) {
        todo!()
    }

    pub fn join_circle(&mut self, center: Vec2, radius: f32, join: SdfJoin) {
        todo!()
    }

    pub fn join_box(&mut self, r: Rect, radius: f32, join: SdfJoin) {
        todo!()
    }

    pub fn join_line(&mut self, from: Vec2, to: Vec2, width: f32, join: SdfJoin) {
        todo!()
    }

    pub fn join_ellipse(&mut self, center: Vec2, radii: Vec2, join: SdfJoin) {
        todo!()
    }

    pub fn join_arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, width: f32, join: SdfJoin) {
        todo!()
    }

    pub fn join_triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, join: SdfJoin) {
        todo!()
    }

    /// Takes away all of the box, or of the node in [`Sdf::child`]. `round: 3.0` leaves a gap of 3 around it.
    pub fn cut_fill(&mut self, radius: f32, join: SdfJoin) {
        todo!()
    }

    pub fn cut_oval(&mut self, sides: Edges, join: SdfJoin) {
        todo!()
    }

    pub fn cut_circle(&mut self, center: Vec2, radius: f32, join: SdfJoin) {
        todo!()
    }

    pub fn cut_box(&mut self, r: Rect, radius: f32, join: SdfJoin) {
        todo!()
    }

    pub fn cut_line(&mut self, from: Vec2, to: Vec2, width: f32, join: SdfJoin) {
        todo!()
    }

    pub fn cut_ellipse(&mut self, center: Vec2, radii: Vec2, join: SdfJoin) {
        todo!()
    }

    pub fn cut_arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, width: f32, join: SdfJoin) {
        todo!()
    }

    pub fn cut_triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, join: SdfJoin) {
        todo!()
    }
}

pub(crate) fn around(c: Vec2, rx: f32, ry: f32) -> Rect {
    todo!()
}

/// The rectangle with these two corners, which may be flat.
pub(crate) fn span_of(a: Vec2, b: Vec2) -> Rect {
    todo!()
}

/// How far these can swell beyond the shapes they're made of, where they melt together. All of them can, not only the one
/// that joins: a circle around a smaller one grows too. The most is where each is as far as those before, and many in one
/// place never get beyond the smoothness itself.
pub(crate) fn sdf_swell(ops: &[OutlineOp]) -> f32 {
    todo!()
}

/// What an operation can add to a shape that swells by `swell`, nothing when it only takes away.
pub(crate) fn sdf_reach(op: SdfOp, swell: f32) -> Rect {
    todo!()
}

impl Brush {
    /// Writes an operation, given in points, in pixels.
    pub(crate) fn put_sdf_op(&mut self, op: SdfOp, s: Spot) {
        todo!()
    }
}

/// An outline at its place, in pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedOutline {
    pub(crate) first: u32,
    pub(crate) count: u32,
    pub(crate) reach: Rect,
}

impl Brush {
    /// Writes the operations for the box `r` of node `n`, in pixels. Shadow, fill and clip all use them.
    pub(crate) fn place_outline(&mut self, ui: &Ui, n: u32, s: Spot, outline: &Outline, r: Rect) -> PlacedOutline {
        todo!()
    }

    /// Writes how the blur of the box `r` of node `n` grows, for [`Step`]s. 0 when it's the same everywhere.
    pub(crate) fn growth(&mut self, ui: &Ui, n: u32, s: Spot, r: Rect, radii: Corners) -> u32 {
        todo!()
    }

    /// Cuts everything after this to the outline, `inside` pixels in from its edge.
    pub(crate) fn clip_to_outline(&mut self, s: Spot, o: PlacedOutline, inside: f32) -> Spot {
        todo!()
    }
}
