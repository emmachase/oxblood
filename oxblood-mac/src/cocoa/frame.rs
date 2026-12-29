//! Rectangles of windows. The desktop's y goes up, as AppKit has it.

use oxblood_core::{Rect, vec2};

use crate::geometry::{Bounds, Pair};

// Edges of a window, which can be combined
pub const TOP: u32 = 1;
pub const BOTTOM: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;

/// How far inside of the window its edges begin
const GRIP: f64 = 4.0;
/// Corners are easier to hit
const CORNER: f64 = 12.0;

/// Which edges of a window of this size are at a point that counts from its lower left corner, 0 for none.
pub fn edge_at(p: Pair, w: f64, h: f64) -> u32 {
    if edges_near(p, w, h, GRIP) == 0 { 0 } else { edges_near(p, w, h, CORNER) }
}

fn edges_near(p: Pair, w: f64, h: f64, reach: f64) -> u32 {
    let across = if p.x < reach {
        LEFT
    } else if p.x >= w - reach {
        RIGHT
    } else {
        0
    };
    let up = if p.y < reach {
        BOTTOM
    } else if p.y >= h - reach {
        TOP
    } else {
        0
    };
    across | up
}

/// Sizes a window's inside may have, 0 for no limit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    pub min_w: f64,
    pub min_h: f64,
    pub max_w: f64,
    pub max_h: f64,
}

fn within(x: f64, least: f64, most: f64) -> f64 {
    let a = x.round().max(least.max(1.0));
    if most > 0.0 { a.min(most) } else { a }
}

/// `from` after an edge was pulled by `by`. The other side stays where it is. `bar` is how much higher the window is than
/// its inside.
pub fn pulled(from: Bounds, edge: u32, by: Pair, limits: Limits, bar: f64) -> Bounds {
    let mut out = from;
    if edge & (LEFT | RIGHT) != 0 {
        let more = if edge & LEFT != 0 { -by.x } else { by.x };
        out.w = within(from.w + more, limits.min_w, limits.max_w);
        if edge & LEFT != 0 {
            out.x = from.x + from.w - out.w;
        }
    }
    if edge & (TOP | BOTTOM) != 0 {
        let more = if edge & BOTTOM != 0 { -by.y } else { by.y };
        let most = if limits.max_h > 0.0 { limits.max_h + bar } else { 0.0 };
        out.h = within(from.h + more, limits.min_h + bar, most);
        if edge & BOTTOM != 0 {
            out.y = from.y + from.h - out.h;
        }
    }
    out
}

/// Parts of an own title bar. Where they overlap, the later one counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Moves the window, and does what the user has chosen for a double click there
    Bar,
    /// Only for an app that draws these itself. Without a `Close` the window keeps the three buttons of macOS, on the left.
    Minimize,
    Maximize,
    Close,
    /// Ordinary, for things on the bar
    Inside,
}

/// A part of the window that acts like a piece of a title bar, in points from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub part: Part,
    pub rect: Rect,
}

pub fn part_at(areas: &[Area], x: f32, y: f32) -> Part {
    areas.iter().rfind(|a| a.rect.contains(vec2(x, y))).map_or(Part::Inside, |a| a.part)
}

#[cfg(test)]
mod tests;
