//! Colors and gradients. Colors are sRGB, not premultiplied, and blended as sRGB like browsers do.

use crate::*;

defaults! {
    #[derive(Clone, Copy, Debug)]
    #[repr(C)]
    pub struct Color {
        pub r: f32 = 0.0,
        pub g: f32 = 0.0,
        pub b: f32 = 0.0,
        pub a: f32 = 0.0,
    }
}

/// Marks a color as not set, for [`Look`].
pub const NO_COLOR: Color = Color { a: UNSET, ..Color::DEFAULT };

pub const CLEAR: Color = Color { ..Color::DEFAULT };

pub const WHITE: Color = rgb(0xffffff);

pub const BLACK: Color = rgb(0x000000);

/// `rgb(0xb3001b)`
pub const fn rgb(hex: u32) -> Color {
    Color {
        r: ((hex >> 16) & 255) as f32 / 255.0,
        g: ((hex >> 8) & 255) as f32 / 255.0,
        b: (hex & 255) as f32 / 255.0,
        a: 1.0,
    }
}

/// `rgba(0x11223380)`, alpha last
pub const fn rgba(hex: u32) -> Color {
    Color { a: (hex & 255) as f32 / 255.0, ..rgb(hex >> 8) }
}

impl Color {
    pub fn is_set(self) -> bool {
        todo!()
    }

    pub fn alpha(self, a: f32) -> Color {
        todo!()
    }

    pub fn or_else(self, fallback: Color) -> Color {
        todo!()
    }

    pub fn mix(self, b: Color, t: f32) -> Color {
        todo!()
    }

    pub fn lighten(self, t: f32) -> Color {
        todo!()
    }

    pub fn darken(self, t: f32) -> Color {
        todo!()
    }

    /// What's seen where it lies on an opaque `under`.
    pub fn on(self, under: Color) -> Color {
        todo!()
    }

    /// Relative luminance as WCAG 2 defines it, for contrast checks.
    pub fn luminance(self) -> f32 {
        todo!()
    }
}

pub fn srgb_to_linear(x: f32) -> f32 {
    todo!()
}

pub fn contrast(a: Color, b: Color) -> f32 {
    todo!()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum GradientKind {
    None,
    Linear,
    Radial,
    Conic,
    Corners,
}

options! {
    /// Up to four color stops, painted over `bg`. `angle` is in turns: 0 points right, 0.25 down.
    #[derive(Clone, Copy, Debug)]
    pub struct Gradient {
        pub kind: GradientKind = GradientKind::None,
        pub angle: f32 = 0.25,
        /// Center of radial and conic gradients, as a part of the box.
        pub at: Vec2 = Vec2 { x: 0.5, y: 0.5 },
        /// Radii of a radial gradient, as a part of the box. To the farthest corner when not set.
        pub radius: Vec2 = Vec2 { x: UNSET, y: UNSET },
        pub c0: Color = NO_COLOR,
        pub c1: Color = NO_COLOR,
        pub c2: Color = NO_COLOR,
        pub c3: Color = NO_COLOR,
        /// Where each stop is, 0 to 1. Even when not set.
        pub s0: f32 = UNSET,
        pub s1: f32 = UNSET,
        pub s2: f32 = UNSET,
        pub s3: f32 = UNSET,
    }
}

pub fn linear(from: Color, to: Color, angle: f32) -> Gradient {
    todo!()
}

pub fn radial(inner: Color, outer: Color) -> Gradient {
    todo!()
}

pub fn conic(from: Color, to: Color) -> Gradient {
    todo!()
}

/// A color in each corner of the box, and everything between them inside.
pub fn corner_colors(top_left: Color, top_right: Color, bottom_left: Color, bottom_right: Color) -> Gradient {
    todo!()
}

/// Lightness 0 to 1, chroma 0 to about 0.35, hue in turns. Steps in lightness look even, so a palette can be made from one accent.
#[derive(Clone, Copy, Debug)]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

pub fn oklch(l: f32, c: f32, h: f32) -> Color {
    todo!()
}

impl Color {
    pub fn to_oklch(self) -> Oklch {
        todo!()
    }

    /// Black or white, whichever is easier to read on it.
    pub fn readable(self) -> Color {
        todo!()
    }
}

/// Outside of sRGB it's cut off.
pub fn linear_to_srgb(x: f32) -> f32 {
    todo!()
}
