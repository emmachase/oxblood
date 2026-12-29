//! Pictures, from pixels to the graphics card. Decoding files is the business of others.
//!
//! `let id = ui.images.add(w, h, rgba, Keeping::DEFAULT)` once, then `ui.block(style().image(id).w(200.0).h(120.0))` in every
//! frame.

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
        if w == 0 || h == 0 || rgba.len() as u64 != u64::from(w) * u64::from(h) * 4 {
            return ImageId { n: 0 };
        }
        if self.all.is_empty() {
            self.all.push(Picture::DEFAULT);
        }
        let n = match self.free.pop() {
            Some(n) => n,
            None => {
                let n = self.all.len() as u32;
                if n > MOST_PICTURES {
                    return ImageId { n: 0 };
                }
                self.all.push(Picture::DEFAULT);
                n
            }
        };
        let id = ImageId { n };
        self.all[n as usize] = Picture { w, h, keep: how.keep, rgba: Vec::new(), alive: true };
        self.changes.push(ImageChange::Add { id, w, h, rgba });
        id
    }

    pub fn drop(&mut self, id: ImageId) {
        if !self.has(id) {
            return;
        }
        self.all[id.n as usize] = Picture::DEFAULT;
        self.free.push(id.n);
        self.changes.push(ImageChange::Drop(id));
    }

    pub fn has(&self, id: ImageId) -> bool {
        self.all.get(id.n as usize).is_some_and(|p| p.alive)
    }

    /// In pixels, 0 when there's no such picture.
    pub fn size(&self, id: ImageId) -> Vec2 {
        if !self.has(id) {
            return Vec2::DEFAULT;
        }
        let p = &self.all[id.n as usize];
        Vec2 { x: p.w as f32, y: p.h as f32 }
    }
}

impl Ui {
    /// The renderer has done what's in `scene.atlas` and `scene.images`. Hosts call it after every render that worked.
    pub fn sent(&mut self) {
        self.scene.atlas.clear();
        self.scene.same = true;
        for change in self.scene.images.drain(..) {
            if let ImageChange::Add { id, rgba, .. } = change
                && self.images.has(id)
                && self.images.all[id.n as usize].keep
            {
                self.images.all[id.n as usize].rgba = rgba;
            }
        }
    }

    /// The renderer lost its textures: every glyph and picture has to be sent again. Pictures added with `keep: false`
    /// are gone after it, which [`Images::has`] tells.
    pub fn resend(&mut self) {
        self.forget_atlas();
        for n in 1..self.images.all.len() {
            let id = ImageId { n: n as u32 };
            let p = &mut self.images.all[n];
            if !p.alive || p.rgba.is_empty() {
                // Its pixels may be on their way already, or in a scene that wasn't drawn
                if !waits_in(&self.images.changes, id) && !waits_in(&self.scene.images, id) {
                    self.images.drop(id);
                }
                continue;
            }
            let rgba = std::mem::take(&mut p.rgba);
            self.images.changes.push(ImageChange::Add { id, w: p.w, h: p.h, rgba });
        }
    }
}

fn waits_in(changes: &[ImageChange], picture: ImageId) -> bool {
    changes.iter().any(|change| matches!(change, ImageChange::Add { id, .. } if *id == picture))
}
