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

pub const CLEAR: Color = Color::DEFAULT;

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
        !self.a.is_nan()
    }

    pub fn alpha(self, a: f32) -> Color {
        Color { a: self.a * a, ..self }
    }

    pub fn or_else(self, fallback: Color) -> Color {
        if self.a.is_nan() { fallback } else { self }
    }

    pub fn mix(self, b: Color, t: f32) -> Color {
        Color {
            r: self.r + (b.r - self.r) * t,
            g: self.g + (b.g - self.g) * t,
            b: self.b + (b.b - self.b) * t,
            a: self.a + (b.a - self.a) * t,
        }
    }

    pub fn lighten(self, t: f32) -> Color {
        Color { a: self.a, ..self.mix(WHITE, t) }
    }

    pub fn darken(self, t: f32) -> Color {
        Color { a: self.a, ..self.mix(BLACK, t) }
    }

    /// What's seen where it lies on an opaque `under`.
    pub fn on(self, under: Color) -> Color {
        Color { a: 1.0, ..under.mix(self, self.a) }
    }

    /// Relative luminance as WCAG 2 defines it, for contrast checks.
    pub fn luminance(self) -> f32 {
        0.2126 * srgb_to_linear(self.r) + 0.7152 * srgb_to_linear(self.g) + 0.0722 * srgb_to_linear(self.b)
    }
}

pub fn srgb_to_linear(x: f32) -> f32 {
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

pub fn contrast(a: Color, b: Color) -> f32 {
    let la = a.luminance();
    let lb = b.luminance();
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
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

/// `angle` is in turns, 0.25 goes from the top to the bottom.
pub const fn linear(from: Color, to: Color, angle: f32) -> Gradient {
    Gradient { kind: GradientKind::Linear, angle, c0: from, c1: to, ..Gradient::DEFAULT }
}

pub const fn radial(inner: Color, outer: Color) -> Gradient {
    Gradient { kind: GradientKind::Radial, c0: inner, c1: outer, ..Gradient::DEFAULT }
}

pub const fn conic(from: Color, to: Color) -> Gradient {
    Gradient { kind: GradientKind::Conic, angle: 0.0, c0: from, c1: to, ..Gradient::DEFAULT }
}

/// A color in each corner of the box, and everything between them inside.
pub const fn corner_colors(top_left: Color, top_right: Color, bottom_left: Color, bottom_right: Color) -> Gradient {
    Gradient {
        kind: GradientKind::Corners,
        c0: top_left,
        c1: top_right,
        c2: bottom_left,
        c3: bottom_right,
        ..Gradient::DEFAULT
    }
}

/// Lightness 0 to 1, chroma 0 to about 0.35, hue in turns. Steps in lightness look even, so a palette can be made from
/// one accent.
#[derive(Clone, Copy, Debug)]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

pub fn oklch(l: f32, c: f32, h: f32) -> Color {
    let turn = std::f32::consts::TAU;
    let a = c * (h * turn).cos();
    let b = c * (h * turn).sin();
    let x = l + 0.39633778 * a + 0.21580376 * b;
    let y = l - 0.10556135 * a - 0.06385417 * b;
    let z = l - 0.08948418 * a - 1.2914855 * b;
    let x3 = x * x * x;
    let y3 = y * y * y;
    let z3 = z * z * z;
    Color {
        r: linear_to_srgb(4.0767417 * x3 - 3.3077116 * y3 + 0.23096994 * z3),
        g: linear_to_srgb(-1.268438 * x3 + 2.6097574 * y3 - 0.34131938 * z3),
        b: linear_to_srgb(-0.0041960863 * x3 - 0.7034186 * y3 + 1.7076147 * z3),
        a: 1.0,
    }
}

impl Color {
    pub fn to_oklch(self) -> Oklch {
        let r = srgb_to_linear(self.r);
        let g = srgb_to_linear(self.g);
        let b = srgb_to_linear(self.b);
        let x = (0.41222147 * r + 0.53633254 * g + 0.051445995 * b).cbrt();
        let y = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
        let z = (0.08830246 * r + 0.28171884 * g + 0.6299787 * b).cbrt();
        let l = 0.21045426 * x + 0.7936178 * y - 0.004072047 * z;
        let u = 1.9779985 * x - 2.4285922 * y + 0.4505937 * z;
        let v = 0.025904037 * x + 0.78277177 * y - 0.80867577 * z;
        Oklch { l, c: (u * u + v * v).sqrt(), h: (v.atan2(u) / std::f32::consts::TAU + 1.0).fract() }
    }

    /// Black or white, whichever is easier to read on it.
    pub fn readable(self) -> Color {
        if contrast(self, WHITE) >= contrast(self, BLACK) { WHITE } else { BLACK }
    }
}

/// Outside of sRGB it's cut off.
pub fn linear_to_srgb(x: f32) -> f32 {
    let y = x.clamp(0.0, 1.0);
    if y <= 0.0031308 { y * 12.92 } else { 1.055 * y.powf(1.0 / 2.4) - 0.055 }
}

#[cfg(test)]
mod tests;
