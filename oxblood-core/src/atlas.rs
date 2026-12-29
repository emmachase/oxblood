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

impl Shelf {
    pub(crate) fn new(page: u32, color: bool, y: u32, h: u32, tall: u32) -> Self {
        Self { page, color, y, h, tall, x: 0, used: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AtlasPage {
    pub(crate) color: bool,
    pub(crate) next_y: u32,
}

impl AtlasPage {
    pub(crate) fn new(color: bool) -> Self {
        Self { color, next_y: 0 }
    }
}

defaults! {
    #[derive(Clone, Debug)]
    pub(crate) struct Atlas {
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
    todo!()
}

impl Atlas {
    pub(crate) fn forget(&mut self) {
        todo!()
    }

    /// The slot of a glyph, rasterized if it's new. NIL when there's no room for it in this frame.
    #[inline]
    pub(crate) fn glyph(&mut self, fonts: &dyn Fonts, font: u32, glyph: u32, px16: u32, sub: u32) -> u32 {
        todo!()
    }

    #[inline]
    pub(crate) fn find(&self, key: u64) -> u32 {
        todo!()
    }

    #[inline]
    pub(crate) fn add(&mut self, fonts: &dyn Fonts, font: u32, glyph: u32, px16: u32, sub: u32) -> u32 {
        todo!()
    }

    pub(crate) fn index_one(&mut self, key: u64, slot: u32) {
        todo!()
    }

    /// Builds the table again, at most a quarter full.
    pub(crate) fn index_all(&mut self) {
        todo!()
    }

    /// A shelf with room for `w` x `h`, made or cleared when there's none.
    pub(crate) fn room(&mut self, w: u32, h: u32, color: bool) -> u32 {
        todo!()
    }
}

#[inline]
pub(crate) fn least32(a: u32, b: u32) -> u32 {
    todo!()
}

impl Atlas {
    pub(crate) fn new_shelf(&mut self, h: u32, color: bool) -> u32 {
        todo!()
    }

    /// The shelf at least `h` and at most `most` high that was unused for longest, last used before `before`.
    pub(crate) fn oldest_shelf(&self, h: u32, color: bool, most: u32, before: usize) -> u32 {
        todo!()
    }

    /// Empties a shelf for glyphs of another height.
    pub(crate) fn clear_shelf(&mut self, shelf: u32, tall: u32) -> u32 {
        todo!()
    }

    /// Empties a page, unless this frame uses it. Its shelves stay in the list with no height, so indices hold.
    pub(crate) fn clear_page(&mut self, index: u32) -> bool {
        todo!()
    }

    pub(crate) fn drop_glyphs(&mut self, gone: impl FnMut(u32) -> bool) {
        todo!()
    }
}
