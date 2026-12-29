//! Pictures as RGBA bytes: cutting, enlarging, putting on one sheet, comparing.

use std::borrow::Borrow;

use crate::png;

/// Rows from the top, four bytes a pixel, not premultiplied.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

/// One color everywhere, as 0xrrggbbaa.
pub fn picture(w: usize, h: usize, color: u32) -> Picture {
    Picture { w, h, rgba: color.to_be_bytes().repeat(w * h) }
}

impl Picture {
    pub fn to_png(&self) -> Vec<u8> {
        png::encode(self.w as u32, self.h as u32, &self.rgba)
    }

    /// The pixel as 0xrrggbbaa.
    pub fn at(&self, x: usize, y: usize) -> u32 {
        u32::from_be_bytes(self.pixel(x, y))
    }

    fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.w + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    pub fn set(&mut self, x: usize, y: usize, color: u32) {
        if x < self.w && y < self.h {
            let i = (y * self.w + x) * 4;
            self.rgba[i..i + 4].copy_from_slice(&color.to_be_bytes());
        }
    }

    /// The part from `x`, `y`, as far as there is one.
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Picture {
        let left = x.min(self.w);
        let top = y.min(self.h);
        let w = w.min(self.w - left);
        let h = h.min(self.h - top);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for row in top..top + h {
            let from = (row * self.w + left) * 4;
            rgba.extend_from_slice(&self.rgba[from..from + w * 4]);
        }
        Picture { w, h, rgba }
    }

    /// Every pixel `n` times as wide and high, so small things can be looked at.
    pub fn enlarge(&self, n: usize) -> Picture {
        let (w, h) = (self.w * n, self.h * n);
        let mut rgba = Vec::with_capacity(self.rgba.len() * n * n);
        for y in 0..self.h {
            let from = rgba.len();
            for x in 0..self.w {
                let pixel = self.pixel(x, y);
                for _ in 0..n {
                    rgba.extend_from_slice(&pixel);
                }
            }
            for _ in 1..n {
                rgba.extend_from_within(from..from + w * 4);
            }
        }
        Picture { w, h, rgba }
    }

    /// Every `n` by `n` pixels as one, their average.
    pub fn shrink(&self, n: usize) -> Picture {
        let (w, h) = (self.w / n, self.h / n);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0; 4];
                for sy in 0..n {
                    for sx in 0..n {
                        let pixel = self.pixel(x * n + sx, y * n + sy);
                        for (sum, part) in sum.iter_mut().zip(pixel) {
                            *sum += usize::from(part);
                        }
                    }
                }
                rgba.extend(sum.map(|sum| (sum / (n * n)) as u8));
            }
        }
        Picture { w, h, rgba }
    }

    /// Copies `from` onto this one with its top left at `x`, `y`.
    pub fn paste(&mut self, from: &Picture, x: usize, y: usize) {
        if x >= self.w || y >= self.h {
            return;
        }
        let w = from.w.min(self.w - x) * 4;
        for sy in 0..from.h.min(self.h - y) {
            let to = ((y + sy) * self.w + x) * 4;
            let at = sy * from.w * 4;
            self.rgba[to..to + w].copy_from_slice(&from.rgba[at..at + w]);
        }
    }

    /// Writes a number, 12 pixels high.
    pub fn write_number(&mut self, n: usize, x: usize, y: usize, color: u32) {
        for (i, digit) in n.to_string().bytes().enumerate() {
            let glyph = DIGITS[usize::from(digit - b'0')];
            for bit in 0..15 {
                if (glyph >> (14 - bit)) & 1 == 0 {
                    continue;
                }
                let px = x + i * 8 + bit % 3 * 2;
                let py = y + bit / 3 * 2;
                self.set(px, py, color);
                self.set(px + 1, py, color);
                self.set(px, py + 1, color);
                self.set(px + 1, py + 1, color);
            }
        }
    }

    /// Compares what both have. Steps up to `tolerance` don't count.
    pub fn compare(&self, b: &Picture, tolerance: u8) -> Difference {
        let mut d = Difference { same_size: self.w == b.w && self.h == b.h, ..Difference::default() };
        let (mut left, mut top, mut right, mut bottom) = (self.w, self.h, 0, 0);
        for y in 0..self.h.min(b.h) {
            for x in 0..self.w.min(b.w) {
                let step = self.step_to(b, x, y);
                if step <= tolerance {
                    continue;
                }
                d.pixels += 1;
                d.most = d.most.max(step);
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
        if d.pixels > 0 {
            d.x = left;
            d.y = top;
            d.w = right - left;
            d.h = bottom - top;
        }
        d
    }

    /// The biggest difference in any channel of a pixel.
    fn step_to(&self, b: &Picture, x: usize, y: usize) -> u8 {
        let (p, q) = (self.pixel(x, y), b.pixel(x, y));
        p.iter().zip(q).map(|(p, q)| p.abs_diff(q)).max().unwrap_or(0)
    }

    /// This one faded, with what's different from `b` in red.
    pub fn differences(&self, b: &Picture, tolerance: u8) -> Picture {
        let (w, h) = (self.w.min(b.w), self.h.min(b.h));
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                if self.step_to(b, x, y) > tolerance {
                    rgba.extend_from_slice(&[0xff, 0x00, 0x33, 0xff]);
                } else {
                    let [r, g, b, _] = self.pixel(x, y).map(|c| c / 4 + 170);
                    rgba.extend_from_slice(&[r, g, b, 255]);
                }
            }
        }
        Picture { w, h, rgba }
    }
}

/// The digits 0 to 9, 3 by 5, one row after the other from the highest bit.
const DIGITS: [u32; 10] = [
    0b111_101_101_101_111,
    0b010_110_010_010_111,
    0b111_001_111_100_111,
    0b111_001_111_001_111,
    0b101_101_111_001_001,
    0b111_100_111_001_111,
    0b111_100_111_101_111,
    0b111_001_001_001_001,
    0b111_101_111_101_111,
    0b111_101_111_001_111,
];

/// All pictures on one sheet, `numbers` above them. Shrunk until the sheet is at most `max_w` wide.
pub fn contact_sheet(pictures: &[impl Borrow<Picture>], numbers: &[usize], max_w: usize) -> Picture {
    let count = pictures.len();
    if count == 0 {
        return Picture::default();
    }
    let w = pictures.iter().map(|p| p.borrow().w).max().unwrap_or(0);
    let h = pictures.iter().map(|p| p.borrow().h).max().unwrap_or(0);
    // Wide frames below each other, narrow ones side by side
    let mut columns = 1;
    while columns < count && (columns + 1) * w <= 3 * (h + 20) * count.div_ceil(columns + 1) {
        columns += 1;
    }
    let mut by = 1;
    while columns * (w / by + 8) + 8 > max_w && by < 8 {
        by += 1;
    }
    let cell_w = w / by + 8;
    let cell_h = h / by + 24;
    let mut sheet = picture(columns * cell_w + 8, count.div_ceil(columns) * cell_h + 8, 0x808080ff);
    for (i, p) in pictures.iter().map(Borrow::borrow).enumerate() {
        let x = 8 + i % columns * cell_w;
        let y = 8 + i / columns * cell_h;
        if let Some(&number) = numbers.get(i) {
            sheet.write_number(number, x, y, 0xffffffff);
        }
        if by == 1 {
            sheet.paste(p, x, y + 16);
        } else {
            sheet.paste(&p.shrink(by), x, y + 16);
        }
    }
    sheet
}

/// How two pictures differ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Difference {
    pub same_size: bool,
    pub pixels: usize,
    /// The biggest step in any channel
    pub most: u8,
    /// Around all pixels that differ
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[cfg(test)]
mod tests;
