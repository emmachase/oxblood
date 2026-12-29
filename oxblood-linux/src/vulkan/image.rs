//! Pictures with their smaller versions, and the pages of the glyph atlas.

use std::cmp::max;

use oxblood_core::{AtlasPatch, ImageChange, ImageId};

use super::api as vk;
use super::gpu::{COLOR_PAGES, FIRST_IMAGE, GRAY_PAGES, Garbage, MAX_PAGES, State, TABLE_SIZE, Texture};
use super::memory::Buffer;
use super::render::Constants;
use super::shaders::{BLUR_VS, MIPS_PS};
use super::{Error, Gpu};

/// Every level takes a place in the table until the card has made it. With fewer left than this the frame is sent in
/// parts, so there are always some for layers.
const SPARE: usize = 256;

/// Width and height of a page of the atlas
const PAGE: u32 = 2048;

impl Gpu {
    /// Turns on smaller versions of pictures, so that they look good when they're shown smaller than they are. An app
    /// that shows pictures calls this once. Only this names the shader, so others don't contain it.
    pub fn use_images(&mut self) {
        self.mips_ps = MIPS_PS;
        self.pass_vs = BLUR_VS;
    }

    /// Whether it can be shown: the size, the number of bytes and the id.
    fn is_fine(&self, id: ImageId, w: u32, h: u32, bytes: usize) -> bool {
        let most = self.device().most_pixels;
        (1..=most).contains(&w)
            && (1..=most).contains(&h)
            && bytes >= picture_size(w, h)
            && (1..TABLE_SIZE - FIRST_IMAGE).contains(&id.n)
    }

    /// The frame's new, changed and dropped pictures. All their pixels go through one buffer.
    pub(super) fn change_images(&mut self, changes: &[ImageChange]) -> Result<(), Error> {
        let sizes = changes.iter().map(|c| match c {
            ImageChange::Add { id, w, h, rgba } if self.is_fine(*id, *w, *h, rgba.len()) => picture_size(*w, *h),
            _ => 0,
        });
        let size = sizes.sum();
        self.frame.pictures_used = 0;
        if size > 0 {
            self.frame.pictures = self.make_buffer(size, vk::BUFFER_COPY_SOURCE, false)?;
            self.retire(Garbage::Buffer(self.frame.pictures));
        }
        for c in changes {
            self.change_image(c)?;
        }
        Ok(())
    }

    fn change_image(&mut self, change: &ImageChange) -> Result<(), Error> {
        match change {
            ImageChange::Add { id, w, h, rgba } => {
                if self.is_fine(*id, *w, *h, rgba.len()) {
                    self.place_image(id.n, *w, *h)?;
                    self.upload_image(id.n as usize, rgba)?;
                }
            }
            ImageChange::Drop(id) => {
                if self.images.get(id.n as usize).is_some_and(|t| t.image != vk::Image::NULL) {
                    self.retire_image(id.n as usize);
                }
            }
        }
        Ok(())
    }

    fn retire_image(&mut self, i: usize) {
        let old = std::mem::take(&mut self.images[i]);
        self.retire(Garbage::Texture(old));
    }

    /// An empty texture for a picture, or the one it has if that fits.
    fn place_image(&mut self, n: u32, w: u32, h: u32) -> Result<(), Error> {
        let i = n as usize;
        let slot = FIRST_IMAGE + n;
        if self.images.len() <= i {
            self.images.resize(i + 1, Texture::default());
        }
        let mut used = self.images[i].image != vk::Image::NULL;
        if used && self.images[i].w == w && self.images[i].h == h {
            return Ok(());
        }
        // An app that changes a picture drops it and gets the same id again, so its texture often fits
        let again = self.retired.iter().enumerate().find_map(|(at, r)| match r.what {
            Garbage::Texture(t) if t.slot == slot && t.w == w && t.h == h && r.fence > self.fence_value => {
                Some((at, t))
            }
            _ => None,
        });
        if let Some((at, t)) = again {
            self.images[i] = t;
            self.retired.swap_remove(at);
            return Ok(());
        }
        if used {
            self.retire_image(i);
        }
        let had_slot = |what: &Garbage| matches!(what, Garbage::Texture(t) if t.slot == slot);
        used |= self.retired.iter().any(|r| had_slot(&r.what));
        if used {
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
        if self.mips_ps.is_empty() {
            self.frame.drawn.needs_images += 1;
        } else {
            mips = max(w, h).ilog2() + 1;
        }
        let mut t = self.make_image(w, h, mips, vk::RGBA8, false)?;
        t.slot = slot;
        self.describe(t.view, slot);
        self.images[i] = t;
        Ok(())
    }

    /// Copies pixels into a picture, premultiplied, and makes its smaller versions.
    fn upload_image(&mut self, i: usize, rgba: &[u8]) -> Result<(), Error> {
        let t = self.images[i];
        let size = picture_size(t.w, t.h);
        let at = self.frame.pictures_used;
        self.frame.pictures_used += size;
        assert!(self.frame.pictures_used <= self.frame.pictures.size);
        // SAFETY: the buffer is this big, it's mapped, and nothing else has this part of it
        let to = unsafe { std::slice::from_raw_parts_mut(self.frame.pictures.mapped.add(at), size) };
        premultiply(&rgba[..size], to);
        self.barrier(&t, State::CopyDest);
        let what = vk::BufferImageCopy { at: at as u64, w: t.w, h: t.h, ..vk::BufferImageCopy::DEFAULT };
        self.copy_pixels(self.frame.pictures, &t, &what);
        self.barrier(&Texture { state: State::CopyDest, ..t }, State::Read);
        self.images[i].state = State::Read;
        if t.mips > 1 {
            self.make_mips(&t)?;
        }
        Ok(())
    }

    fn copy_pixels(&self, from: Buffer, to: &Texture, what: &vk::BufferImageCopy) {
        let d = self.device();
        // SAFETY: the list is being recorded, outside of a pass, and `to` is in the state for it. Callers made sure that
        // what's copied is inside of both.
        unsafe {
            (d.fns.cmd_copy_buffer_to_image)(self.list, from.object, to.image, vk::LAYOUT_COPY_DEST, 1, what);
        }
    }

    /// Fills every level from the one above it. All levels can be read before and after.
    fn make_mips(&mut self, t: &Texture) -> Result<(), Error> {
        if self.free_slots.len() + ((FIRST_IMAGE - self.next_slot) as usize) < SPARE {
            self.send_part()?;
        }
        if self.pipelines.mips == vk::Pipeline::NULL {
            self.pipelines.mips = self.make_pipeline(self.pass_vs, self.mips_ps, vk::RGBA8, vk::REPLACE)?;
        }
        let part = |first_mip| vk::ImageSubresourceRange { first_mip, mips: 1, ..vk::ImageSubresourceRange::DEFAULT };
        let size = |level: u32| (max(t.w >> level, 1), max(t.h >> level, 1));
        for level in 1..t.mips {
            let (sw, sh) = size(level - 1);
            let (w, h) = size(level);
            // Only for this frame. What's made is retired at once, so that a failure loses nothing.
            let from = self.make_view(t, part(level - 1))?;
            self.retire(Garbage::Texture(Texture { view: from, ..Texture::default() }));
            let slot = self.take_slot()?;
            self.retire(Garbage::Texture(Texture { slot, ..Texture::default() }));
            self.describe(from, slot);
            let to = self.make_view(t, part(level))?;
            self.retire(Garbage::Texture(Texture { view: to, ..Texture::default() }));
            let framebuffer = self.make_framebuffer(to, vk::RGBA8, w, h)?;
            self.retire(Garbage::Texture(Texture { framebuffer, ..Texture::default() }));

            self.change_part(t.image, part(level), State::Read, State::Target);
            self.set_target(framebuffer, vk::RGBA8, w, h);
            self.set_pipeline(self.pipelines.mips);
            self.set_constants(&Constants {
                first: slot,
                gamma: [sw as f32, sh as f32, sw as f32 / w as f32, sh as f32 / h as f32],
                ..Constants::DEFAULT
            });
            self.draw_uncounted(3, 1);
            self.change_part(t.image, part(level), State::Target, State::Read);
        }
        Ok(())
    }

    // ---- The glyph atlas ----

    /// Copies new glyphs into their pages. `at` is where in `buffer` is room.
    pub(super) fn put_glyphs(&mut self, patches: &[AtlasPatch], buffer: Buffer, at: usize) -> Result<(), Error> {
        if patches.is_empty() {
            return Ok(());
        }
        for p in patches {
            self.need_page(p.color, p.page)?;
        }
        self.pages_state(State::CopyDest);
        let mut place = at;
        for p in patches {
            let bytes = patch_bytes_exact(p);
            let fits = p.x + p.w <= PAGE && p.y + p.h <= PAGE && p.page < MAX_PAGES && p.pixels.len() >= bytes;
            if p.w == 0 || p.h == 0 || !fits {
                continue;
            }
            assert!(place + bytes <= buffer.size);
            // SAFETY: there's room for it, and the buffer is mapped
            unsafe { buffer.mapped.add(place).copy_from_nonoverlapping(p.pixels.as_ptr(), bytes) };
            let pages = if p.color { &self.color } else { &self.gray };
            let what = vk::BufferImageCopy {
                at: place as u64,
                x: p.x as i32,
                y: p.y as i32,
                w: p.w,
                h: p.h,
                ..vk::BufferImageCopy::DEFAULT
            };
            self.copy_pixels(buffer, &pages[p.page as usize], &what);
            place += patch_size(p);
        }
        self.pages_state(State::Read);
        Ok(())
    }

    /// Pages are empty at first.
    fn need_page(&mut self, color: bool, page: u32) -> Result<(), Error> {
        if page >= MAX_PAGES {
            return Ok(());
        }
        let (format, first) = if color { (vk::BGRA8, COLOR_PAGES) } else { (vk::R8, GRAY_PAGES) };
        loop {
            let pages = if color { &self.color } else { &self.gray };
            let count = pages.len() as u32;
            if count > page {
                return Ok(());
            }
            let mut t = self.make_image(PAGE, PAGE, 1, format, false)?;
            self.clear_new(&mut t);
            t.slot = first + count;
            self.describe(t.view, t.slot);
            let pages = if color { &mut self.color } else { &mut self.gray };
            pages.push(t);
        }
    }

    fn pages_state(&mut self, state: State) {
        for i in 0..self.gray.len() {
            let t = self.gray[i];
            self.barrier(&t, state);
            self.gray[i].state = state;
        }
        for i in 0..self.color.len() {
            let t = self.color[i];
            self.barrier(&t, state);
            self.color[i].state = state;
        }
    }
}

fn picture_size(w: u32, h: u32) -> usize {
    w as usize * h as usize * 4
}

/// `to` is as long as `from`.
pub(super) fn premultiply(from: &[u8], to: &mut [u8]) {
    for (from, to) in from.as_chunks::<4>().0.iter().zip(to.as_chunks_mut::<4>().0) {
        let [r, g, b, a] = *from;
        let times = |x: u8| ((u32::from(x) * u32::from(a) + 127) / 255) as u8;
        *to = if a == 255 { *from } else { [times(r), times(g), times(b), a] };
    }
}

fn patch_bytes_exact(p: &AtlasPatch) -> usize {
    p.w as usize * p.h as usize * if p.color { 4 } else { 1 }
}

/// Copies out of a buffer begin at a multiple of a texel, and 16 is quick everywhere
fn patch_size(p: &AtlasPatch) -> usize {
    patch_bytes_exact(p).next_multiple_of(16)
}

pub(super) fn patch_bytes(patches: &[AtlasPatch]) -> usize {
    patches.iter().map(patch_size).sum()
}
