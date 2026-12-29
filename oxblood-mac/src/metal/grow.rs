//! A blur that grows with the distance from a shape: copies of the picture, each blurred evenly, that
//! shaders/grow.metal mixes for every pixel. Only the mixing depends on the shape, so a kept layer's copies are good
//! while that moves.

use oxblood_core::{Quad, Scene, WHITE, rect};

use super::api::{Format, Texture};
use super::blur::{Blurred, IntRect, source_constants};
use super::layers::on_grid;
use super::render::Layer;
use super::{Error, Gpu};
use crate::objc::Obj;

// Modes of shaders/blur.metal
const HALVE: u32 = 3;
const WIDEN: u32 = 4;
pub(super) const ONLY_COPY: u32 = 5;

/// Up to this sigma a Gaussian of the sharp picture is taken, as in shaders/grow.metal
const NEAR_BLUR: f32 = 1.25;
/// Enough for a sigma of 354
const MOST_COPIES: usize = 16;
/// Entries that such a blur adds to [`Scene::data`]: 1, and 3 each for the sharp picture and the copies
pub(super) const GROW_DATA: usize = 52;

/// The variance of copy `k`: every size, a power of 2 smaller, comes as it is and then blurred once more.
fn copy_variance(k: u32) -> f32 {
    let size = (1u32 << (k / 2 + 1)) as f32;
    size * size * (if k % 2 == 1 { 23.0 } else { 11.0 }) / 12.0 - 7.0 / 12.0
}

/// How many copies it takes for a sigma up to this
pub(super) fn copies_for(sigma: f32) -> u32 {
    if sigma <= NEAR_BLUR {
        return 0;
    }
    let mut n = 1;
    while n < MOST_COPIES as u32 && copy_variance(n - 1) < sigma * sigma {
        n += 1;
    }
    n
}

/// The grid the area has to lie on
pub(super) fn copies_step(count: u32) -> f32 {
    (1u32 << count.div_ceil(2)) as f32
}

/// What [`Pooled::sigma`](super::layers::Pooled) is for copy `k` of a kept layer
fn copy_mark(k: u32) -> f32 {
    -1.0 - k as f32
}

/// A texture and the pixel of the scene at its top left
#[derive(Clone, Copy)]
pub(super) struct Placed {
    pub(super) shown: Blurred,
    pub(super) x: i32,
    pub(super) y: i32,
}

impl Gpu {
    /// The arguments are those of [`Gpu::blur`].
    pub(super) fn make_copies(
        &mut self,
        from: &Texture,
        at: [i32; 2],
        there: IntRect,
        [w, h]: [i32; 2],
        count: u32,
    ) -> Result<Vec<Blurred>, Error> {
        let mut out = Vec::with_capacity(count as usize);
        if count == 0 {
            return Ok(out);
        }
        self.need_blur_pipeline()?;
        let mut c = source_constants(from, at, there, [w, h]);
        let mut source = from.clone();
        let mut last = Blurred { pool: 0, w, h, size: 1.0 };
        for k in 0..count {
            if k % 2 == 0 {
                // From the one before the last, which is as it came
                last = Blurred { size: last.size * 0.5, ..self.blur_pass(&source, c, HALVE, last.w / 2, last.h / 2)? };
                c = self.blurred_constants(last, 0.0);
                source = self.pooled(last.pool).texture.clone();
                out.push(last);
            } else {
                out.push(Blurred { size: last.size, ..self.blur_pass(&source, c, WIDEN, last.w, last.h)? });
            }
        }
        Ok(out)
    }

    /// The sharp picture in a texture of its own.
    pub(super) fn only_copy(
        &mut self,
        from: &Texture,
        at: [i32; 2],
        there: IntRect,
        [w, h]: [i32; 2],
    ) -> Result<Blurred, Error> {
        if self.pipelines.copy.is_none() {
            let made =
                self.device().make_pipeline(&self.blur_code.concat(), "pass_vs", "blur_ps", Format::Bgra8, false)?;
            self.pipelines.copy = Some(made);
        }
        self.blur_pass(from, source_constants(from, at, there, [w, h]), ONLY_COPY, w, h)
    }

    /// Copies what's painted so far where `q` is and up to `reach` pixels around it, since what's painted into can't be
    /// read too. `None` when nothing of it is seen.
    pub(super) fn copy_behind(&mut self, scene: &Scene, q: &Quad, reach: f32) -> Result<Option<Placed>, Error> {
        // One more for the pixels between
        let near = self.within_reach(scene, q, reach + 1.0);
        if near.is_empty() {
            return Ok(None);
        }
        let l = self.top_layer();
        let (x, y, w, h) = on_grid(near.x, near.y, near.right(), near.bottom(), 1.0);
        let from = self.layer_texture();
        let shown = self.only_copy(&from, [x - l.x, y - l.y], l.seen_from(x, y), [w, h])?;
        Ok(Some(Placed { shown, x, y }))
    }

    /// Paints a finished layer whose blur grows into the one below.
    pub(super) fn end_growing(&mut self, l: &Layer, pool: usize) -> Result<(), Error> {
        let count = copies_for(l.blur);
        let (x, y, w, h) = l.on_grid(copies_step(count));
        let mut copies = self.kept_copies(l, x, y, count);
        if copies.len() < count as usize {
            let from = self.pooled(pool).texture.clone();
            copies = self.make_copies(&from, [x - l.x, y - l.y], l.seen_from(x, y), [w, h], count)?;
            if l.keep != 0 {
                for (k, &copy) in (0..).zip(&copies) {
                    self.hold(copy, l.keep, x, y, copy_mark(k));
                }
            }
        }
        let i = self.add_quad(Quad {
            color: WHITE.alpha(l.opacity.min(1.0)).pack(),
            clip: l.clip,
            ..Quad::new(rect(l.x as f32, l.y as f32, l.w as f32, l.h as f32))
        });
        let shown = Blurred { pool, w: l.w, h: l.h, size: 1.0 };
        self.draw_growing(i, l.by, l.blur, false, Placed { shown, x: l.x, y: l.y }, &copies, [x, y])?;
        if l.keep != 0 {
            self.pooled_mut(pool).busy = true;
            for c in copies {
                self.pooled_mut(c.pool).busy = true;
            }
        }
        Ok(())
    }

    /// All copies from the last frame, or none.
    fn kept_copies(&mut self, l: &Layer, x: i32, y: i32, count: u32) -> Vec<Blurred> {
        let mut out = Vec::with_capacity(count as usize);
        for k in 0..count {
            let Some(i) = self.find_kept(l, x, y, copy_mark(k)) else { break };
            out.push(self.pooled(i).held);
        }
        if out.len() < count as usize {
            for c in out.drain(..) {
                let p = self.pooled_mut(c.pool);
                p.keep = 0;
                p.busy = false;
            }
        }
        out
    }

    /// Fills quad `i` with the blur and gives its textures back. All copies are at `at`.
    #[expect(clippy::too_many_arguments, reason = "all are different, and there are only two callers")]
    pub(super) fn draw_growing(
        &mut self,
        i: u32,
        by: u32,
        sigma: f32,
        over: bool,
        sharp: Placed,
        copies: &[Blurred],
        [x, y]: [i32; 2],
    ) -> Result<(), Error> {
        if self.pipelines.grow.is_none() {
            let made =
                self.device().make_pipeline(&self.grow_code.concat(), "main_vs", "grow_ps", Format::Bgra8, true)?;
            self.pipelines.grow = Some(made);
        }
        let numbers = self.add_data([by as f32, sigma, copies.len() as f32, if over { 1.0 } else { 0.0 }]);
        self.add_source(sharp);
        let mut read = [Obj::NIL; 1 + MOST_COPIES];
        read[0] = self.pooled(sharp.shown.pool).texture.obj();
        for (&shown, read) in copies.iter().zip(&mut read[1..]) {
            self.add_source(Placed { shown, x, y });
            *read = self.pooled(shown.pool).texture.obj();
        }
        self.bind_layer(None);
        let painter = self.painter();
        // SAFETY: the pool has all of them
        unsafe { painter.use_textures(&read[..1 + copies.len()]) };
        painter.set_pipeline(self.pipelines.grow.as_ref().expect("it was just made"));
        self.set_constants(self.constants(i, numbers));
        self.draw(4, 1);
        self.set_main_pipeline();
        self.pooled_mut(sharp.shown.pool).busy = false;
        for c in copies {
            self.pooled_mut(c.pool).busy = false;
        }
        Ok(())
    }

    /// Adds three entries that say what's where.
    pub(super) fn add_source(&mut self, Placed { shown, x, y }: Placed) {
        let t = &self.pooled(shown.pool).texture;
        let texture = [t.slot as f32, t.w as f32, t.h as f32, 0.0];
        self.add_data(texture);
        self.screen_mapping(shown, x, y);
    }
}
