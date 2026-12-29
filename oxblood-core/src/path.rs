//! Outlines: building them, reading SVG path text, and turning them into what [`Shape::Path`] and [`Shape::Segment`] want.

use std::f32::consts::{FRAC_PI_2, TAU};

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

    fn move_to(c: Vec2) -> Self {
        Self { c, ..Self::new(PathVerb::Move) }
    }

    fn line_to(c: Vec2) -> Self {
        Self { c, ..Self::new(PathVerb::Line) }
    }

    fn quad_to(a: Vec2, c: Vec2) -> Self {
        Self { a, c, ..Self::new(PathVerb::Quad) }
    }

    fn cubic_to(a: Vec2, b: Vec2, c: Vec2) -> Self {
        Self { verb: PathVerb::Cubic, a, b, c }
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
        self.ops.push(PathOp::move_to(to));
    }

    pub fn line_to(&mut self, to: Vec2) {
        self.ops.push(PathOp::line_to(to));
    }

    pub fn quad_to(&mut self, control: Vec2, to: Vec2) {
        self.ops.push(PathOp::quad_to(control, to));
    }

    pub fn cubic_to(&mut self, control1: Vec2, control2: Vec2, to: Vec2) {
        self.ops.push(PathOp::cubic_to(control1, control2, to));
    }

    pub fn close(&mut self) {
        self.ops.push(PathOp::new(PathVerb::Close));
    }

    /// A part of a circle, joined to what's there by a line. `start` and `sweep` are in turns, clockwise from the right.
    pub fn arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32) {
        let first = turn_point(center, radius, radius, start);
        if self.ops.last().is_none_or(|op| op.verb == PathVerb::Close) {
            self.move_to(first);
        } else {
            self.line_to(first);
        }
        push_arc(&mut self.ops, center, radius, radius, 0.0, start * TAU, sweep * TAU);
    }

    /// Appends the text of an SVG path, the `d` attribute. Stops at the first thing it can't read, like browsers do.
    pub fn svg(&mut self, text: &str) {
        read_svg_path(text.as_bytes(), &mut self.ops);
    }
}

pub(crate) fn turn_point(center: Vec2, rx: f32, ry: f32, turns: f32) -> Vec2 {
    let (sin, cos) = (turns * TAU).sin_cos();
    vec2(center.x + rx * cos, center.y + ry * sin)
}

/// Cubics along an ellipse turned by `tilt`, angles in radians. The outline is already at its first point.
pub(crate) fn push_arc(ops: &mut Vec<PathOp>, center: Vec2, rx: f32, ry: f32, tilt: f32, start: f32, sweep: f32) {
    let parts = (sweep.abs() / (FRAC_PI_2 * 1.0001)).ceil().clamp(1.0, 64.0);
    let step = sweep / parts;
    let reach = 4.0 / 3.0 * (step * 0.25).tan();
    let (sin_tilt, cos_tilt) = tilt.sin_cos();
    let mut from = start;
    for _ in 0..parts as usize {
        let (s0, c0) = from.sin_cos();
        let (s1, c1) = (from + step).sin_cos();
        let a = vec2(rx * (c0 - reach * s0), ry * (s0 + reach * c0));
        let b = vec2(rx * (c1 + reach * s1), ry * (s1 - reach * c1));
        let c = vec2(rx * c1, ry * s1);
        ops.push(PathOp::cubic_to(
            tilted(a, center, sin_tilt, cos_tilt),
            tilted(b, center, sin_tilt, cos_tilt),
            tilted(c, center, sin_tilt, cos_tilt),
        ));
        from += step;
    }
}

#[inline]
fn tilted(p: Vec2, center: Vec2, sin: f32, cos: f32) -> Vec2 {
    vec2(center.x + p.x * cos - p.y * sin, center.y + p.x * sin + p.y * cos)
}

// SVG path text

defaults! {
    /// Reads numbers and command letters. `ok` turns false at the first thing that's neither.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct SvgReader {
        pub(crate) at: usize = 0,
        pub(crate) ok: bool = true,
    }
}

pub(crate) fn svg_skip(text: &[u8], r: &mut SvgReader) {
    while matches!(text.get(r.at), Some(b' ' | b',' | 9..=13)) {
        r.at += 1;
    }
}

pub(crate) fn svg_is_digit(text: &[u8], at: usize) -> bool {
    text.get(at).is_some_and(u8::is_ascii_digit)
}

pub(crate) fn svg_number(text: &[u8], r: &mut SvgReader) -> f32 {
    svg_skip(text, r);
    let negative = text.get(r.at) == Some(&b'-');
    if matches!(text.get(r.at), Some(b'-' | b'+')) {
        r.at += 1;
    }
    let mut value = 0.0f64;
    let mut digits = 0usize;
    while svg_is_digit(text, r.at) {
        value = value * 10.0 + (text[r.at] - b'0') as f64;
        digits += 1;
        r.at += 1;
    }
    if text.get(r.at) == Some(&b'.') {
        r.at += 1;
        let mut place = 0.1f64;
        while svg_is_digit(text, r.at) {
            value += (text[r.at] - b'0') as f64 * place;
            place *= 0.1;
            digits += 1;
            r.at += 1;
        }
    }
    if digits == 0 {
        r.ok = false;
        return 0.0;
    }
    if matches!(text.get(r.at), Some(b'e' | b'E')) {
        let mut at = r.at + 1;
        let down = text.get(at) == Some(&b'-');
        if matches!(text.get(at), Some(b'-' | b'+')) {
            at += 1;
        }
        // Without digits the letter isn't part of the number
        if svg_is_digit(text, at) {
            let mut power = 0u32;
            while svg_is_digit(text, at) {
                if power < 60 {
                    power = power * 10 + (text[at] - b'0') as u32;
                }
                at += 1;
            }
            for _ in 0..power {
                value = if down { value * 0.1 } else { value * 10.0 };
            }
            r.at = at;
        }
    }
    (if negative { 0.0 - value } else { value }) as f32
}

/// A flag of an arc is a single 0 or 1 and needs nothing between it and the next number.
pub(crate) fn svg_flag(text: &[u8], r: &mut SvgReader) -> bool {
    svg_skip(text, r);
    let Some(flag @ (b'0' | b'1')) = text.get(r.at) else {
        r.ok = false;
        return false;
    };
    r.at += 1;
    *flag == b'1'
}

pub(crate) fn svg_point(text: &[u8], r: &mut SvgReader, base: Vec2) -> Vec2 {
    let x = svg_number(text, r);
    let y = svg_number(text, r);
    vec2(base.x + x, base.y + y)
}

pub(crate) fn read_svg_path(text: &[u8], ops: &mut Vec<PathOp>) {
    let mut reader = SvgReader::DEFAULT;
    let r = &mut reader;
    let mut command = 0u8;
    let mut pen = Vec2::DEFAULT;
    let mut first = Vec2::DEFAULT;
    // The last control point, for S and T, and which kind of curve it's from
    let mut control = Vec2::DEFAULT;
    let mut before = 0u8;
    loop {
        svg_skip(text, r);
        let Some(&c) = text.get(r.at) else { return };
        if c.is_ascii_alphabetic() {
            command = c;
            r.at += 1;
        } else if matches!(command, 0 | b'z' | b'Z') {
            return;
        }
        let relative = command.is_ascii_lowercase();
        let kind = command.to_ascii_uppercase();
        let base = if relative { pen } else { Vec2::DEFAULT };
        if ops.is_empty() && kind != b'M' {
            return;
        }
        // Drawing on after Z starts at the beginning of what was closed
        if before == b'Z' && kind != b'M' && kind != b'Z' {
            ops.push(PathOp::move_to(pen));
        }
        match kind {
            b'M' => {
                let to = svg_point(text, r, base);
                if !r.ok {
                    return;
                }
                ops.push(PathOp::move_to(to));
                pen = to;
                first = to;
                // More pairs after the first are lines
                command = if relative { b'l' } else { b'L' };
            }
            b'L' => {
                let to = svg_point(text, r, base);
                if !r.ok {
                    return;
                }
                ops.push(PathOp::line_to(to));
                pen = to;
            }
            b'H' => {
                let x = svg_number(text, r);
                if !r.ok {
                    return;
                }
                pen = vec2(base.x + x, pen.y);
                ops.push(PathOp::line_to(pen));
            }
            b'V' => {
                let y = svg_number(text, r);
                if !r.ok {
                    return;
                }
                pen = vec2(pen.x, base.y + y);
                ops.push(PathOp::line_to(pen));
            }
            b'C' => {
                let a = svg_point(text, r, base);
                let b = svg_point(text, r, base);
                let to = svg_point(text, r, base);
                if !r.ok {
                    return;
                }
                ops.push(PathOp::cubic_to(a, b, to));
                control = b;
                pen = to;
            }
            b'S' => {
                let a = if before == b'C' { reflected(control, pen) } else { pen };
                let b = svg_point(text, r, base);
                let to = svg_point(text, r, base);
                if !r.ok {
                    return;
                }
                ops.push(PathOp::cubic_to(a, b, to));
                control = b;
                pen = to;
            }
            b'Q' => {
                let a = svg_point(text, r, base);
                let to = svg_point(text, r, base);
                if !r.ok {
                    return;
                }
                ops.push(PathOp::quad_to(a, to));
                control = a;
                pen = to;
            }
            b'T' => {
                let a = if before == b'Q' { reflected(control, pen) } else { pen };
                let to = svg_point(text, r, base);
                if !r.ok {
                    return;
                }
                ops.push(PathOp::quad_to(a, to));
                control = a;
                pen = to;
            }
            b'A' => {
                let rx = svg_number(text, r).abs();
                let ry = svg_number(text, r).abs();
                let tilt = svg_number(text, r);
                let large = svg_flag(text, r);
                let clockwise = svg_flag(text, r);
                let to = svg_point(text, r, base);
                if !r.ok {
                    return;
                }
                push_svg_arc(ops, pen, to, vec2(rx, ry), tilt / 360.0 * TAU, large, clockwise);
                pen = to;
            }
            b'Z' => {
                ops.push(PathOp::new(PathVerb::Close));
                pen = first;
            }
            _ => return,
        }
        // S reflects after C and S, T after Q and T
        before = match kind {
            b'S' => b'C',
            b'T' => b'Q',
            _ => kind,
        };
    }
}

/// `p` on the other side of `middle`.
fn reflected(p: Vec2, middle: Vec2) -> Vec2 {
    vec2(2.0 * middle.x - p.x, 2.0 * middle.y - p.y)
}

/// From the two ends of an arc to its middle and angles, as the SVG standard has it in its appendix B.2.4.
fn push_svg_arc(ops: &mut Vec<PathOp>, from: Vec2, to: Vec2, radii: Vec2, tilt: f32, large: bool, clockwise: bool) {
    if from == to {
        return;
    }
    if radii.x == 0.0 || radii.y == 0.0 {
        ops.push(PathOp::line_to(to));
        return;
    }
    let (sin, cos) = tilt.sin_cos();
    let hx = (from.x - to.x) * 0.5;
    let hy = (from.y - to.y) * 0.5;
    let x = cos * hx + sin * hy;
    let y = cos * hy - sin * hx;
    // Radii that are too small to reach grow until they do
    let grow = ((x * x) / (radii.x * radii.x) + (y * y) / (radii.y * radii.y)).sqrt().max(1.0);
    let rx = radii.x * grow;
    let ry = radii.y * grow;
    let below = rx * rx * y * y + ry * ry * x * x;
    let mut k = ((rx * rx * ry * ry - below) / below).max(0.0).sqrt();
    if large == clockwise {
        k = 0.0 - k;
    }
    let mx = k * rx * y / ry;
    let my = 0.0 - k * ry * x / rx;
    let middle = vec2(cos * mx - sin * my + (from.x + to.x) * 0.5, sin * mx + cos * my + (from.y + to.y) * 0.5);
    let start = ((y - my) / ry).atan2((x - mx) / rx);
    let end = ((0.0 - y - my) / ry).atan2((0.0 - x - mx) / rx);
    let mut sweep = end - start;
    if clockwise && sweep < 0.0 {
        sweep += TAU;
    }
    if !clockwise && sweep > 0.0 {
        sweep -= TAU;
    }
    push_arc(ops, middle, rx, ry, tilt, start, sweep);
    // Exactly where it says, whatever the rounding
    if let Some(last) = ops.last_mut() {
        last.c = to;
    }
}

// Filling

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
        vec2(p.x * self.k + self.at.x, p.y * self.k + self.at.y)
    }
}

#[inline]
pub(crate) fn midpoint(a: Vec2, b: Vec2) -> Vec2 {
    vec2((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

#[inline]
pub(crate) fn toward(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    vec2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// The outline as curves for filling, at most `off` away from the real one. Open parts are closed by a line.
/// Level lines are left out, since they don't change what's inside.
pub(crate) fn outline_curves(ops: &[PathOp], m: PathMap, off: f32, out: &mut Vec<PathCurve>) {
    let mut pen = Vec2::DEFAULT;
    let mut first = Vec2::DEFAULT;
    for op in ops {
        let to = m.apply(op.c);
        match op.verb {
            PathVerb::Move => {
                push_straight(out, pen, first);
                first = to;
                pen = to;
            }
            PathVerb::Line => {
                push_straight(out, pen, to);
                pen = to;
            }
            PathVerb::Quad => {
                push_monotone(out, pen, m.apply(op.a), to);
                pen = to;
            }
            PathVerb::Cubic => {
                let a = m.apply(op.a);
                let b = m.apply(op.b);
                let n = cubic_parts(pen, a, b, to, off);
                let mut from = pen;
                for i in 1..=n {
                    // The quadratic with the same ends and the same directions there
                    let t1 = i as f32 / n as f32;
                    let t0 = (i - 1) as f32 / n as f32;
                    let end = if i == n { to } else { cubic_at(pen, a, b, to, t1) };
                    let q = cubic_control(pen, a, b, to, t0, t1);
                    push_monotone(out, from, q, end);
                    from = end;
                }
                pen = to;
            }
            PathVerb::Close => {
                push_straight(out, pen, first);
                pen = first;
            }
        }
    }
    push_straight(out, pen, first);
}

/// How many quadratics a cubic needs to stay within `off`. Their distance is √3/36 of its third difference.
pub(crate) fn cubic_parts(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, off: f32) -> usize {
    let d = vec2(p3.x - 3.0 * p2.x + 3.0 * p1.x - p0.x, p3.y - 3.0 * p2.y + 3.0 * p1.y - p0.y).length();
    (d * 0.0481125 / off).cbrt().ceil().clamp(1.0, 32.0) as usize
}

pub(crate) fn cubic_at(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let a = toward(p0, p1, t);
    let b = toward(p1, p2, t);
    let c = toward(p2, p3, t);
    toward(toward(a, b, t), toward(b, c, t), t)
}

/// The control point of the quadratic nearest to the piece from `t0` to `t1`: (3 (c1 + c2) - (e0 + e1)) / 4 of the piece's points.
pub(crate) fn cubic_control(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t0: f32, t1: f32) -> Vec2 {
    let e0 = cubic_at(p0, p1, p2, p3, t0);
    let e1 = cubic_at(p0, p1, p2, p3, t1);
    let third = (t1 - t0) / 3.0;
    let s0 = cubic_slope(p0, p1, p2, p3, t0).scale(third);
    let s1 = cubic_slope(p0, p1, p2, p3, t1).scale(third);
    let c1 = e0.add(s0);
    let c2 = e1.sub(s1);
    vec2((3.0 * (c1.x + c2.x) - e0.x - e1.x) * 0.25, (3.0 * (c1.y + c2.y) - e0.y - e1.y) * 0.25)
}

pub(crate) fn cubic_slope(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let a = toward(p1.sub(p0), p2.sub(p1), t);
    let b = toward(p2.sub(p1), p3.sub(p2), t);
    toward(a, b, t).scale(3.0)
}

#[inline]
pub(crate) fn push_straight(out: &mut Vec<PathCurve>, a: Vec2, b: Vec2) {
    if a.y != b.y {
        out.push(PathCurve { p0: a, p1: midpoint(a, b), p2: b });
    }
}

/// Splits a quadratic where it turns around in y.
pub(crate) fn push_monotone(out: &mut Vec<PathCurve>, a: Vec2, q: Vec2, b: Vec2) {
    let bend = a.y - 2.0 * q.y + b.y;
    let t = if bend == 0.0 { 0.0 } else { (a.y - q.y) / bend };
    if t > 0.0 && t < 1.0 {
        let left = toward(a, q, t);
        let right = toward(q, b, t);
        let middle = toward(left, right, t);
        // Exactly level at the turn, so neither half goes back by a rounding error
        if a.y != middle.y {
            out.push(PathCurve { p0: a, p1: vec2(left.x, middle.y), p2: middle });
        }
        if b.y != middle.y {
            out.push(PathCurve { p0: middle, p1: vec2(right.x, middle.y), p2: b });
        }
    } else if a.y != b.y {
        // The control point can lie just outside when the turn is at an end
        out.push(PathCurve { p0: a, p1: vec2(q.x, q.y.max(a.y.min(b.y)).min(a.y.max(b.y))), p2: b });
    }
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
        self.first.clear();
        self.list.clear();
        if self.curves.is_empty() {
            self.boxed = Rect::DEFAULT;
            return;
        }
        let mut x0 = f32::INFINITY;
        let mut y0 = f32::INFINITY;
        let mut x1 = f32::NEG_INFINITY;
        let mut y1 = f32::NEG_INFINITY;
        for c in &self.curves {
            x0 = x0.min(c.p0.x.min(c.p1.x).min(c.p2.x));
            x1 = x1.max(c.p0.x.max(c.p1.x).max(c.p2.x));
            y0 = y0.min(c.p0.y.min(c.p2.y));
            y1 = y1.max(c.p0.y.max(c.p2.y));
        }
        self.boxed = rect(x0, y0, x1 - x0, y1 - y0);
        let n = ((y1 - y0) / 4.0).ceil().min(self.curves.len() as f32).clamp(1.0, 64.0) as usize;
        self.step = (y1 - y0) / n as f32;
        // Count, add up, then fill from the back
        self.first.resize(n + 1, 0);
        for i in 0..self.curves.len() {
            let (from, to) = self.reach(self.curves[i], n);
            for count in &mut self.first[from..=to] {
                *count += 1;
            }
        }
        let mut total = 0;
        for count in &mut self.first {
            total += *count;
            *count = total;
        }
        self.list.resize(total as usize, 0);
        for i in (0..self.curves.len()).rev() {
            let (from, to) = self.reach(self.curves[i], n);
            for end in &mut self.first[from..=to] {
                *end -= 1;
                self.list[*end as usize] = i as u32;
            }
        }
    }

    /// The first and last band a curve is in.
    pub(crate) fn reach(&self, c: PathCurve, n: usize) -> (usize, usize) {
        let top = c.p0.y.min(c.p2.y) - BAND_ROOM;
        let end = c.p0.y.max(c.p2.y) + BAND_ROOM;
        let from = ((top - self.boxed.y) / self.step).floor().max(0.0) as usize;
        let to = ((end - self.boxed.y) / self.step).floor().max(0.0) as usize;
        (from.min(n - 1), to.min(n - 1))
    }
}

// Outlines as lines

/// A part of an outline as points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PathPart {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) closed: bool,
}

/// The outline as straight pieces at most `off` away from the real one.
pub(crate) fn outline_points(ops: &[PathOp], m: PathMap, off: f32, points: &mut Vec<Vec2>, parts: &mut Vec<PathPart>) {
    let mut from = points.len();
    let mut pen = Vec2::DEFAULT;
    let mut first = Vec2::DEFAULT;
    for op in ops {
        let to = m.apply(op.c);
        // Drawing on after a close starts where that part did
        if points.len() == from && op.verb != PathVerb::Move && op.verb != PathVerb::Close {
            points.push(pen);
        }
        match op.verb {
            PathVerb::Move => {
                end_part(points, parts, from, false);
                from = points.len();
                points.push(to);
                first = to;
            }
            PathVerb::Line => points.push(to),
            PathVerb::Quad => {
                let a = m.apply(op.a);
                // The distance from the chord is an eighth of the second difference, a quarter for each halving
                let d = vec2(pen.x - 2.0 * a.x + to.x, pen.y - 2.0 * a.y + to.y).length();
                let n = (d / (4.0 * off)).sqrt().ceil().clamp(1.0, 64.0) as usize;
                points.extend((1..=n).map(|i| {
                    let t = i as f32 / n as f32;
                    toward(toward(pen, a, t), toward(a, to, t), t)
                }));
            }
            PathVerb::Cubic => {
                let a = m.apply(op.a);
                let b = m.apply(op.b);
                let d1 = vec2(pen.x - 2.0 * a.x + b.x, pen.y - 2.0 * a.y + b.y).length();
                let d2 = vec2(a.x - 2.0 * b.x + to.x, a.y - 2.0 * b.y + to.y).length();
                let n = (0.75 * d1.max(d2) / off).sqrt().ceil().clamp(1.0, 128.0) as usize;
                points.extend((1..=n).map(|i| cubic_at(pen, a, b, to, i as f32 / n as f32)));
            }
            PathVerb::Close => {
                end_part(points, parts, from, true);
                from = points.len();
            }
        }
        pen = if op.verb == PathVerb::Close { first } else { to };
    }
    end_part(points, parts, from, false);
}

pub(crate) fn end_part(points: &[Vec2], parts: &mut Vec<PathPart>, from: usize, closed: bool) {
    if points.len() > from {
        parts.push(PathPart { from: from as u32, to: points.len() as u32, closed });
    }
}

#[cfg(test)]
mod tests;
