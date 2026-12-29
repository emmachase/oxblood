//! Pictures, from pixels to the graphics card. Decoding files is the business of others.
//!
//! `let id = ui.images.add(w, h, move rgba)` once, then `ui.block(image: id, w: 200.0, h: 120.0)` in every frame.

use crate::*;

#[derive(Clone, Debug)]
pub enum ImageChange {
    /// Straight alpha, 4 bytes a pixel, rows without gaps. The renderer makes the smaller versions it needs.
    Add {
        id: ImageId,
        w: u32,
        h: u32,
        rgba: Vec<u8>,
    },
    Drop(ImageId),
}

defaults! {
    #[derive(Clone, Debug)]
    pub struct Picture {
        pub w: u32 = 0,
        pub h: u32 = 0,
        /// Kept in case the renderer loses its textures, unless the app would rather have the memory
        pub keep: bool = true,
        pub rgba: Vec<u8> = Vec::new(),
        pub alive: bool = false,
    }
}

options! {
    /// `keep: false` saves the memory of a second copy, see [`Ui::resend`].
    #[derive(Clone, Copy, Debug)]
    pub struct Keeping {
        pub keep: bool = true,
    }
}

defaults! {
    #[derive(Clone, Debug)]
    pub struct Images {
        /// By `ImageId.n`, where 0 isn't used
        pub all: Vec<Picture> = Vec::new(),
        pub free: Vec<u32> = Vec::new(),
        /// For the next [`Scene`]
        pub changes: Vec<ImageChange> = Vec::new(),
    }
}

/// As many can be there at once. The renderers have a table with places for this many.
pub(crate) const MOST_PICTURES: u32 = 15359;

impl Images {
    /// Takes the pixels as straight RGBA, `w * h * 4` bytes. With another number of bytes the result is 0, no picture, and
    /// also when 15,359 are there already.
    pub fn add(&mut self, w: u32, h: u32, rgba: Vec<u8>, how: Keeping) -> ImageId {
        todo!()
    }

    pub fn drop(&mut self, id: ImageId) {
        todo!()
    }

    pub fn has(&self, id: ImageId) -> bool {
        todo!()
    }

    /// In pixels, 0 when there's no such picture.
    pub fn size(&self, id: ImageId) -> Vec2 {
        todo!()
    }
}

impl Ui {
    /// The renderer has done what's in `scene.atlas` and `scene.images`. Hosts call it after every render that worked.
    pub fn sent(&mut self) {
        todo!()
    }

    /// The renderer lost its textures: every glyph and picture has to be sent again. Pictures added with `keep: false`
    /// are gone after it, which [`Images::has`] tells.
    pub fn resend(&mut self) {
        todo!()
    }
}
