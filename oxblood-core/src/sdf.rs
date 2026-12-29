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

impl SdfJoin {
    fn cutting(self) -> SdfJoin {
        SdfJoin { how: SdfHow::Subtract, ..self }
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

/// Farther than any window
pub(crate) const FAR: f32 = 32768.0;

defaults! {
    /// Collects shapes, in points. `s.circle(..)` adds one. `s.join_circle(.., SdfJoin::DEFAULT.smooth(8.0))` is the same and
    /// reads better for what melts into the rest, `s.cut_circle(..)` takes it away, and [`SdfJoin::how`] has the other ways
    /// to join.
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
    /// Makes a shape for [`Style::outline`], for this frame. It follows the size of the box it's used for:
    /// ```ignore
    /// let ticket = ui.outline(|s| {
    ///     s.fill(8.0, SdfJoin::DEFAULT);
    ///     s.from(From::Left, |s| s.cut_circle(vec2(0.0, 0.0), 6.0, SdfJoin::DEFAULT));
    ///     s.from(From::Right, |s| s.cut_circle(vec2(0.0, 0.0), 6.0, SdfJoin::DEFAULT));
    /// });
    /// ui.row(style().outline(ticket).bg(t.panel), |ui| ..);
    /// ```
    pub fn outline(&mut self, body: impl FnOnce(&mut Sdf)) -> OutlineId {
        let mut s = Sdf::DEFAULT;
        body(&mut s);
        self.outlines.push(Outline { ops: s.ops, keys: s.keys });
        OutlineId { n: self.outlines.len() as u32 }
    }
}

impl Sdf {
    /// Points in the body are from this place of the box:
    /// `s.from(From::TopRight, |s| s.circle(vec2(-8.0, 8.0), 6.0, SdfJoin::DEFAULT))`
    pub fn from(&mut self, place: From, body: impl FnOnce(&mut Sdf)) {
        let part = match place {
            From::TopLeft => vec2(0.0, 0.0),
            From::Top => vec2(0.5, 0.0),
            From::TopRight => vec2(1.0, 0.0),
            From::Left => vec2(0.0, 0.5),
            From::Center => vec2(0.5, 0.5),
            From::Right => vec2(1.0, 0.5),
            From::BottomLeft => vec2(0.0, 1.0),
            From::Bottom => vec2(0.5, 1.0),
            From::BottomRight => vec2(1.0, 1.0),
        };
        self.from_part(part, body);
    }

    /// The same for any place, 0 to 1 across and down.
    pub fn from_part(&mut self, part: Vec2, body: impl FnOnce(&mut Sdf)) {
        let before = std::mem::replace(&mut self.origin, part);
        body(self);
        self.origin = before;
    }

    /// Shapes in the body are about the node with this key right inside of the box, wherever layout and motion have it, and
    /// not about the box. For an avatar with room for the dot on it:
    /// ```ignore
    /// let cut = ui.outline(|s| {
    ///     s.oval(Edges::DEFAULT, SdfJoin::DEFAULT);
    ///     s.child("dot", |s| s.cut_oval(edges(-3.0), SdfJoin::DEFAULT));
    /// });
    /// ```
    /// They're left out while it isn't there. Only for boxes, a drawing has nothing inside.
    pub fn child(&mut self, key: &str, body: impl FnOnce(&mut Sdf)) {
        self.about(key, false, body);
    }

    /// The same about the node with this key that has the same parent as the box.
    pub fn beside(&mut self, key: &str, body: impl FnOnce(&mut Sdf)) {
        self.about(key, true, body);
    }

    fn about(&mut self, key: &str, beside: bool, body: impl FnOnce(&mut Sdf)) {
        let before = (self.child, self.beside);
        self.keys.push(key.to_owned());
        self.child = self.keys.len() as u32;
        self.beside = beside;
        body(self);
        (self.child, self.beside) = before;
    }

    /// The whole box with round corners.
    pub fn fill(&mut self, radius: f32, join: SdfJoin) {
        self.fill_inside(Edges::DEFAULT, radius, join);
    }

    /// A box that keeps these distances from the sides, whatever the size.
    pub fn fill_inside(&mut self, sides: Edges, radius: f32, join: SdfJoin) {
        self.add_parts(SDF_BOX, join, inside_of(sides), radii_of(radius, join), [0.5; 4]);
    }

    /// Everything beyond a side of the box, or beyond a line this far outside of it. For cutting, and for a blur that grows
    /// in one direction, see [`BlurBy`].
    pub fn beyond(&mut self, side: Edge, by: f32, join: SdfJoin) {
        let far = FAR * 0.5 + by;
        let (a, part) = match side {
            Edge::Left => ([0.0 - far, 0.0, FAR * 0.5, FAR * 0.5], [0.0, 0.5, 0.0, 0.5]),
            Edge::Right => ([far, 0.0, FAR * 0.5, FAR * 0.5], [1.0, 0.5, 0.0, 0.5]),
            Edge::Top => ([0.0, 0.0 - far, FAR * 0.5, FAR * 0.5], [0.5, 0.0, 0.5, 0.0]),
            Edge::Bottom => ([0.0, far, FAR * 0.5, FAR * 0.5], [0.5, 1.0, 0.5, 0.0]),
        };
        self.add_parts(SDF_BOX, join, a, [0.0; 4], part);
    }

    /// The ellipse that touches all sides, or keeps these distances from them.
    pub fn oval(&mut self, sides: Edges, join: SdfJoin) {
        self.add_parts(SDF_ELLIPSE, join, inside_of(sides), [0.0; 4], [0.5; 4]);
    }

    fn add_parts(&mut self, shape: f32, j: SdfJoin, a: [f32; 4], b: [f32; 4], part_a: [f32; 4]) {
        let how = match j.how {
            SdfHow::Union => 0.0,
            SdfHow::Subtract => 1.0,
            SdfHow::Intersect => 2.0,
            SdfHow::Exclude => 3.0,
        };
        let part_b = if shape == SDF_TRIANGLE { [self.origin.x, self.origin.y, 0.0, 0.0] } else { [0.0; 4] };
        self.ops.push(OutlineOp {
            op: SdfOp { head: [shape, how, j.smooth, j.round], a, b },
            part: SdfOp { head: [0.0; 4], a: part_a, b: part_b },
            child: self.child,
            beside: self.beside,
        });
    }

    /// A shape with a point in the first half of `a`, and in the second one too when `two`.
    fn add(&mut self, shape: f32, j: SdfJoin, a: [f32; 4], b: [f32; 4], two: bool) {
        let o = self.origin;
        let second = if two { o } else { Vec2::DEFAULT };
        self.add_parts(shape, j, a, b, [o.x, o.y, second.x, second.y]);
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, join: SdfJoin) {
        self.add(SDF_CIRCLE, join, [center.x, center.y, radius, 0.0], [0.0; 4], false);
    }

    pub fn rounded_box(&mut self, r: Rect, radius: f32, join: SdfJoin) {
        let c = r.center();
        self.add(SDF_BOX, join, [c.x, c.y, r.w * 0.5, r.h * 0.5], radii_of(radius, join), false);
    }

    /// A line with round ends.
    pub fn line(&mut self, from: Vec2, to: Vec2, width: f32, join: SdfJoin) {
        self.add(SDF_LINE, join, [from.x, from.y, to.x, to.y], [width * 0.5, 0.0, 0.0, 0.0], true);
    }

    pub fn ellipse(&mut self, center: Vec2, radii: Vec2, join: SdfJoin) {
        self.add(SDF_ELLIPSE, join, [center.x, center.y, radii.x, radii.y], [0.0; 4], false);
    }

    /// A part of a circle as a line with round ends. `start` and `sweep` are in turns, clockwise from the right, as in
    /// [`Painter::arc`]. A gradient goes over the whole circle, so it stays where it is when the sweep changes.
    pub fn arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, width: f32, join: SdfJoin) {
        let sweep = sweep.clamp(-1.0, 1.0);
        let (sin, cos) = ((start + sweep * 0.5) * FULL_TURN).sin_cos();
        // Never quite nothing, so that the other side of the circle is beyond the end too
        let (far_sin, far_cos) = (sweep.abs().max(0.0001) * 0.5 * FULL_TURN).sin_cos();
        let directions = [cos, sin, far_cos, far_sin.max(0.0)];
        self.add(SDF_ARC, join, [center.x, center.y, radius, width * 0.5], directions, false);
    }

    /// `turn` is in turns, clockwise. 0 has a point on the right, -0.25 one at the top.
    pub fn star(&mut self, center: Vec2, outer: f32, inner: f32, points: u32, turn: f32, join: SdfJoin) {
        // The shader has its first point at the top
        self.add(SDF_STAR, join, [center.x, center.y, outer, inner], [points as f32, turn + 0.25, 0.0, 0.0], false);
    }

    pub fn triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, join: SdfJoin) {
        self.add(SDF_TRIANGLE, join, [a.x, a.y, b.x, b.y], [c.x, c.y, 0.0, 0.0], true);
    }

    pub fn join_circle(&mut self, center: Vec2, radius: f32, join: SdfJoin) {
        self.circle(center, radius, join);
    }

    pub fn join_box(&mut self, r: Rect, radius: f32, join: SdfJoin) {
        self.rounded_box(r, radius, join);
    }

    pub fn join_line(&mut self, from: Vec2, to: Vec2, width: f32, join: SdfJoin) {
        self.line(from, to, width, join);
    }

    pub fn join_ellipse(&mut self, center: Vec2, radii: Vec2, join: SdfJoin) {
        self.ellipse(center, radii, join);
    }

    pub fn join_arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, width: f32, join: SdfJoin) {
        self.arc(center, radius, start, sweep, width, join);
    }

    pub fn join_triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, join: SdfJoin) {
        self.triangle(a, b, c, join);
    }

    /// Takes away all of the box, or of the node in [`Sdf::child`]. `SdfJoin::DEFAULT.round(3.0)` leaves a gap of 3 around it.
    pub fn cut_fill(&mut self, radius: f32, join: SdfJoin) {
        self.fill(radius, join.cutting());
    }

    pub fn cut_oval(&mut self, sides: Edges, join: SdfJoin) {
        self.oval(sides, join.cutting());
    }

    pub fn cut_circle(&mut self, center: Vec2, radius: f32, join: SdfJoin) {
        self.circle(center, radius, join.cutting());
    }

    pub fn cut_box(&mut self, r: Rect, radius: f32, join: SdfJoin) {
        self.rounded_box(r, radius, join.cutting());
    }

    pub fn cut_line(&mut self, from: Vec2, to: Vec2, width: f32, join: SdfJoin) {
        self.line(from, to, width, join.cutting());
    }

    pub fn cut_ellipse(&mut self, center: Vec2, radii: Vec2, join: SdfJoin) {
        self.ellipse(center, radii, join.cutting());
    }

    pub fn cut_arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, width: f32, join: SdfJoin) {
        self.arc(center, radius, start, sweep, width, join.cutting());
    }

    pub fn cut_triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, join: SdfJoin) {
        self.triangle(a, b, c, join.cutting());
    }
}

/// How far the middle moves and how much half the size grows for what keeps these distances from the sides of a box.
fn inside_of(sides: Edges) -> [f32; 4] {
    [
        (sides.l - sides.r) * 0.5,
        (sides.t - sides.b) * 0.5,
        0.0 - (sides.l + sides.r) * 0.5,
        0.0 - (sides.t + sides.b) * 0.5,
    ]
}

fn radii_of(radius: f32, j: SdfJoin) -> [f32; 4] {
    let c = j.corners.unwrap_or_else(|| corners(radius));
    [c.tl, c.tr, c.br, c.bl]
}

pub(crate) fn around(c: Vec2, rx: f32, ry: f32) -> Rect {
    rect(c.x - rx, c.y - ry, rx * 2.0, ry * 2.0)
}

/// The rectangle with these two corners, which may be flat.
pub(crate) fn span_of(a: Vec2, b: Vec2) -> Rect {
    rect(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs())
}

/// How far these can swell beyond the shapes they're made of, where they melt together. All of them can, not only the one
/// that joins: a circle around a smaller one grows too. The most is where each is as far as those before, and many in one
/// place never get beyond the smoothness itself.
pub(crate) fn sdf_swell(ops: &[OutlineOp]) -> f32 {
    let mut by = 0.0;
    for o in ops.iter().skip(1) {
        let soft = o.op.head[2];
        if o.op.head[1] == 0.0 && soft > by {
            by += (soft - by) * (soft - by) / (4.0 * soft);
        }
    }
    by
}

/// What an operation can add to a shape that swells by `swell`, nothing when it only takes away.
pub(crate) fn sdf_reach(op: SdfOp, swell: f32) -> Rect {
    if op.head[1] == 1.0 || op.head[1] == 2.0 {
        return Rect::DEFAULT;
    }
    let shape = op.head[0];
    let at = vec2(op.a[0], op.a[1]);
    let more = vec2(op.a[2], op.a[3]);
    let r = if shape == SDF_LINE {
        span_of(at, more).inset(0.0 - op.b[0])
    } else if shape == SDF_TRIANGLE {
        let ab = span_of(at, more);
        let x = ab.x.min(op.b[0]);
        let y = ab.y.min(op.b[1]);
        rect(x, y, ab.right().max(op.b[0]) - x, ab.bottom().max(op.b[1]) - y)
    } else if shape == SDF_CIRCLE || shape == SDF_STAR {
        around(at, more.x, more.x)
    } else if shape == SDF_ARC {
        around(at, more.x + more.y, more.x + more.y)
    } else {
        around(at, more.x, more.y)
    };
    if r.w <= 0.0 || r.h <= 0.0 {
        return Rect::DEFAULT;
    }
    r.inset(0.0 - op.head[3] - swell)
}

// Boxes with an outline

/// An outline at its place, in pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedOutline {
    pub(crate) first: u32,
    pub(crate) count: u32,
    pub(crate) reach: Rect,
}

impl Brush {
    /// Writes an operation, given in points, in pixels.
    pub(crate) fn put_sdf_op(&mut self, op: SdfOp, s: Spot) {
        let shape = op.head[0];
        let k = s.k;
        self.put([shape, op.head[1], op.head[2] * k, op.head[3] * k]);
        let at = s.px(vec2(op.a[0], op.a[1]));
        // The second half of `a` is a point for a line and a triangle, and sizes for the others
        let more = if shape == SDF_LINE || shape == SDF_TRIANGLE {
            s.px(vec2(op.a[2], op.a[3]))
        } else {
            vec2((op.a[2] * k).max(0.0), (op.a[3] * k).max(0.0))
        };
        self.put([at.x, at.y, more.x, more.y]);
        let [b0, b1, b2, b3] = op.b;
        let last = if shape == SDF_TRIANGLE {
            let c = s.px(vec2(b0, b1));
            [c.x, c.y, 0.0, 0.0]
        } else if shape == SDF_STAR {
            [b0, b1, 0.0, 0.0]
        } else if shape == SDF_BOX {
            let radii = times(Corners { tl: b0, tr: b1, br: b2, bl: b3 }, k);
            let c = fit_radii(radii, more.x * 2.0, more.y * 2.0);
            [c.tl, c.tr, c.br, c.bl]
        } else if shape == SDF_ARC {
            // Directions
            op.b
        } else {
            [b0 * k, b1 * k, 0.0, 0.0]
        };
        self.put(last);
    }

    /// Writes the operations for the box `r` of node `n`, in pixels. Shadow, fill and clip all use them.
    pub(crate) fn place_outline(&mut self, ui: &Ui, n: u32, s: Spot, outline: &Outline, r: Rect) -> PlacedOutline {
        let at = Spot { tx: r.x, ty: r.y, ..s };
        let first = self.data;
        let mut reach = Rect::DEFAULT;
        let swell = sdf_swell(&outline.ops);
        let mut count = 0;
        for &o in &outline.ops {
            let Some(boxed) = ui.outline_box(n, outline, o, rect(0.0, 0.0, r.w / s.k, r.h / s.k)) else { continue };
            let op = o.at(boxed);
            count += 1;
            reach = reach.union(sdf_reach(op, swell));
            self.put_sdf_op(op, at);
        }
        PlacedOutline { first, count, reach: at.px_rect(reach) }
    }

    /// Writes how the blur of the box `r` of node `n` grows, for [`Step`]s. 0 when it's the same everywhere.
    pub(crate) fn growth(&mut self, ui: &Ui, n: u32, s: Spot, r: Rect, radii: Corners) -> u32 {
        let by = ui.nodes[n as usize].style.blur_by;
        if by == BlurBy::DEFAULT {
            return 0;
        }
        let shape = by.from.n as usize;
        let (first, count) = if shape != 0 && shape <= ui.outlines.len() {
            let o = self.place_outline(ui, n, s, &ui.outlines[shape - 1], r);
            (o.first, o.count)
        } else {
            let c = r.center();
            let at = self.put([SDF_BOX, 0.0, 0.0, 0.0]);
            self.put([c.x, c.y, r.w * 0.5, r.h * 0.5]);
            self.put([radii.tl, radii.tr, radii.br, radii.bl]);
            (at, 1)
        };
        self.put([first as f32, count as f32, s.xform as f32, by.reach * s.k])
    }

    /// Cuts everything after this to the outline, `inside` pixels in from its edge.
    pub(crate) fn clip_to_outline(&mut self, s: Spot, o: PlacedOutline, inside: f32) -> Spot {
        let out = self.clip_by(
            s,
            Clip {
                radii: Corners { tl: o.count as f32, tr: inside, ..Corners::DEFAULT },
                kind: ClipKind::Sdf,
                data: o.first,
                ..Clip::new(o.reach)
            },
        );
        Spot { cut: s.cut.intersect(o.reach), soft: false, ..out }
    }
}
