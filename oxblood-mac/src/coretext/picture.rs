//! Boxes and pixels of glyphs, without Core Graphics.

use oxblood_core::GlyphImage;

use crate::geometry::Bounds;

/// Whole pixels, y goes down from the baseline
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelArea {
    pub left: i32,
    pub top: i32,
    pub w: u32,
    pub h: u32,
}

/// The pixels a glyph can touch, with one more on every side because edges are soft. `b` is for a size of which this is
/// `zoom` times as large, `x` is where the origin is in its pixel, and `lean` how much further right the top is.
pub fn pixel_area(b: Bounds, zoom: f64, x: f64, lean: f64) -> PixelArea {
    // Not a number is nothing too
    if !(b.w > 0.0 && b.h > 0.0) {
        return PixelArea::default();
    }
    let more = lean * b.y.abs().max((b.y + b.h).abs());
    let left = ((b.x - more) * zoom + x).floor() - 1.0;
    let right = ((b.x + b.w + more) * zoom + x).ceil() + 1.0;
    let top = ((b.y + b.h) * -zoom).floor() - 1.0;
    let bottom = (b.y * -zoom).ceil() + 1.0;
    PixelArea { left: left as i32, top: top as i32, w: (right - left) as u32, h: (bottom - top) as u32 }
}

/// Cuts off rows and columns without anything in them.
pub fn trim(out: &mut GlyphImage) {
    let each = if out.color { 4 } else { 1 };
    let (w, h) = (out.w as usize, out.h as usize);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            // Of colors the alpha says it all
            if out.pixels[(y * w + x) * each + each - 1] == 0 {
                continue;
            }
            x0 = x0.min(x);
            x1 = x1.max(x + 1);
            y0 = y0.min(y);
            y1 = y + 1;
        }
    }
    if x1 == 0 {
        out.w = 0;
        out.h = 0;
        out.pixels.clear();
        return;
    }
    if x1 - x0 == w && y1 - y0 == h {
        return;
    }
    let row = (x1 - x0) * each;
    for y in y0..y1 {
        let from = (y * w + x0) * each;
        out.pixels.copy_within(from..from + row, (y - y0) * row);
    }
    out.pixels.truncate((y1 - y0) * row);
    out.w = (x1 - x0) as u32;
    out.h = (y1 - y0) as u32;
    out.left += x0 as i32;
    out.top += y0 as i32;
}

/// Fonts for emoji have a few glyphs without colors, digits for example. They came out black and become coverage, so
/// that they get the color of the text.
pub fn drop_black(out: &mut GlyphImage) {
    if !out.color || out.pixels.as_chunks::<4>().0.iter().any(|p| p[..3] != [0; 3]) {
        return;
    }
    let count = out.pixels.len() / 4;
    for i in 0..count {
        out.pixels[i] = out.pixels[i * 4 + 3];
    }
    out.pixels.truncate(count);
    out.color = false;
}

#[cfg(test)]
mod tests;
