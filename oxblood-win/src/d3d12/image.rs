//! Pictures with their smaller versions, and the pages of the glyph atlas.

use std::cmp::max;

use oxblood_core::{AtlasPatch, ImageChange};

use super::api as dx;
use super::api::State;
use super::gpu::{COLOR_PAGES, FIRST_IMAGE, GRAY_PAGES, Garbage, MAX_PAGES, TABLE_SIZE, Texture, VIEWS};
use super::memory::{PITCH, Upload};
use super::render::{Constants, ROWS};
use super::shaders::{BLUR_VS, MIPS_PS};
use super::{Failed, Gpu};

/// The biggest side Direct3D can do
pub(super) const MOST_PIXELS: u32 = 16384;

/// Every level takes a place in both tables until the card has made it. With fewer left than this the frame is sent in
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

    pub(super) fn change_image(&mut self, change: &ImageChange) -> Result<(), Failed> {
        match change {
            ImageChange::Add { id, w, h, rgba } => {
                let fits = (1..=MOST_PIXELS).contains(w)
                    && (1..=MOST_PIXELS).contains(h)
                    && rgba.len() >= *w as usize * *h as usize * 4
                    && (1..TABLE_SIZE - FIRST_IMAGE).contains(&id.n);
                if fits {
                    self.place_image(id.n, *w, *h)?;
                    self.upload_image(id.n as usize, rgba)?;
                }
            }
            ImageChange::Drop(id) => self.retire_image(id.n as usize),
        }
        Ok(())
    }

    fn retire_image(&mut self, i: usize) {
        if let Some(old) = self.images.get_mut(i).and_then(Option::take) {
            self.retire(Garbage::Texture(old));
        }
    }

    /// An empty texture for a picture, or the one it has if that fits.
    fn place_image(&mut self, n: u32, w: u32, h: u32) -> Result<(), Failed> {
        let i = n as usize;
        let slot = FIRST_IMAGE + n;
        if self.images.len() <= i {
            self.images.resize_with(i + 1, || None);
        }
        let fits = |t: &Texture| t.w == w && t.h == h;
        let mut used = self.images[i].is_some();
        if self.images[i].as_ref().is_some_and(fits) {
            return Ok(());
        }
        // An app that changes a picture drops it and gets the same id again, so its texture often fits
        let fence = self.fence_value;
        let mut again = self
            .retired
            .extract_if(.., |r| r.fence > fence && matches!(&r.what, Garbage::Texture(t) if t.slot == slot && fits(t)));
        if let Some(Garbage::Texture(t)) = again.next().map(|r| r.what) {
            self.images[i] = Some(t);
            return Ok(());
        }
        drop(again);
        self.retire_image(i);
        used |= self.retired.iter_mut().any(|r| r.place_of(slot).is_some());
        if used {
            // The table mustn't change while the last frame reads it. This is rare, so waiting is fine.
            self.wait_for(self.fence_value)?;
            for place in self.retired.iter_mut().filter_map(|r| r.place_of(slot)) {
                *place = 0;
            }
        }
        let mut mips = 1;
        if self.mips_ps.is_empty() {
            self.frame.drawn.needs_images += 1;
        } else {
            mips = max(w, h).ilog2() + 1;
        }
        let mut t = self.make_image(w, h, mips, dx::RGBA8, false)?;
        t.slot = slot;
        self.describe(&t);
        self.images[i] = Some(t);
        Ok(())
    }

    /// Copies pixels into a picture, premultiplied, and makes its smaller versions.
    fn upload_image(&mut self, i: usize, rgba: &[u8]) -> Result<(), Failed> {
        let Some(t) = &self.images[i] else { return Ok(()) };
        let (row, mips) = (t.w as usize * 4, t.mips);
        let pitch = row.next_multiple_of(PITCH);
        let buffer = Upload::new(self.device(), pitch * t.h as usize)?;
        let mut line = vec![0; row];
        for (y, from) in rgba.chunks_exact(row).take(t.h as usize).enumerate() {
            premultiply(from, &mut line);
            buffer.write(y * pitch, &line);
        }
        let d = self.device();
        d.barrier(&t.object, t.state, State::COPY_DEST);
        d.copy(&t.place(), [0, 0], &rows_in(&buffer, 0, t.format, t.w, t.h), &t.whole());
        d.barrier(&t.object, State::COPY_DEST, State::READ);
        self.retire(Garbage::Buffer { _object: buffer.object });
        if let Some(t) = &mut self.images[i] {
            t.state = State::READ;
        }
        if mips > 1 { self.make_mips(i) } else { Ok(()) }
    }

    fn is_short(&self) -> bool {
        self.free_slots.len() + ((FIRST_IMAGE - self.next_slot) as usize) < SPARE
            || self.free_views.len() + ((VIEWS - self.next_view) as usize) < SPARE
    }

    /// Fills every level of a picture from the one above it. All levels can be read before and after.
    fn make_mips(&mut self, i: usize) -> Result<(), Failed> {
        if self.is_short() {
            self.send_part()?;
        }
        if self.pipelines.mips.is_none() {
            let made = self.device().make_pipeline(self.pass_vs, self.mips_ps, dx::RGBA8, dx::REPLACE)?;
            self.pipelines.mips = Some(made);
        }
        self.device().set_pipeline(self.pipelines.mips.as_ref());
        self.device().list.ia_set_primitive_topology(dx::TRIANGLES);
        let mips = self.images[i].as_ref().map_or(1, |t| t.mips);
        for level in 1..mips {
            let slot = self.take_slot()?;
            let view = match self.take_view() {
                Ok(view) => view,
                Err(e) => {
                    self.free_slots.push(slot);
                    return Err(e);
                }
            };
            self.retire(Garbage::Places { slot, view });
            let Some(t) = &self.images[i] else { return Ok(()) };
            let size = |level: u32| (max(t.w >> level, 1), max(t.h >> level, 1));
            let (sw, sh) = size(level - 1);
            let (w, h) = size(level);
            let d = self.device();
            let from = dx::ShaderResourceViewDesc { first_mip: level - 1, ..dx::ShaderResourceViewDesc::DEFAULT };
            d.describe(&t.object, slot, &from);
            d.describe_target(
                &t.object,
                view,
                &dx::RenderTargetViewDesc { mip: level, ..dx::RenderTargetViewDesc::DEFAULT },
            );
            d.barrier_of_part(&t.object, level, State::READ, State::TARGET);
            d.set_target(view, w, h);
            d.set_constants(&Constants {
                first: slot,
                gamma: [sw as f32, sh as f32, sw as f32 / w as f32, sh as f32 / h as f32],
                ..Constants::DEFAULT
            });
            d.draw(3, 1);
            d.barrier_of_part(&t.object, level, State::TARGET, State::READ);
        }
        Ok(())
    }

    // ---- The glyph atlas ----

    /// Copies new glyphs into their pages. `at` is where in the frame's memory is room.
    pub(super) fn put_glyphs(&mut self, patches: &[AtlasPatch], at: usize) -> Result<(), Failed> {
        if patches.is_empty() {
            return Ok(());
        }
        for p in patches {
            self.need_page(p.color, p.page)?;
        }
        self.pages_state(State::COPY_DEST);
        let buffer = self.flights[self.flight].records();
        let mut place = at;
        for p in patches {
            let row = patch_row(p);
            let fits =
                p.x + p.w <= PAGE && p.y + p.h <= PAGE && p.page < MAX_PAGES && p.pixels.len() >= row * p.h as usize;
            if p.w == 0 || p.h == 0 || !fits {
                continue;
            }
            for (y, line) in p.pixels.chunks_exact(row).take(p.h as usize).enumerate() {
                buffer.write(place + y * row.next_multiple_of(PITCH), line);
            }
            let t = &(if p.color { &self.color } else { &self.gray })[p.page as usize];
            let part = dx::Box3 { r: p.w, b: p.h, ..dx::Box3::DEFAULT };
            self.device().copy(&t.place(), [p.x, p.y], &rows_in(buffer, place, t.format, p.w, p.h), &part);
            place += patch_size(p);
        }
        self.pages_state(State::READ);
        Ok(())
    }

    /// New pages are empty, because new textures are.
    fn need_page(&mut self, color: bool, page: u32) -> Result<(), Failed> {
        if page >= MAX_PAGES {
            return Ok(());
        }
        let (format, first) = if color { (dx::BGRA8, COLOR_PAGES) } else { (dx::R8, GRAY_PAGES) };
        loop {
            let count = if color { &self.color } else { &self.gray }.len() as u32;
            if count > page {
                return Ok(());
            }
            let mut t = self.make_image(PAGE, PAGE, 1, format, false)?;
            t.slot = first + count;
            self.describe(&t);
            if color { &mut self.color } else { &mut self.gray }.push(t);
        }
    }

    fn pages_state(&mut self, state: State) {
        for t in self.gray.iter().chain(&self.color) {
            self.device().barrier(&t.object, t.state, state);
        }
        for t in self.gray.iter_mut().chain(&mut self.color) {
            t.state = state;
        }
    }
}

/// `w` by `h` texels in a buffer from `at` on, whose rows begin [`PITCH`] apart
pub(super) fn rows_in(buffer: &Upload, at: usize, format: u32, w: u32, h: u32) -> dx::TextureCopyLocation {
    let texel = if format == dx::R8 { 1 } else { 4 };
    let pitch = (w as usize * texel).next_multiple_of(PITCH) as u32;
    let resource = &raw const *buffer.object;
    dx::TextureCopyLocation { resource, kind: 1, offset: at as u64, format, w, h, depth: 1, pitch }
}

/// `to` is as long as `from`.
pub(super) fn premultiply(from: &[u8], to: &mut [u8]) {
    for (from, to) in from.as_chunks::<4>().0.iter().zip(to.as_chunks_mut::<4>().0) {
        let [r, g, b, a] = *from;
        let times = |x: u8| ((u32::from(x) * u32::from(a) + 127) / 255) as u8;
        *to = if a == 255 { *from } else { [times(r), times(g), times(b), a] };
    }
}

/// Bytes in a row of a patch
fn patch_row(p: &AtlasPatch) -> usize {
    p.w as usize * if p.color { 4 } else { 1 }
}

fn patch_size(p: &AtlasPatch) -> usize {
    (patch_row(p).next_multiple_of(PITCH) * p.h as usize).next_multiple_of(ROWS)
}

pub(super) fn patch_bytes(patches: &[AtlasPatch]) -> usize {
    patches.iter().map(patch_size).sum()
}
