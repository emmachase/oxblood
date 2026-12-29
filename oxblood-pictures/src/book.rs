//! Short ways to write the records of a scene by hand.

use std::f32::consts::TAU;

use oxblood_core::{Affine, CLEAR, Clip, Color, Quad, Rect, Scene, Shape, Step, Vec2, WHITE, rect, rgb, vec2};

pub(crate) fn blank(w: u32, h: u32, clear: u32) -> Scene {
    Scene {
        w,
        h,
        clear: rgb(clear),
        data: vec![[0.0; 4]],
        clips: vec![Clip::new(Rect::DEFAULT)],
        xforms: vec![Affine::DEFAULT],
        ..Scene::DEFAULT
    }
}

/// Adds entries and returns the index of the first.
pub(crate) fn put(s: &mut Scene, entries: &[[f32; 4]]) -> u32 {
    let first = s.data.len() as u32;
    s.data.extend_from_slice(entries);
    first
}

/// Adds a quad as part of the last step if that's a range.
pub(crate) fn draw(s: &mut Scene, q: Quad) {
    let i = aside(s, q);
    match s.steps.last_mut() {
        Some(Step::Quads { first, count }) if *first + *count == i => *count += 1,
        _ => s.steps.push(Step::Quads { first: i, count: 1 }),
    }
}

/// Only the record, for steps that name a quad.
pub(crate) fn aside(s: &mut Scene, q: Quad) -> u32 {
    s.quads.push(q);
    s.quads.len() as u32 - 1
}

pub(crate) fn hex(color: u32) -> u32 {
    rgb(color).pack()
}

pub(crate) fn hexa(color: u32, a: f32) -> u32 {
    rgb(color).alpha(a).pack()
}

fn entry_of(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

pub(crate) fn round_ext(s: &mut Scene, radii: [f32; 4], widths: [f32; 4], line: Color, smooth: f32) -> u32 {
    put(s, &[radii, widths, entry_of(line), [smooth, 0.0, 0.0, 0.0]])
}

pub(crate) fn even(r: f32) -> [f32; 4] {
    [r; 4]
}

/// A box with the same radius everywhere.
pub(crate) fn rounded(s: &mut Scene, r: Rect, radius: f32, color: u32) -> Quad {
    Quad { color, a: round_ext(s, even(radius), even(0.0), CLEAR, 0.0), ..Quad::new(r) }
}

pub(crate) fn grown(r: Rect, by: f32) -> Rect {
    rect(r.x - by, r.y - by, r.w + by * 2.0, r.h + by * 2.0)
}

pub(crate) fn shadow_of(s: &mut Scene, cast: Rect, radii: [f32; 4], dy: f32, sigma: f32, color: u32) -> Quad {
    let a = put(
        s,
        &[
            [cast.x, cast.y + dy, cast.w, cast.h],
            radii,
            [sigma, 0.0, 0.0, 0.0],
            [cast.x, cast.y, cast.w, cast.h],
            radii,
        ],
    );
    let r = grown(rect(cast.x, cast.y + dy, cast.w, cast.h), sigma * 3.0 + 1.0);
    Quad { color, shape: Shape::Shadow, a, ..Quad::new(r) }
}

/// The shape these operations make, for [`layered`].
pub(crate) fn shape_of(s: &mut Scene, ops: &[[f32; 4]]) -> u32 {
    let first = put(s, ops);
    put(s, &[[0.0, first as f32, (ops.len() / 3) as f32, 0.0], even(0.0), even(0.0)])
}

/// A layer: its kind (0 fill, 1 shadow, 2 shadow inside, 3 border), what it's moved by, sigma and spread, and its sides.
#[derive(Clone, Copy)]
pub(crate) struct Coat {
    pub(crate) kind: f32,
    pub(crate) color: Color,
    pub(crate) gradient: u32,
    pub(crate) how: [f32; 4],
    pub(crate) sides: [f32; 4],
}

impl Coat {
    pub(crate) const DEFAULT: Self = Self { kind: 0.0, color: WHITE, gradient: 0, how: [0.0; 4], sides: [0.0; 4] };
}

/// A shape in layers, the first at the bottom.
pub(crate) fn layered(s: &mut Scene, r: Rect, shape: u32, coats: &[Coat], opacity: f32) -> Quad {
    let first = s.data.len() as u32;
    for c in coats {
        put(s, &[[c.kind, c.gradient as f32, 0.0, 0.0], entry_of(c.color), c.how, c.sides]);
    }
    let color = hexa(0xffffff, opacity);
    Quad { color, shape: Shape::Layers, a: shape, b: first, c: coats.len() as u32, ..Quad::new(r) }
}

#[derive(Clone, Copy)]
pub(crate) struct Stop {
    pub(crate) color: Color,
    pub(crate) at: f32,
}

pub(crate) fn stop(color: Color, at: f32) -> Stop {
    Stop { color, at }
}

pub(crate) fn gradient_of(s: &mut Scene, kind: f32, oklab: bool, place: [f32; 4], stops: &[Stop]) -> u32 {
    let first = put(s, &[[kind, stops.len() as f32, if oklab { 1.0 } else { 0.0 }, 0.0], place]);
    s.data.extend(stops.iter().map(|t| entry_of(t.color)));
    pack(s, stops.iter().map(|t| t.at));
    first
}

/// Adds numbers, 4 to an entry.
fn pack(s: &mut Scene, numbers: impl Iterator<Item = f32>) {
    for (i, x) in numbers.enumerate() {
        if i % 4 == 0 {
            s.data.push([0.0; 4]);
        }
        let last = s.data.len() - 1;
        s.data[last][i % 4] = x;
    }
}

/// Entries of 4 from a list
pub(crate) fn listed(s: &mut Scene, all: &[f32]) -> u32 {
    let at = s.data.len() as u32;
    pack(s, all.iter().copied());
    at
}

/// Turned by `turns` clockwise and scaled around a point.
pub(crate) fn around(s: &mut Scene, x: f32, y: f32, turns: f32, sx: f32, sy: f32) -> u32 {
    let angle = turns * TAU;
    let cos = angle.cos();
    let sin = angle.sin();
    let a = cos * sx;
    let b = sin * sx;
    let c = 0.0 - sin * sy;
    let d = cos * sy;
    let det = a * d - b * c;
    s.xforms.push(Affine {
        a,
        b,
        c,
        d,
        tx: x - a * x - c * y,
        ty: y - b * x - d * y,
        ia: d / det,
        ib: 0.0 - b / det,
        ic: 0.0 - c / det,
        id: a / det,
        ..Affine::DEFAULT
    });
    s.xforms.len() as u32 - 1
}

/// How a stroke looks. `cap`: 0 butt, 1 round, 2 square.
#[derive(Clone, Copy)]
pub(crate) struct Pen {
    pub(crate) half: f32,
    pub(crate) cap: f32,
    pub(crate) dash: f32,
    pub(crate) color: u32,
    pub(crate) gradient: u32,
}

impl Pen {
    pub(crate) const DEFAULT: Self = Self { half: 0.0, cap: 0.0, dash: 0.0, color: 0, gradient: 0 };
}

pub(crate) fn stroke(s: &mut Scene, points: &[Vec2], pen: Pen) {
    let mut along = 0.0;
    for (i, pair) in points.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let before = if i > 0 { points[i - 1] } else { a };
        let after = points.get(i + 2).copied().unwrap_or(b);
        let ext = put(
            s,
            &[[a.x, a.y, b.x, b.y], [before.x, before.y, after.x, after.y], [pen.half, pen.cap, pen.dash, along]],
        );
        let reach = pen.half * 1.5 + 1.0;
        let x0 = a.x.min(b.x) - reach;
        let y0 = a.y.min(b.y) - reach;
        let r = rect(x0, y0, a.x.max(b.x) + reach - x0, a.y.max(b.y) + reach - y0);
        draw(s, Quad { color: pen.color, shape: Shape::Segment, a: ext, b: pen.gradient, ..Quad::new(r) });
        along += ((b.x - a.x) * (b.x - a.x) + (b.y - a.y) * (b.y - a.y)).sqrt();
    }
}

/// A quadratic curve, monotone in y.
#[derive(Clone, Copy)]
pub(crate) struct Curve {
    a: Vec2,
    b: Vec2,
    c: Vec2,
}

pub(crate) fn line_curve(a: Vec2, b: Vec2) -> Curve {
    Curve { a, b: vec2((a.x + b.x) * 0.5, (a.y + b.y) * 0.5), c: b }
}

pub(crate) fn filled(s: &mut Scene, curves: &[Curve], bands: u32, even_odd: bool, color: u32, gradient: u32) -> Quad {
    let (mut x0, mut y0, mut x1, mut y1) = (1e9f32, 1e9f32, -1e9f32, -1e9f32);
    for p in curves.iter().flat_map(|c| [c.a, c.b, c.c]) {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let r = grown(rect(x0, y0, x1 - x0, y1 - y0), 1.0);
    let height = r.h / bands as f32;
    let first = put(s, &[[r.y, height, bands as f32, curves.len() as f32]]);
    let mut list: Vec<f32> = Vec::new();
    for i in 0..bands {
        let top = r.y + i as f32 * height - 1.0;
        let bottom = top + height + 2.0;
        let start = list.len();
        let inside = |c: &Curve| c.a.y.min(c.c.y) <= bottom && c.a.y.max(c.c.y) >= top;
        list.extend(curves.iter().enumerate().filter(|(_, c)| inside(c)).map(|(k, _)| k as f32));
        s.data.push([start as f32, (list.len() - start) as f32, 0.0, 0.0]);
    }
    pack(s, list.into_iter());
    for c in curves {
        put(s, &[[c.a.x, c.a.y, c.b.x, c.b.y], [c.c.x, c.c.y, 0.0, 0.0]]);
    }
    Quad { color, shape: Shape::Path, a: first, b: gradient, c: even_odd.into(), ..Quad::new(r) }
}

fn around_point(x: f32, y: f32, angle: f32, d: f32) -> Vec2 {
    vec2(x + angle.cos() * d, y + angle.sin() * d)
}

/// A circle of 8 curves that are monotone in y.
pub(crate) fn circle_curves(x: f32, y: f32, r: f32, turn_back: bool) -> Vec<Curve> {
    let step = TAU / 8.0;
    let far = r / (step * 0.5).cos();
    let curve = |i: u32| {
        let at = i as f32 * step;
        let from = around_point(x, y, at, r);
        let by = around_point(x, y, at + step * 0.5, far);
        let to = around_point(x, y, at + step, r);
        if turn_back { Curve { a: to, b: by, c: from } } else { Curve { a: from, b: by, c: to } }
    };
    (0..8).map(curve).collect()
}
