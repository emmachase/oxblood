//! Points, rectangles and the "not set" number. Everything is in points (1/96 inch at 100%), with y down.

use crate::*;

/// Marks a number in a [`Style`] or [`Look`] as not set. Compare with [`is_set`], never with `==`.
pub const UNSET: f32 = f32::from_bits(0x7fc0_0000);

#[inline]
pub fn is_set(x: f32) -> bool {
    todo!()
}

#[inline]
pub fn or_else(x: f32, fallback: f32) -> f32 {
    todo!()
}

defaults! {
    #[derive(Clone, Copy, Debug, PartialEq)]
    #[repr(C)]
    pub struct Vec2 {
        pub x: f32 = 0.0,
        pub y: f32 = 0.0,
    }
}

pub fn vec2(x: f32, y: f32) -> Vec2 {
    todo!()
}

impl Vec2 {
    pub fn add(self, b: Vec2) -> Vec2 {
        todo!()
    }

    pub fn sub(self, b: Vec2) -> Vec2 {
        todo!()
    }

    pub fn scale(self, k: f32) -> Vec2 {
        todo!()
    }

    pub fn length(self) -> f32 {
        todo!()
    }
}

defaults! {
    #[derive(Clone, Copy, Debug, PartialEq)]
    #[repr(C)]
    pub struct Rect {
        pub x: f32 = 0.0,
        pub y: f32 = 0.0,
        pub w: f32 = 0.0,
        pub h: f32 = 0.0,
    }
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    todo!()
}

impl Rect {
    pub fn right(self) -> f32 {
        todo!()
    }

    pub fn bottom(self) -> f32 {
        todo!()
    }

    pub fn center(self) -> Vec2 {
        todo!()
    }

    pub fn is_empty(self) -> bool {
        todo!()
    }

    pub fn contains(self, p: Vec2) -> bool {
        todo!()
    }

    pub fn offset(self, by: Vec2) -> Rect {
        todo!()
    }

    pub fn inset(self, by: f32) -> Rect {
        todo!()
    }

    /// The part two rectangles share, empty when they are apart.
    pub fn intersect(self, b: Rect) -> Rect {
        todo!()
    }

    pub fn union(self, b: Rect) -> Rect {
        todo!()
    }
}

defaults! {
    /// Widths of the four sides.
    #[derive(Clone, Copy, Debug, PartialEq)]
    #[repr(C)]
    pub struct Edges {
        pub l: f32 = 0.0,
        pub t: f32 = 0.0,
        pub r: f32 = 0.0,
        pub b: f32 = 0.0,
    }
}

impl Edges {
    pub fn width(self) -> f32 {
        todo!()
    }

    pub fn height(self) -> f32 {
        todo!()
    }
}

defaults! {
    /// The radius of each corner, clockwise from the top left.
    #[derive(Clone, Copy, Debug, PartialEq)]
    #[repr(C)]
    pub struct Corners {
        pub tl: f32 = 0.0,
        pub tr: f32 = 0.0,
        pub br: f32 = 0.0,
        pub bl: f32 = 0.0,
    }
}

pub fn edges(all: f32) -> Edges {
    todo!()
}

pub fn corners(all: f32) -> Corners {
    todo!()
}
