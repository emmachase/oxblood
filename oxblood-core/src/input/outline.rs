//! Whether a point is inside a box's [`Outline`]. The same distances as in the shader, from [`SdfOp`]s in points.

use crate::*;

pub(crate) const FULL_TURN: f32 = std::f32::consts::TAU;

impl Ui {
    /// `n` has no outline, or `at` in the window is inside of it.
    pub(crate) fn inside_outline(&self, n: u32, at: Vec2) -> bool {
        let node = &self.nodes[n as usize];
        let id = node.style.outline.n as usize;
        // The first one is 1
        if id == 0 || id > self.outlines.len() {
            return true;
        }
        let shown = self.kept[node.kept as usize].shown;
        let boxed = rect(0.0, 0.0, shown.w, shown.h);
        self.outline_distance(n, &self.outlines[id - 1], boxed, self.point_from(n, at)) <= 0.0
    }

    /// How far `at` is outside, negative inside.
    pub(crate) fn outline_distance(&self, n: u32, o: &Outline, boxed: Rect, at: Vec2) -> f32 {
        let mut d = 1.0e6;
        for &part in &o.ops {
            if let Some(about) = self.outline_box(n, o, part, boxed) {
                d = sdf_join(d, part.at(about), at);
            }
        }
        d
    }
}

/// The distance `d` of the operations before, with this one.
pub(crate) fn sdf_join(d: f32, op: SdfOp, at: Vec2) -> f32 {
    let [_, how, soft, grow] = op.head;
    let e = sdf_distance(op, at) - grow;
    if how == 0.0 {
        melt(d, e, soft)
    } else if how == 1.0 {
        -melt(-d, e, soft)
    } else if how == 2.0 {
        -melt(-d, -e, soft)
    } else {
        d.min(e).max(-(d.max(e)))
    }
}

/// The smaller one, rounded where they're about the same.
fn melt(a: f32, b: f32, soft: f32) -> f32 {
    if soft <= 0.0 {
        return a.min(b);
    }
    let h = (soft - (a - b).abs()).max(0.0) / soft;
    a.min(b) - h * h * soft * 0.25
}

fn sdf_distance(op: SdfOp, p: Vec2) -> f32 {
    let SdfOp { a, b, .. } = op;
    let from = vec2(a[0], a[1]);
    let d = p.sub(from);
    match op.head[0] as u32 {
        0 => d.length() - a[2],
        1 => {
            let r = match (d.x < 0.0, d.y < 0.0) {
                (true, true) => b[0],
                (true, false) => b[3],
                (false, true) => b[1],
                (false, false) => b[2],
            };
            let r = r.min(a[2]).min(a[3]).max(0.0);
            let q = vec2(d.x.abs() - a[2] + r, d.y.abs() - a[3] + r);
            q.x.max(q.y).min(0.0) + vec2(q.x.max(0.0), q.y.max(0.0)).length() - r
        }
        2 => line_distance(p, from, vec2(a[2], a[3])) - b[0],
        3 => {
            // Off by a little away from the edge, exact on it
            let q = vec2(d.x / a[2].max(0.001), d.y / a[3].max(0.001)).length();
            (q - 1.0) * a[2].min(a[3])
        }
        4 => star_distance(d, a[2], a[3], b[0], b[1]),
        6 => {
            // Turned so that its middle is to the right, then mirrored
            let q = vec2(d.x * b[0] + d.y * b[1], (b[0] * d.y - b[1] * d.x).abs());
            let end = vec2(a[2] * b[2], a[2] * b[3]);
            let off = if b[2] * q.y > b[3] * q.x { q.sub(end).length() } else { (q.length() - a[2]).abs() };
            off - a[3]
        }
        _ => {
            let second = vec2(a[2], a[3]);
            let third = vec2(b[0], b[1]);
            let edge =
                line_distance(p, from, second).min(line_distance(p, second, third)).min(line_distance(p, third, from));
            let sides = [side_of(p, from, second), side_of(p, second, third), side_of(p, third, from)];
            let inside = sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0);
            if inside { -edge } else { edge }
        }
    }
}

fn dot2(a: Vec2, b: Vec2) -> f32 {
    a.x * b.x + a.y * b.y
}

fn side_of(p: Vec2, from: Vec2, to: Vec2) -> f32 {
    (to.x - from.x) * (p.y - from.y) - (to.y - from.y) * (p.x - from.x)
}

fn line_distance(p: Vec2, from: Vec2, to: Vec2) -> f32 {
    let along = to.sub(from);
    let t = (dot2(p.sub(from), along) / dot2(along, along).max(0.000001)).clamp(0.0, 1.0);
    p.sub(from).sub(along.scale(t)).length()
}

/// Folded into half a point, then the edge from its tip to the notch beside it.
fn star_distance(d: Vec2, outer: f32, inner: f32, points: f32, turn: f32) -> f32 {
    let half = 0.5 * FULL_TURN / points.max(2.0);
    let t = d.y.atan2(d.x) - turn * FULL_TURN;
    let t = (t - 2.0 * half * (t / (2.0 * half) + 0.5).floor()).abs();
    let q = vec2(d.length() * t.cos(), d.length() * t.sin());
    let tip = vec2(outer, 0.0);
    let notch = vec2(inner * half.cos(), inner * half.sin());
    let off = line_distance(q, tip, notch);
    if side_of(q, tip, notch) > 0.0 { -off } else { off }
}
