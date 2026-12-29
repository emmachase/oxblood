//! Where rasterized glyphs are on the GPU: pages of shelves, each shelf a row of glyphs of about the same height.
//! What wasn't used for longest makes room.

use crate::*;

pub(crate) const ATLAS_PAGE: u32 = 2048;

/// For each of the two kinds, coverage and color
pub(crate) const ATLAS_PAGES: u32 = 4;

/// A shelf nobody used for this many paints goes before a new page is made
pub(crate) const ATLAS_IDLE: u64 = 240;

/// Sizes in the key are in sixteenths of a pixel.
pub(crate) const GLYPH_STEPS: f32 = 16.0;

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct GlyphSlot {
        pub(crate) key: u64 = 0,
        /// x | y << 16 and w | h << 16 in texels, as [`Shape::Glyph`] wants them
        pub(crate) at: u32 = 0,
        pub(crate) size: u32 = 0,
        pub(crate) w: f32 = 0.0,
        pub(crate) h: f32 = 0.0,
        /// From the origin to the top left pixel
        pub(crate) left: f32 = 0.0,
        pub(crate) top: f32 = 0.0,
        /// How much larger than rasterized it has to be drawn
        pub(crate) grow: f32 = 1.0,
        pub(crate) page: u32 = 0,
        pub(crate) color: bool = false,
        /// NIL for glyphs with nothing to see, like a space
        pub(crate) shelf: u32 = NIL,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Shelf {
    pub(crate) page: u32,
    pub(crate) color: bool,
    pub(crate) y: u32,
    pub(crate) h: u32,
    /// How high the glyphs are that go there now, less than `h` when it was made for higher ones
    pub(crate) tall: u32,
    /// Where the next glyph goes
    pub(crate) x: u32,
    /// The paint it was last used in
    pub(crate) used: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AtlasPage {
    pub(crate) color: bool,
    pub(crate) next_y: u32,
}

defaults! {
    #[derive(Clone, Debug)]
    pub(crate) struct Atlas {
        /// From key to slot, open addressing. 0 is an empty place.
        pub(crate) keys: Vec<u64> = Vec::new(),
        pub(crate) places: Vec<u32> = Vec::new(),
        pub(crate) slots: Vec<GlyphSlot> = Vec::new(),
        pub(crate) free: Vec<u32> = Vec::new(),
        pub(crate) shelves: Vec<Shelf> = Vec::new(),
        pub(crate) pages: Vec<AtlasPage> = Vec::new(),
        /// Counts paints
        pub(crate) now: u64 = 0,
        /// Smaller in tests
        pub(crate) side: u32 = ATLAS_PAGE,
        pub(crate) max_pages: u32 = ATLAS_PAGES,
        /// What the renderer has to upload
        pub(crate) patches: Vec<AtlasPatch> = Vec::new(),
        pub(crate) image: GlyphImage = GlyphImage::DEFAULT,
    }
}

/// `px16` is the size in sixteenths of a pixel, below 8192, `sub` the quarter of a pixel, and `font` below 2^28.
#[inline]
pub(crate) fn glyph_key(font: u32, glyph: u32, px16: u32, sub: u32) -> u64 {
    (u64::from(font) << 36) | (u64::from(glyph) << 15) | (u64::from(px16) << 2) | u64::from(sub)
}

#[inline]
fn atlas_hash(key: u64) -> usize {
    let h = key.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (h ^ (h >> 32)) as usize
}

/// The pixels with an empty frame around them.
fn framed(image: &GlyphImage) -> Vec<u8> {
    let bytes = if image.color { 4 } else { 1 };
    let w = image.w as usize * bytes;
    let h = image.h as usize;
    let stride = w + 2 * bytes;
    let mut out = vec![0; stride * (h + 2)];
    for (to, from) in out.chunks_exact_mut(stride).skip(1).zip(image.pixels[..w * h].chunks_exact(w)) {
        to[bytes..bytes + w].copy_from_slice(from);
    }
    out
}

impl Atlas {
    pub(crate) fn forget(&mut self) {
        self.keys.clear();
        self.places.clear();
        self.slots.clear();
        self.free.clear();
        self.shelves.clear();
        self.pages.clear();
        self.patches.clear();
    }

    /// The slot of a glyph, rasterized if it's new. NIL when there's no room for it in this frame.
    #[inline]
    pub(crate) fn glyph(&mut self, fonts: &dyn Fonts, font: u32, glyph: u32, px16: u32, sub: u32) -> u32 {
        let slot = self.find(glyph_key(font, glyph, px16, sub));
        if slot == NIL {
            return self.add(fonts, font, glyph, px16, sub);
        }
        let shelf = self.slots[slot as usize].shelf;
        if shelf != NIL {
            self.shelves[shelf as usize].used = self.now;
        }
        slot
    }

    #[inline]
    pub(crate) fn find(&self, key: u64) -> u32 {
        let n = self.keys.len();
        if n == 0 {
            return NIL;
        }
        let mut i = atlas_hash(key) & (n - 1);
        while self.keys[i] != 0 {
            if self.keys[i] == key {
                return self.places[i];
            }
            i = (i + 1) & (n - 1);
        }
        NIL
    }

    #[inline(never)]
    fn add(&mut self, fonts: &dyn Fonts, font: u32, glyph: u32, px16: u32, sub: u32) -> u32 {
        let mut image = GlyphImage { pixels: std::mem::take(&mut self.image.pixels), ..GlyphImage::DEFAULT };
        let mut grow = 1.0;
        loop {
            image.scale = 1.0;
            image.pixels.clear();
            fonts.raster(font, glyph, px16 as f32 / GLYPH_STEPS / grow, sub, &mut image);
            // Some ligatures are as wide as a sentence: smaller until it fits on a page
            if (image.w + 2 <= self.side && image.h + 2 <= self.side) || grow > 64.0 {
                break;
            }
            grow *= 2.0;
        }
        let slot = self.place(&image, glyph_key(font, glyph, px16, sub), grow * image.scale);
        self.image = image;
        let Some(slot) = slot else { return NIL };
        let index = if let Some(i) = self.free.pop() {
            self.slots[i as usize] = slot;
            i
        } else {
            self.slots.push(slot);
            (self.slots.len() - 1) as u32
        };
        if self.slots.len() * 2 > self.keys.len() {
            self.index_all();
        } else {
            self.index_one(slot.key, index);
        }
        index
    }

    /// Finds room for a picture and hands it to the renderer. None when there's no room.
    fn place(&mut self, image: &GlyphImage, key: u64, grow: f32) -> Option<GlyphSlot> {
        let mut slot = GlyphSlot {
            key,
            w: image.w as f32,
            h: image.h as f32,
            left: image.left as f32,
            top: image.top as f32,
            grow,
            color: image.color,
            ..GlyphSlot::DEFAULT
        };
        if image.w == 0 || image.h == 0 {
            return Some(slot);
        }
        // One pixel of nothing all around, so neighbors don't shine in when it's drawn scaled
        let w = image.w + 2;
        let h = image.h + 2;
        if w > self.side || h > self.side {
            return None;
        }
        slot.shelf = self.room(w, h, image.color);
        if slot.shelf == NIL {
            return None;
        }
        let shelf = &mut self.shelves[slot.shelf as usize];
        let Shelf { x, y, page, .. } = *shelf;
        shelf.x += w;
        shelf.used = self.now;
        slot.page = page;
        slot.at = (x + 1) | ((y + 1) << 16);
        slot.size = image.w | (image.h << 16);
        self.patches.push(AtlasPatch { color: image.color, page, x, y, w, h, pixels: framed(image) });
        Some(slot)
    }

    fn index_one(&mut self, key: u64, slot: u32) {
        let n = self.keys.len();
        let mut i = atlas_hash(key) & (n - 1);
        while self.keys[i] != 0 {
            i = (i + 1) & (n - 1);
        }
        self.keys[i] = key;
        self.places[i] = slot;
    }

    /// Builds the table again, at most a quarter full.
    fn index_all(&mut self) {
        let n = (self.slots.len() * 4).next_power_of_two().max(1024);
        self.keys.clear();
        self.keys.resize(n, 0);
        self.places.clear();
        self.places.resize(n, 0);
        for i in 0..self.slots.len() {
            let key = self.slots[i].key;
            if key != 0 {
                self.index_one(key, i as u32);
            }
        }
    }

    /// A shelf with room for `w` x `h`, made or cleared when there's none.
    fn room(&mut self, w: u32, h: u32, color: bool) -> u32 {
        // Heights in steps, so glyphs of nearly the same height share
        let step = if h <= 32 {
            4
        } else if h <= 96 {
            8
        } else {
            32
        };
        let tall = h.next_multiple_of(step).min(self.side);
        if let Some(i) = self.shelves.iter().position(|s| s.color == color && s.tall == tall && s.x + w <= self.side) {
            return i as u32;
        }
        let fresh = self.new_shelf(tall, color);
        if fresh != NIL {
            return fresh;
        }
        let idle = self.oldest_shelf(tall, color, tall * 2, self.now.saturating_sub(ATLAS_IDLE));
        if idle != NIL {
            self.clear_shelf(idle, tall);
            return idle;
        }
        let made = self.pages.iter().filter(|p| p.color == color).count();
        if made < self.max_pages as usize {
            self.pages.push(AtlasPage { color, next_y: 0 });
            return self.new_shelf(tall, color);
        }
        let old = self.oldest_shelf(tall, color, self.side, self.now);
        if old != NIL {
            self.clear_shelf(old, tall);
            return old;
        }
        // Only shelves that are too low: a whole page then, if nothing of it was used in this frame
        for page in 0..self.pages.len() {
            if self.pages[page].color == color && self.clear_page(page) {
                return self.new_shelf(tall, color);
            }
        }
        NIL
    }

    fn new_shelf(&mut self, h: u32, color: bool) -> u32 {
        let Some(i) = self.pages.iter().position(|p| p.color == color && p.next_y + h <= self.side) else { return NIL };
        let y = self.pages[i].next_y;
        self.pages[i].next_y += h;
        let shelf = Shelf { page: self.page_number(i), color, y, h, tall: h, x: 0, used: self.now };
        if let Some(gone) = self.shelves.iter().position(|s| s.h == 0) {
            self.shelves[gone] = shelf;
            return gone as u32;
        }
        self.shelves.push(shelf);
        (self.shelves.len() - 1) as u32
    }

    /// Pages of a kind count from 0, as the renderer sees them.
    fn page_number(&self, index: usize) -> u32 {
        let color = self.pages[index].color;
        self.pages[..index].iter().filter(|p| p.color == color).count() as u32
    }

    /// The shelf at least `h` and at most `most` high that was unused for longest, last used before `before`.
    fn oldest_shelf(&self, h: u32, color: bool, most: u32, before: u64) -> u32 {
        let fits = |s: &Shelf| s.color == color && s.h >= h && s.h <= most && s.used < before;
        let oldest = self.shelves.iter().enumerate().filter(|(_, s)| fits(s)).min_by_key(|(_, s)| s.used);
        oldest.map_or(NIL, |(i, _)| i as u32)
    }

    /// Empties a shelf for glyphs of another height.
    fn clear_shelf(&mut self, shelf: u32, tall: u32) {
        self.drop_glyphs(shelf);
        let s = &mut self.shelves[shelf as usize];
        s.x = 0;
        s.tall = tall;
        s.used = self.now;
    }

    /// Empties a page, unless this frame uses it. Its shelves stay in the list with no height, so indices hold.
    fn clear_page(&mut self, index: usize) -> bool {
        let color = self.pages[index].color;
        let page = self.page_number(index);
        let on_page = |s: &Shelf| s.color == color && s.page == page && s.h > 0;
        if self.shelves.iter().any(|s| on_page(s) && s.used >= self.now) {
            return false;
        }
        for i in 0..self.shelves.len() {
            if on_page(&self.shelves[i]) {
                self.clear_shelf(i as u32, 0);
                self.shelves[i].h = 0;
            }
        }
        self.pages[index].next_y = 0;
        true
    }

    /// Forgets the glyphs on a shelf.
    fn drop_glyphs(&mut self, shelf: u32) {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.key != 0 && slot.shelf == shelf {
                *slot = GlyphSlot::DEFAULT;
                self.free.push(i as u32);
            }
        }
        self.index_all();
    }
}

#[cfg(test)]
mod tests;
