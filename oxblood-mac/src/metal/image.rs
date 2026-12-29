//! Pictures with their smaller versions, and the pages of the glyph atlas.

use std::cmp::max;

use oxblood_core::{AtlasPatch, ImageChange};

use super::api::{Buffer, Constants, Format, Load, Texture};
use super::gpu::{COLOR_PAGES, FIRST_IMAGE, GRAY_PAGES, Garbage, MAX_PAGES, MOST_PIXELS, TABLE_SIZE};
use super::render::PLACE;
use super::shaders::{COMMON, MIPS};
use super::{Error, Gpu};

/// Width and height of a page of the atlas
const PAGE: u32 = 2048;

impl Gpu {
    /// Turns on smaller versions of pictures, so that they look good when they're shown smaller than they are. An app
    /// that shows pictures calls this once. Only this names the shader, so others don't contain it.
    pub fn use_images(&mut self) {
        self.mips_code = &[COMMON, MIPS];
    }

    pub(super) fn change_image(&mut self, change: &ImageChange) -> Result<(), Error> {
        match change {
            ImageChange::Add { id, w, h, rgba } => {
                let fits = (1..=MOST_PIXELS).contains(w)
                    && (1..=MOST_PIXELS).contains(h)
                    && rgba.len() >= *w as usize * *h as usize * 4
                    && (1..TABLE_SIZE - FIRST_IMAGE).contains(&id.n);
                if fits {
                    let t = self.place_image(id.n, *w, *h)?;
                    self.upload_image(&t, rgba)?;
                }
            }
            ImageChange::Drop(id) => {
                if let Some(old) = self.images.get_mut(id.n as usize).and_then(Option::take) {
                    self.retire(Garbage::Texture(old));
                }
            }
        }
        Ok(())
    }

    /// An empty texture for a picture, or the one it has if that fits.
    fn place_image(&mut self, n: u32, w: u32, h: u32) -> Result<Texture, Error> {
        let i = n as usize;
        let slot = FIRST_IMAGE + n;
        if self.images.len() <= i {
            self.images.resize(i + 1, None);
        }
        if let Some(t) = &self.images[i]
            && (t.w, t.h) == (w, h)
        {
            return Ok(t.clone());
        }
        // An app that changes a picture drops it and gets the same id again, so its texture often fits
        let again = self.retired.iter().position(|r| {
            r.fence > self.fence_value
                && matches!(&r.what, Garbage::Texture(t) if t.slot == slot && (t.w, t.h) == (w, h))
        });
        if let Some(at) = again
            && let Garbage::Texture(t) = self.retired.swap_remove(at).what
        {
            self.images[i] = Some(t.clone());
            return Ok(t);
        }
        if let Some(old) = self.images[i].take() {
            self.retire(Garbage::Texture(old));
        }
        if self.retired.iter().any(|r| matches!(&r.what, Garbage::Texture(t) if t.slot == slot)) {
            // The table mustn't change while the last frame reads it. This is rare, so waiting is fine.
            self.wait_for(self.fence_value)?;
            for r in &mut self.retired {
                if let Garbage::Texture(t) = &mut r.what
                    && t.slot == slot
                {
                    t.slot = 0;
                }
            }
        }
        let mut mips = 1;
        if self.mips_code.is_empty() {
            self.frame.drawn.needs_images += 1;
        } else {
            mips = max(w, h).ilog2() + 1;
        }
        let mut t = self.device().make_texture(w, h, mips, Format::Rgba8)?;
        t.slot = slot;
        self.describe(&t, slot);
        self.images[i] = Some(t.clone());
        Ok(t)
    }

    /// Copies pixels into a picture, premultiplied, and makes its smaller versions.
    fn upload_image(&mut self, t: &Texture, rgba: &[u8]) -> Result<(), Error> {
        let row = t.w as usize * 4;
        let pitch = row.next_multiple_of(PLACE);
        let mut buffer = self.device().make_buffer(pitch * t.h as usize)?;
        for (from, to) in rgba.chunks_exact(row).zip(buffer.bytes().chunks_exact_mut(pitch)) {
            premultiply(from, &mut to[..row]);
        }
        self.copier().fill(t, [0, 0, t.w, t.h], &buffer, 0, pitch);
        self.retire(Garbage::Buffer(buffer));
        if t.mips > 1 { self.make_mips(t) } else { Ok(()) }
    }

    /// Fills every level from the one above it.
    fn make_mips(&mut self, t: &Texture) -> Result<(), Error> {
        if self.pipelines.mips.is_none() {
            let made =
                self.device().make_pipeline(&self.mips_code.concat(), "pass_vs", "mips_ps", Format::Rgba8, false)?;
            self.pipelines.mips = Some(made);
        }
        let size = |level: u32| (max(t.w >> level, 1), max(t.h >> level, 1));
        for level in 1..t.mips {
            let (sw, sh) = size(level - 1);
            let (w, h) = size(level);
            self.begin_pass(t, level, w, h, Load::Whatever);
            let painter = self.painter();
            painter.set_pipeline(self.pipelines.mips.as_ref().expect("it was just made"));
            painter.set_texture(t);
            self.set_constants(Constants {
                first: level - 1,
                gamma: [sw as f32, sh as f32, sw as f32 / w as f32, sh as f32 / h as f32],
                ..Constants::DEFAULT
            });
            self.draw(3, 1);
        }
        self.stop_encoding();
        Ok(())
    }

    // ---- The glyph atlas ----

    /// Copies new glyphs into their pages. `at` is where in `buffer` is room.
    pub(super) fn put_glyphs(&mut self, patches: &[AtlasPatch], buffer: &Buffer, at: usize) -> Result<(), Error> {
        if patches.is_empty() {
            return Ok(());
        }
        for p in patches {
            self.need_page(p.color, p.page)?;
        }
        let mut place = at;
        for p in patches {
            let (row, pitch) = patch_rows(p);
            let fits =
                p.x + p.w <= PAGE && p.y + p.h <= PAGE && p.page < MAX_PAGES && p.pixels.len() >= row * p.h as usize;
            if p.w == 0 || p.h == 0 || !fits {
                continue;
            }
            for (y, line) in p.pixels.chunks_exact(row).take(p.h as usize).enumerate() {
                buffer.write(place + y * pitch, line);
            }
            let pages = if p.color { &self.color } else { &self.gray };
            let page = pages[p.page as usize].clone();
            self.copier().fill(&page, [p.x, p.y, p.w, p.h], buffer, place, pitch);
            place += patch_size(p);
        }
        Ok(())
    }

    /// Pages are empty at first.
    fn need_page(&mut self, color: bool, page: u32) -> Result<(), Error> {
        if page >= MAX_PAGES {
            return Ok(());
        }
        let (format, first) = if color { (Format::Bgra8, COLOR_PAGES) } else { (Format::R8, GRAY_PAGES) };
        loop {
            let pages = if color { &self.color } else { &self.gray };
            let count = pages.len() as u32;
            if count > page {
                return Ok(());
            }
            let mut t = self.device().make_texture(PAGE, PAGE, 1, format)?;
            t.slot = first + count;
            self.describe(&t, t.slot);
            self.clear_texture(&t);
            let pages = if color { &mut self.color } else { &mut self.gray };
            pages.push(t);
        }
    }
}

/// `to` is as long as `from`.
pub(super) fn premultiply(from: &[u8], to: &mut [u8]) {
    for (from, to) in from.as_chunks::<4>().0.iter().zip(to.as_chunks_mut::<4>().0) {
        let [r, g, b, a] = *from;
        let times = |x: u8| ((u32::from(x) * u32::from(a) + 127) / 255) as u8;
        *to = if a == 255 { *from } else { [times(r), times(g), times(b), a] };
    }
}

/// How long a row of texels is, and how far apart rows are in a buffer. They begin at a multiple of 256 bytes, as the
/// oldest cards want it.
fn patch_rows(p: &AtlasPatch) -> (usize, usize) {
    let row = p.w as usize * if p.color { 4 } else { 1 };
    (row, row.next_multiple_of(PLACE))
}

fn patch_size(p: &AtlasPatch) -> usize {
    patch_rows(p).1 * p.h as usize
}

pub(super) fn patch_bytes(patches: &[AtlasPatch]) -> usize {
    patches.iter().map(patch_size).sum()
}
