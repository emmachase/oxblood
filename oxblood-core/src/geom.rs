//! Points, rectangles and the "not set" number. Everything is in points (1/96 inch at 100%), with y down.

use std::ops::{Add, Mul, Sub};

/// Marks a number in a [`Style`](crate::Style) or [`Look`](crate::Look) as not set. Compare with [`is_set`], never with
/// `==`.
pub const UNSET: f32 = f32::from_bits(0x7fc0_0000);

#[inline]
pub const fn is_set(x: f32) -> bool {
    !x.is_nan()
}

#[inline]
pub const fn or_else(x: f32, fallback: f32) -> f32 {
    if x.is_nan() { fallback } else { x }
}

defaults! {
    #[derive(Clone, Copy, Debug, PartialEq)]
    #[repr(C)]
    pub struct Vec2 {
        pub x: f32 = 0.0,
        pub y: f32 = 0.0,
    }
}

pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub fn add(self, b: Vec2) -> Vec2 {
        Vec2 { x: self.x + b.x, y: self.y + b.y }
    }

    pub fn sub(self, b: Vec2) -> Vec2 {
        Vec2 { x: self.x - b.x, y: self.y - b.y }
    }

    pub fn scale(self, k: f32) -> Vec2 {
        Vec2 { x: self.x * k, y: self.y * k }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

impl Add for Vec2 {
    type Output = Vec2;

    fn add(self, b: Vec2) -> Vec2 {
        Vec2::add(self, b)
    }
}

impl Sub for Vec2 {
    type Output = Vec2;

    fn sub(self, b: Vec2) -> Vec2 {
        Vec2::sub(self, b)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;

    fn mul(self, k: f32) -> Vec2 {
        self.scale(k)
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

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> Vec2 {
        Vec2 { x: self.x + self.w * 0.5, y: self.y + self.h * 0.5 }
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn contains(self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.w && p.y < self.y + self.h
    }

    pub fn offset(self, by: Vec2) -> Rect {
        Rect { x: self.x + by.x, y: self.y + by.y, ..self }
    }

    pub fn inset(self, by: f32) -> Rect {
        Rect { x: self.x + by, y: self.y + by, w: (self.w - by * 2.0).max(0.0), h: (self.h - by * 2.0).max(0.0) }
    }

    /// The part two rectangles share, empty when they are apart.
    pub fn intersect(self, b: Rect) -> Rect {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        let w = (self.right().min(b.right()) - x).max(0.0);
        let h = (self.bottom().min(b.bottom()) - y).max(0.0);
        Rect { x, y, w, h }
    }

    /// The smallest one around both. An empty one doesn't count.
    pub fn union(self, b: Rect) -> Rect {
        if self.is_empty() {
            return b;
        }
        if b.is_empty() {
            return self;
        }
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        Rect { x, y, w: self.right().max(b.right()) - x, h: self.bottom().max(b.bottom()) - y }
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
        self.l + self.r
    }

    pub fn height(self) -> f32 {
        self.t + self.b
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

pub const fn edges(all: f32) -> Edges {
    Edges { l: all, t: all, r: all, b: all }
}

pub const fn corners(all: f32) -> Corners {
    Corners { tl: all, tr: all, br: all, bl: all }
}
