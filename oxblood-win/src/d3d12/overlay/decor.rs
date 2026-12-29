//! What Windows draws around a window, taken from its own picture of it and made again at any size: the line along the
//! edge, the round corners and the title bar.
//!
//! Within its frame, Windows shows from the back: the shadow, the content (the title bar counts as such) cut to the
//! window's shape, and the line. Where the line covers `b` of a pixel and the content shows by `q`:
//!
//! ```text
//! frame = line * b + under * q                      premultiplied, alpha = the line's alpha * b + q
//! pixel = frame + shadow * (1 - alpha of the frame)
//! ```
//!
//! `b` and `q` depend only on how far a pixel is from the nearest two edges, so one corner tells them for the whole
//! frame. They are solved at the bottom left, where the content is known. What they don't explain is kept and added back,
//! like the faint line along the top of a window without a title bar. shaders/frame.hlsl puts it all together again.

use oxblood_core::{Color, rgb};

use super::shadow::{CORNER_RADIUS, Shadow, Tile};
use super::title::TitleText;
use crate::win32::Box32;

/// Rows of the window as Windows shows it: `top` rows from the top, `bottom` rows from the bottom and one from the
/// middle. BGRA, `w` wide.
pub(super) struct WindowPicture<'a> {
    pub(super) pixels: &'a [u32],
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) top: i32,
    pub(super) bottom: i32,
    pub(super) shadow: &'a Shadow,
}

impl WindowPicture<'_> {
    pub(super) fn alpha(&self, x: i32, y: i32) -> f32 {
        self.raw(x, y)[3]
    }

    /// RGBA, premultiplied
    fn raw(&self, x: i32, y: i32) -> [f32; 4] {
        let row = if y < self.top {
            y
        } else if y >= self.h - self.bottom {
            self.top + y - (self.h - self.bottom)
        } else {
            self.top + self.bottom
        };
        let c = self.pixels[(row * self.w + x) as usize];
        [byte_part(c, 16), byte_part(c, 8), byte_part(c, 0), byte_part(c, 24)]
    }

    /// Without the shadow behind it
    fn frame(&self, x: i32, y: i32) -> [f32; 4] {
        let c = self.raw(x, y);
        let s = self.shadow.at(x, y, self.w, self.h).min(0.99);
        [c[0], c[1], c[2], unit((c[3] - s) / (1.0 - s))]
    }
}

fn byte_part(c: u32, shift: u32) -> f32 {
    ((c >> shift) & 255) as f32 / 255.0
}

pub(super) fn unit(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// A part of the app's frame in its own pixels, BGRA.
pub(super) struct Patch {
    pub(super) part: Box32,
    pub(super) pixels: Vec<u8>,
}

impl Patch {
    /// RGB, or black beyond it, which is where the frame has nothing of the content
    fn at(&self, x: i32, y: i32) -> [f32; 3] {
        let Box32 { l, t, r, b } = self.part;
        if x < l || y < t || x >= r || y >= b {
            return [0.0; 3];
        }
        let i = (((y - t) * (r - l) + x - l) * 4) as usize;
        [2, 1, 0].map(|part| f32::from(self.pixels[i + part]) / 255.0)
    }
}

#[derive(Default)]
pub(in crate::d3d12) struct Decor {
    insets: Box32,
    line: [f32; 4],
    /// How wide and high the corner is that `low` and `high` tell about
    corner: i32,
    /// Two entries a pixel: `b`, `q`, and what they leave
    low: Vec<[f32; 4]>,
    /// The same for the top corner of a window without a title bar, empty with one
    high: Vec<[f32; 4]>,
    pub(super) bar: BarPicture,
}

/// A title bar with the line and the corners taken out, RGBA. A pixel without alpha shows the bar's own color.
#[derive(Default)]
pub(super) struct BarPicture {
    pub(super) rows: i32,
    behind: Vec<[f32; 4]>,
    icon: Vec<u8>,
    icon_w: i32,
    buttons: Vec<u8>,
    buttons_w: i32,
    pub(super) ink: Color,
}

/// The columns of the icon from the left, and how far the buttons reach in from the right.
#[derive(Clone, Copy, Default)]
pub(super) struct BarPlace {
    pub(super) icon: i32,
    pub(super) icon_end: i32,
    pub(super) buttons: i32,
}

/// The `b` and `q` that explain a pixel best, and what's left, given the line's color and what's under it.
pub(super) fn solve_pixel(f: [f32; 4], line: [f32; 4], under: [f32; 3]) -> ([f32; 4], [f32; 4]) {
    // Four equations for two numbers: least squares
    let c = [under[0], under[1], under[2], 1.0];
    let (mut aa, mut ab, mut bb, mut af, mut bf) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..4 {
        aa += line[i] * line[i];
        ab += line[i] * c[i];
        bb += c[i] * c[i];
        af += line[i] * f[i];
        bf += c[i] * f[i];
    }
    let det: f32 = aa * bb - ab * ab;
    let mut b = 0.0;
    let mut q = f[3];
    if det.abs() > 0.00001 {
        b = (af * bb - bf * ab) / det;
        q = (bf * aa - af * ab) / det;
    } else if line[3] > 0.0 {
        // The line and the content have the same color, so only alpha tells, and the line comes first
        b = (f[3] / line[3]).min(1.0);
        q = f[3] - line[3] * b;
    }
    b = unit(b);
    q = unit(q);
    ([b, q, 0.0, 0.0], std::array::from_fn(|i| f[i] - line[i] * b - c[i] * q))
}

/// How wide the corners of the frame are that have to be known.
pub(super) fn corner_side(w: i32, h: i32, insets: Box32, dpi: u32) -> i32 {
    let radius = (CORNER_RADIUS * dpi as f32 / 96.0).round() as i32;
    (radius + insets.l + 4).min((w / 2).min(h / 2))
}

impl Decor {
    /// `low` and `high` are the app's pixels at the left corners of the content. `None` when the picture doesn't show
    /// them, because it's from another frame.
    pub(super) fn new(
        p: &WindowPicture<'_>,
        insets: Box32,
        corner: i32,
        low: &Patch,
        high: &Patch,
        bar: Option<BarPlace>,
    ) -> Option<Self> {
        let line = if insets.l > 0 { p.frame(0, p.h / 2) } else { [0.0; 4] };
        let mut d = Self { insets, line, corner, ..Self::default() };
        for y in 0..corner {
            for x in 0..corner {
                let row = p.h - 1 - y;
                let (weights, rest) = solve_pixel(p.frame(x, row), line, low.at(x - insets.l, row - insets.t));
                if rest.iter().any(|r| r.abs() > 0.03) {
                    return None;
                }
                d.low.extend([weights, rest]);
            }
        }
        if let Some(place) = bar {
            d.bar = d.bar_picture(p, place);
            return Some(d);
        }
        for y in 0..corner {
            for x in 0..corner {
                let (weights, rest) = solve_pixel(p.frame(x, y), line, high.at(x - insets.l, y - insets.t));
                d.high.extend([weights, rest]);
            }
        }
        Some(d)
    }

    /// A pixel of the title bar without the line over it, or `None` where the line hides it.
    fn bar_pixel(&self, p: &WindowPicture<'_>, x: i32, y: i32) -> Option<[f32; 4]> {
        let cx = x.min(p.w - 1 - x);
        let (mut b, mut q) = (0.0, 1.0);
        if cx < self.corner || y < self.corner {
            let i = 2 * (y.min(self.corner - 1) * self.corner + cx.min(self.corner - 1));
            [b, q, ..] = self.low[i as usize];
        }
        if q <= 0.5 {
            return None;
        }
        let f = p.frame(x, y);
        let part = |i: usize| unit((f[i] - self.line[i] * b) / q);
        Some([part(0), part(1), part(2), 1.0])
    }

    fn bar_picture(&self, p: &WindowPicture<'_>, place: BarPlace) -> BarPicture {
        let rows = self.insets.t;
        let step = (p.w / 400).max(1) as usize;
        let mut behind: Vec<[f32; 4]> = Vec::with_capacity(rows as usize);
        let mut seen = Vec::new();
        for y in 0..rows {
            // Whatever there's most of between the corners is the bar's own color
            let between = (self.corner..p.w - self.corner).step_by(step);
            seen.clear();
            seen.extend(between.filter_map(|x| self.bar_pixel(p, x, y)).map(packed));
            behind.push(if seen.is_empty() { [0.0; 4] } else { unpacked(commonest(&mut seen)) });
        }
        // Rows under the line are like the one below them
        for y in (0..behind.len().saturating_sub(1)).rev() {
            if behind[y][3] == 0.0 {
                behind[y] = behind[y + 1];
            }
        }
        let (mut icon, mut buttons) = (Vec::new(), Vec::new());
        for (y, &own) in (0..).zip(&behind) {
            icon.extend((place.icon..place.icon_end).flat_map(|x| over(self.bar_pixel(p, x, y), own)));
            buttons.extend((p.w - place.buttons..p.w).flat_map(|x| over(self.bar_pixel(p, x, y), own)));
        }
        let m = behind[(rows / 2) as usize];
        BarPicture {
            rows,
            behind,
            icon,
            icon_w: place.icon_end - place.icon,
            buttons,
            buttons_w: place.buttons,
            ink: if m[0] + m[1] + m[2] > 1.5 { rgb(0) } else { rgb(0xffffff) },
        }
    }

    /// The numbers for shaders/frame.hlsl.
    pub(super) fn numbers(&self, t: Tile, place: BarPlace, text_at: i32) -> Vec<[f32; 4]> {
        let i = self.insets;
        let four = |numbers: [i32; 4]| numbers.map(|n| n as f32);
        let mut out = vec![
            four([i.l, i.t, i.r, i.b]),
            self.line,
            four([t.l, t.t, t.r, t.b]),
            four([t.side, t.inner, t.corner, self.corner]),
            four([place.icon, place.icon_end, text_at, place.buttons]),
            four([(self.bar.rows > 0).into(), (!self.high.is_empty()).into(), 0, 0]),
        ];
        out.extend_from_slice(&self.low);
        out.extend_from_slice(&self.high);
        out
    }
}

/// A pixel that isn't the bar's own color, or nothing.
fn over(c: Option<[f32; 4]>, behind: [f32; 4]) -> [u8; 4] {
    let c = c.unwrap_or(behind);
    let far = (0..3).map(|i| (c[i] - behind[i]).abs()).fold(0.0, f32::max) > 3.5 / 255.0;
    let byte = |x: f32| (x * 255.0 + 0.5) as u8;
    [byte(c[0]), byte(c[1]), byte(c[2]), if far { 255 } else { 0 }]
}

fn packed(c: [f32; 4]) -> u32 {
    let byte = |x: f32| (x * 255.0 + 0.5) as u32;
    byte(c[0]) | (byte(c[1]) << 8) | (byte(c[2]) << 16)
}

fn unpacked(c: u32) -> [f32; 4] {
    [byte_part(c, 0), byte_part(c, 8), byte_part(c, 16), 1.0]
}

/// The number there's most of, the smallest of those. There's at least one.
pub(super) fn commonest(of: &mut [u32]) -> u32 {
    of.sort_unstable();
    let mut best = of[0];
    let mut most = 0;
    for same in of.chunk_by(|a, b| a == b) {
        if same.len() > most {
            most = same.len();
            best = same[0];
        }
    }
    best
}

impl BarPicture {
    /// The bar's own color in its middle row, which the text is drawn on
    pub(super) fn middle(&self) -> [f32; 4] {
        self.behind[(self.rows / 2) as usize]
    }

    /// The picture of a title bar for shaders/frame.hlsl: its color, icon, buttons and the text. Its width, and RGBA.
    pub(super) fn with_text(&self, text: &TitleText) -> (i32, Vec<u8>) {
        fn row(of: &[u8], w: i32, y: usize) -> &[u8] {
            &of[y * w as usize * 4..][..w as usize * 4]
        }

        let w = 1 + self.icon_w + self.buttons_w + text.w;
        let middle = packed(self.middle());
        let mut out = Vec::with_capacity((w * self.rows * 4) as usize);
        for (y, &behind) in self.behind.iter().enumerate() {
            let [r, g, b, _] = packed(behind).to_le_bytes();
            out.extend([r, g, b, 255]);
            out.extend(row(&self.icon, self.icon_w, y));
            out.extend(row(&self.buttons, self.buttons_w, y));
            for &[b, g, r, _] in row(&text.pixels, text.w, y).as_chunks::<4>().0 {
                // It was drawn on the color of the middle row, and every row has its own
                let same = u32::from_le_bytes([r, g, b, 0]) == middle;
                out.extend([r, g, b, if same { 0 } else { 255 }]);
            }
        }
        (w, out)
    }
}
