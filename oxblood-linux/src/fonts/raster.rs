//! From a glyph to pixels.

use std::{array, ffi::c_long, slice};

use oxblood_core::GlyphImage;

use super::{
    FontsError,
    api::{
        FT_LOAD_COLOR, FT_LOAD_LIGHT, FT_LOAD_NO_BITMAP, FT_LOAD_NO_HINTING, FT_OUTLINE, FT_RENDER_NORMAL, FT_SCALABLE,
        FtMatrix, FtSlot, FtStrike, FtVector, list,
    },
    engine::Engine,
};

/// Pixels from which letters aren't fitted to rows of pixels anymore
const HINTED: f32 = 48.0;

// `FT_Pixel_Mode`: one, two or four bits for a pixel, otherwise a byte or premultiplied BGRA
const MODE_MONO: u8 = 1;
const MODE_GRAY2: u8 = 3;
const MODE_GRAY4: u8 = 4;
const MODE_BGRA: u8 = 7;

impl Engine {
    pub fn raster(&mut self, font: u32, glyph: u32, px: f32, sub: u32, out: &mut GlyphImage) -> Result<(), FontsError> {
        // `out` may be used again from another glyph
        out.w = 0;
        out.h = 0;
        out.color = false;
        out.scale = 1.0;
        out.pixels.clear();
        let api = &self.ft;
        let Some(face) = self.faces.get_mut(font as usize) else {
            return Err(FontsError::new(format!("There's no font {font}")));
        };
        let ft = face.ft.at();
        // SAFETY: the face exists as long as `face`, and FreeType only changes it when it's called
        let (scalable, strikes) =
            unsafe { ((*ft).flags & FT_SCALABLE != 0, list((*ft).strikes, (*ft).strike_count as usize)) };
        let want = (px * 64.0 + 0.5) as i64;
        let mut shrink = 1.0;
        // Fonts without outlines only have pictures in some sizes
        let failed = if scalable {
            // SAFETY: the face exists
            face.px != want && unsafe { (api.set_size)(ft, 0, want as c_long, 72, 72) } != 0
        } else {
            let (strike, has) = best_strike(strikes, px);
            shrink = px / has;
            // SAFETY: the face exists, and it checks the number
            unsafe { (api.set_strike)(ft, strike as i32) != 0 }
        };
        if failed {
            return Err(FontsError::new(format!("No size {px}")));
        }
        face.px = want;
        let mut matrix = FtMatrix { xx: 65536, xy: if face.slanted { 13107 } else { 0 }, yx: 0, yy: 65536 };
        let mut delta = FtVector { x: c_long::from(sub & 3) * 16, y: 0 };
        let hint = if px < HINTED { FT_LOAD_LIGHT } else { FT_LOAD_NO_HINTING };
        let flags = FT_LOAD_COLOR | hint | if scalable { FT_LOAD_NO_BITMAP } else { 0 };
        // SAFETY: the face exists and copies the matrix and the vector. Its slot always exists, and what's in it stays
        // until the next glyph is loaded, which needs `self` again.
        unsafe {
            (api.set_transform)(ft, &mut matrix, &mut delta);
            if (api.load)(ft, glyph, flags) != 0 {
                return Err(FontsError::new(format!("Glyph {glyph} can't be read")));
            }
            let slot = (*ft).slot;
            if (*slot).format == FT_OUTLINE && face.bold {
                // What FreeType's own function for this adds: a 24th of the size
                (api.embolden)(&raw mut (*slot).outline, (want / 24) as c_long);
            }
            if (api.render)(slot, FT_RENDER_NORMAL) != 0 {
                return Err(FontsError::new(format!("Glyph {glyph} can't be drawn")));
            }
            take_bitmap(&*slot, out);
        }
        if shrink != 1.0 && out.w > 0 {
            shrink_image(out, shrink);
        }
        Ok(())
    }
}

/// The smallest picture that's big enough, or the biggest, and how many pixels an em has in it.
fn best_strike(strikes: &[FtStrike], px: f32) -> (usize, f32) {
    let (mut best, mut size) = (0, 0.0);
    for (i, strike) in strikes.iter().enumerate() {
        let s = strike.y_ppem as f32 / 64.0;
        if size == 0.0 || (size < px && s > size) || (s >= px && s < size) {
            best = i;
            size = s;
        }
    }
    (best, size.max(1.0))
}

/// # Safety
///
/// The slot has to be as FreeType left it, with its pixels.
unsafe fn take_bitmap(slot: &FtSlot, out: &mut GlyphImage) {
    let from = &slot.bitmap;
    if from.width == 0 || from.rows == 0 || from.pixels.is_null() {
        return;
    }
    out.w = from.width;
    out.h = from.rows;
    out.left = slot.left;
    out.top = -slot.top;
    out.color = from.mode == MODE_BGRA;
    let bits = match from.mode {
        MODE_MONO => 1,
        MODE_GRAY2 => 2,
        MODE_GRAY4 => 4,
        MODE_BGRA => 32,
        _ => 8,
    };
    let w = from.width as usize;
    let bytes = (w * bits).div_ceil(8);
    out.pixels.reserve(from.rows as usize * w * bits.div_ceil(8));
    for y in 0..from.rows as isize {
        // SAFETY: there are `rows` rows, `pitch` bytes apart, with `width` pixels of so many bits in each
        let row = unsafe { slice::from_raw_parts(from.pixels.offset(y * from.pitch as isize), bytes) };
        if bits >= 8 {
            out.pixels.extend_from_slice(row);
            continue;
        }
        let most = (1u8 << bits) - 1;
        out.pixels.extend((0..w).map(|x| {
            let shift = 8 - bits - x * bits % 8;
            ((row[x * bits / 8] >> shift) & most) * (255 / most)
        }));
    }
}

/// Makes a picture `k` times as big, below 1 by the average of what a pixel covers. Its place moves with it.
pub fn shrink_image(image: &mut GlyphImage, k: f32) {
    if image.color { shrink_channels::<4>(image, k) } else { shrink_channels::<1>(image, k) }
}

fn shrink_channels<const N: usize>(image: &mut GlyphImage, k: f32) {
    let left = (image.left as f32 * k).floor();
    let top = (image.top as f32 * k).floor();
    let right = ((image.left as f32 + image.w as f32) * k).ceil();
    let bottom = ((image.top as f32 + image.h as f32) * k).ceil();
    let (w, h) = ((right - left) as usize, (bottom - top) as usize);
    let mut pixels = Vec::with_capacity(w * h * N);
    for y in 0..h {
        let y0 = (top + y as f32) / k - image.top as f32;
        for x in 0..w {
            let x0 = (left + x as f32) / k - image.left as f32;
            pixels.extend_from_slice(&average::<N>(image, x0, y0, 1.0 / k));
        }
    }
    image.left = left as i32;
    image.top = top as i32;
    image.w = w as u32;
    image.h = h as u32;
    image.pixels = pixels;
}

/// The mean of a square of `size` from `x0`, `y0`, nothing being outside.
fn average<const N: usize>(image: &GlyphImage, x0: f32, y0: f32, size: f32) -> [u8; N] {
    let mut sums = [0.0; N];
    let (first_y, last_y) = (y0.max(0.0) as usize, (y0 + size).min(image.h as f32).ceil() as usize);
    let (first_x, last_x) = (x0.max(0.0) as usize, (x0 + size).min(image.w as f32).ceil() as usize);
    for y in first_y..last_y {
        let tall = (y0 + size).min(y as f32 + 1.0) - y0.max(y as f32);
        for x in first_x..last_x {
            let wide = (x0 + size).min(x as f32 + 1.0) - x0.max(x as f32);
            let at = (y * image.w as usize + x) * N;
            for (sum, pixel) in sums.iter_mut().zip(&image.pixels[at..at + N]) {
                *sum += tall * wide * f32::from(*pixel);
            }
        }
    }
    array::from_fn(|c| (sums[c] / (size * size) + 0.5) as u8)
}
