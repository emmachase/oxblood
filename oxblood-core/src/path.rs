//! Outlines: building them, reading SVG path text, and turning them into what [`Shape::Path`] and [`Shape::Segment`] want.

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathVerb {
    Move,
    Line,
    Quad,
    Cubic,
    Close,
}

/// One step of an outline. `c` is where it ends, `a` and `b` are the control points it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathOp {
    pub verb: PathVerb,
    pub a: Vec2,
    pub b: Vec2,
    pub c: Vec2,
}

impl PathOp {
    pub fn new(verb: PathVerb) -> Self {
        Self { verb, a: Vec2::DEFAULT, b: Vec2::DEFAULT, c: Vec2::DEFAULT }
    }
}

defaults! {
    /// An outline made step by step: `d.move_to(a)`, `d.line_to(b)`, `d.close()`.
    #[derive(Clone, Debug)]
    pub struct Path {
        pub ops: Vec<PathOp> = Vec::new(),
    }
}

impl Path {
    pub fn move_to(&mut self, to: Vec2) {
        todo!()
    }

    pub fn line_to(&mut self, to: Vec2) {
        todo!()
    }

    pub fn quad_to(&mut self, control: Vec2, to: Vec2) {
        todo!()
    }

    pub fn cubic_to(&mut self, control1: Vec2, control2: Vec2, to: Vec2) {
        todo!()
    }

    pub fn close(&mut self) {
        todo!()
    }

    /// A part of a circle, joined to what's there by a line. `start` and `sweep` are in turns, clockwise from the right.
    pub fn arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32) {
        todo!()
    }

    /// Appends the text of an SVG path, the `d` attribute. Stops at the first thing it can't read, like browsers do.
    pub fn svg(&mut self, text: &str) {
        todo!()
    }
}

pub(crate) fn turn_point(center: Vec2, rx: f32, ry: f32, turns: f32) -> Vec2 {
    todo!()
}

/// Cubics along an ellipse turned by `tilt`, angles in radians. The outline is already at its first point.
pub(crate) fn push_arc(ops: &mut Vec<PathOp>, center: Vec2, rx: f32, ry: f32, tilt: f32, start: f32, sweep: f32) {
    todo!()
}

defaults! {
    /// Reads numbers and command letters. `ok` turns false at the first thing that's neither.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct SvgReader {
        pub(crate) at: usize = 0,
        pub(crate) ok: bool = true,
    }
}

pub(crate) fn svg_skip(text: &[u8], r: &mut SvgReader) {
    todo!()
}

pub(crate) fn svg_is_digit(text: &[u8], at: usize) -> bool {
    todo!()
}

pub(crate) fn svg_number(text: &[u8], r: &mut SvgReader) -> f32 {
    todo!()
}

/// A flag of an arc is a single 0 or 1 and needs nothing between it and the next number.
pub(crate) fn svg_flag(text: &[u8], r: &mut SvgReader) -> bool {
    todo!()
}

pub(crate) fn svg_point(text: &[u8], r: &mut SvgReader, base: Vec2) -> Vec2 {
    todo!()
}

pub(crate) fn read_svg_path(text: &[u8], ops: &mut Vec<PathOp>) {
    todo!()
}

/// A quadratic whose y only grows or only falls, in pixels.
#[derive(Clone, Copy, Debug)]
pub struct PathCurve {
    pub p0: Vec2,
    pub p1: Vec2,
    pub p2: Vec2,
}

defaults! {
    /// Where points of an outline end up: `k` times them plus `at`.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct PathMap {
        pub(crate) k: f32 = 1.0,
        pub(crate) at: Vec2 = Vec2::DEFAULT,
    }
}

impl PathMap {
    #[inline]
    pub(crate) fn apply(self, p: Vec2) -> Vec2 {
        todo!()
    }
}

#[inline]
pub(crate) fn midpoint(a: Vec2, b: Vec2) -> Vec2 {
    todo!()
}

#[inline]
pub(crate) fn toward(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    todo!()
}

/// The outline as curves for filling, at most `off` away from the real one. Open parts are closed by a line.
/// Level lines are left out, since they don't change what's inside.
pub(crate) fn outline_curves(ops: &[PathOp], m: PathMap, off: f32, out: &mut Vec<PathCurve>) {
    todo!()
}

/// How many quadratics a cubic needs to stay within `off`. Their distance is √3/36 of its third difference.
pub(crate) fn cubic_parts(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, off: f32) -> usize {
    todo!()
}

pub(crate) fn cubic_at(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    todo!()
}

/// The control point of the quadratic nearest to the piece from `t0` to `t1`: (3 (c1 + c2) - (e0 + e1)) / 4 of the piece's points.
pub(crate) fn cubic_control(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t0: f32, t1: f32) -> Vec2 {
    todo!()
}

pub(crate) fn cubic_slope(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    todo!()
}

#[inline]
pub(crate) fn push_straight(out: &mut Vec<PathCurve>, a: Vec2, b: Vec2) {
    todo!()
}

/// Splits a quadratic where it turns around in y.
pub(crate) fn push_monotone(out: &mut Vec<PathCurve>, a: Vec2, q: Vec2, b: Vec2) {
    todo!()
}

defaults! {
    /// Curves sorted into level bands, so a pixel looks only at the few near its row.
    #[derive(Clone, Debug)]
    pub struct Bands {
        pub curves: Vec<PathCurve> = Vec::new(),
        pub boxed: Rect = Rect::DEFAULT,
        pub step: f32 = 1.0,
        /// Where each band starts in `list`, and one more for the end
        pub first: Vec<u32> = Vec::new(),
        pub list: Vec<u32> = Vec::new(),
    }
}

/// How far outside a band curves are still in its list, so that a pixel on its edge finds everything it touches.
pub(crate) const BAND_ROOM: f32 = 1.0;

impl Bands {
    /// Sorts `curves`, which are filled in, into bands.
    pub(crate) fn sort(&mut self) {
        todo!()
    }
}

#[inline]
pub(crate) fn least(a: usize, b: usize) -> u64 {
    todo!()
}

impl Bands {
    /// The first and last band a curve is in.
    pub(crate) fn reach(&self, c: PathCurve, n: usize) -> (usize, usize) {
        todo!()
    }
}

/// A part of an outline as points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PathPart {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) closed: bool,
}

/// The outline as straight pieces at most `off` away from the real one.
pub(crate) fn outline_points(ops: &[PathOp], m: PathMap, off: f32, points: &mut Vec<Vec2>, parts: &mut Vec<PathPart>) {
    todo!()
}

pub(crate) fn end_part(points: &[Vec2], parts: &mut Vec<PathPart>, from: usize, closed: bool) {
    todo!()
}
