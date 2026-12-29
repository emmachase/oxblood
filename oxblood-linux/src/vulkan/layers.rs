//! Layers with an opacity, a clip or a blur of their own, and blurring what's behind.

use oxblood_core::{Affine, Quad, Rect, Scene, Shape, WHITE, rect};

use super::blur::{Blurred, IntRect, LEAST_BLUR, blur_plan};
use super::gpu::{Garbage, State, Texture};
use super::grow::{Placed, copies_for, copies_step};
use super::render::{Layer, LayerKind};
use super::{Error, Gpu, api as vk};

/// A texture for layers and blurs, kept for the next frames.
#[derive(Clone, Copy)]
pub(super) struct Pooled {
    pub(super) texture: Texture,
    pub(super) busy: bool,
    /// Frames since it was used
    idle: u32,
    /// Not 0 for the content of a layer that may be used again, see [`Step::Begin`](oxblood_core::Step)
    pub(super) keep: u64,
    /// How much it was blurred, and where on the screen it is
    sigma: f32,
    pub(super) held: Blurred,
    x: i32,
    y: i32,
}

impl Pooled {
    fn new(texture: Texture) -> Self {
        let held = Blurred { pool: 0, w: 0, h: 0, size: 1.0 };
        Self { texture, busy: false, idle: 0, keep: 0, sigma: 0.0, held, x: 0, y: 0 }
    }

    /// Whether there's a texture in this place
    fn exists(&self) -> bool {
        self.texture.image != vk::Image::NULL
    }
}

/// Frames until a texture nobody uses is freed
const POOL_PATIENCE: u32 = 60;

/// `SCREEN` in shaders/common.hlsl
const ON_SCREEN: u32 = 0x80000000;

/// Rounds a rectangle out to multiples of `to` pixels: left, top, width, height.
pub(super) fn on_grid(x0: f32, y0: f32, x1: f32, y1: f32, to: f32) -> (i32, i32, i32, i32) {
    let x = (x0 / to).floor() * to;
    let y = (y0 / to).floor() * to;
    (x as i32, y as i32, ((x1 / to).ceil() * to - x) as i32, ((y1 / to).ceil() * to - y) as i32)
}

impl Layer {
    pub(super) fn on_grid(&self, to: f32) -> (i32, i32, i32, i32) {
        on_grid(self.x as f32, self.y as f32, (self.x + self.w) as f32, (self.y + self.h) as f32, to)
    }

    /// Where it is relative to a point
    pub(super) fn seen_from(&self, x: i32, y: i32) -> IntRect {
        IntRect { l: self.x - x, t: self.y - y, r: self.x - x + self.w, b: self.y - y + self.h }
    }
}

impl Gpu {
    /// A texture of at least this size, whose content is whatever was in it.
    pub(super) fn take_pooled(&mut self, w: u32, h: u32, format: u32) -> Result<usize, Error> {
        let mut best = None;
        let mut least = u64::MAX;
        // Holding on to a much bigger one is worse than making a fitting one once
        let most = u64::from(w) * u64::from(h) * 4 + 65536;
        for (i, p) in self.layers.iter().enumerate() {
            let t = &p.texture;
            let area = u64::from(t.w) * u64::from(t.h);
            if p.busy || !p.exists() || t.format != format || t.w < w || t.h < h || area > most {
                continue;
            }
            if area < least {
                best = Some(i);
                least = area;
            }
        }
        let i = match best {
            Some(i) => i,
            None => {
                let mut t = self.make_texture(w.next_multiple_of(64), h.next_multiple_of(64), 1, format, true)?;
                // Blurs also read around what they painted, times 0. New memory can have half floats in it that aren't
                // numbers, and those stay what they are times 0.
                self.clear_new(&mut t);
                if let Some(i) = self.layers.iter().rposition(|p| !p.exists()) {
                    self.layers[i] = Pooled::new(t);
                    i
                } else {
                    self.layers.push(Pooled::new(t));
                    self.layers.len() - 1
                }
            }
        };
        let p = &mut self.layers[i];
        p.busy = true;
        p.idle = 0;
        p.keep = 0;
        Ok(i)
    }

    pub(super) fn pool_state(&mut self, i: usize, state: State) {
        let t = self.layers[i].texture;
        self.barrier(&t, state);
        self.layers[i].texture.state = state;
    }

    /// Before a frame: everything is free except what the last one kept.
    pub(super) fn trim_pool(&mut self) {
        for i in 0..self.layers.len() {
            let p = &mut self.layers[i];
            let kept = p.keep != 0 && p.idle == 0;
            if !kept {
                p.keep = 0;
            }
            p.busy = kept;
            p.idle += 1;
            if p.idle > POOL_PATIENCE && p.exists() {
                let old = std::mem::replace(p, Pooled::new(Texture::default()));
                self.retire(Garbage::Texture(old.texture));
            }
        }
    }

    /// Of `asked` only what a [`Step::Begin`](oxblood_core::Step) says is read.
    pub(super) fn begin_layer(&mut self, bounds: Rect, asked: Layer) -> Result<(), Error> {
        let Layer { opacity, blur, clip, keep, by, .. } = asked;
        let up = self.top_layer();
        let mut sigma = if blur < LEAST_BLUR { 0.0 } else { blur };
        if sigma > 0.0 && self.blur_ps.is_empty() {
            self.frame.drawn.needs_blur += 1;
            sigma = 0.0;
        }
        let unseen = Layer { kind: LayerKind::Unseen, ..Layer::DEFAULT };
        if self.is_unseen() || opacity <= 0.0 || bounds.is_empty() {
            self.frame.layers.push(unseen);
            return Ok(());
        }
        if opacity >= 1.0 && sigma == 0.0 && clip == 0 && keep == 0 {
            // Painting it straight gives the same picture
            let through = Layer { kind: LayerKind::Through, clip: 0, keep: 0, opacity: 1.0, blur: 0.0, ..up };
            self.frame.layers.push(through);
            return Ok(());
        }
        // `bounds` has room for the blur. What's outside of the layer below still blurs into it.
        let reach = (sigma * 3.0).ceil();
        let mut x0 = bounds.x.max(up.x as f32 - reach);
        let mut y0 = bounds.y.max(up.y as f32 - reach);
        let mut x1 = bounds.right().min((up.x + up.w) as f32 + reach);
        let mut y1 = bounds.bottom().min((up.y + up.h) as f32 + reach);
        if x1 <= x0 || y1 <= y0 {
            self.frame.layers.push(unseen);
            return Ok(());
        }
        // One to keep is painted whole unless it's huge, so that its size doesn't depend on the blur
        if keep != 0 && bounds.w * bounds.h <= self.w as f32 * self.h as f32 * 2.0 && bounds.w.max(bounds.h) <= 8192.0 {
            x0 = bounds.x;
            y0 = bounds.y;
            x1 = bounds.right();
            y1 = bounds.bottom();
        }
        let (x, y, w, h) = on_grid(x0, y0, x1, y1, 1.0);
        let l = Layer { x, y, w, h, opacity, blur: sigma, clip, keep, by, ..Layer::DEFAULT };
        if let Some(kept) = self.find_kept(&l, x, y, 0.0) {
            self.frame.drawn.reused += 1;
            self.frame.layers.push(Layer { kind: LayerKind::Kept, pool: Some(kept), ..l });
            return Ok(());
        }
        let i = self.take_pooled(w as u32, h as u32, self.format)?;
        self.pool_state(i, State::Target);
        self.frame.layers.push(Layer { pool: Some(i), ..l });
        self.bind_layer();
        self.clear_target([0.0; 4], w as u32, h as u32);
        Ok(())
    }

    /// The layer as it was in the last frame, blurred by `sigma`.
    pub(super) fn find_kept(&mut self, l: &Layer, x: i32, y: i32, sigma: f32) -> Option<usize> {
        if l.keep == 0 {
            return None;
        }
        let i = self.layers.iter().position(|p| {
            p.keep == l.keep
                && p.sigma == sigma
                && (p.x, p.y) == (x, y)
                // A sharp one has to show the same part
                && (sigma != 0.0 || (p.held.w, p.held.h) == (l.w, l.h))
        })?;
        self.layers[i].idle = 0;
        Some(i)
    }

    pub(super) fn hold(&mut self, b: Blurred, keep: u64, x: i32, y: i32, sigma: f32) {
        let p = &mut self.layers[b.pool];
        p.held = b;
        p.keep = keep;
        p.x = x;
        p.y = y;
        p.sigma = sigma;
    }

    pub(super) fn end_layer(&mut self) -> Result<(), Error> {
        // An End too many
        if self.frame.layers.len() < 2 {
            return Ok(());
        }
        let l = self.top_layer();
        self.frame.layers.pop();
        let (LayerKind::Own | LayerKind::Kept, Some(pool)) = (l.kind, l.pool) else { return Ok(()) };
        let mut shown = Blurred { pool, w: l.w, h: l.h, size: 1.0 };
        let (mut x, mut y) = (l.x, l.y);
        if l.kind == LayerKind::Own {
            self.pool_state(pool, State::Read);
            if l.keep != 0 {
                self.hold(shown, l.keep, x, y, 0.0);
            }
        }
        if l.blur > 0.0 && l.by != 0 {
            return self.end_growing(&l, pool);
        }
        if l.blur > 0.0 {
            let (w, h);
            (x, y, w, h) = l.on_grid(blur_plan(l.blur).step());
            if let Some(kept) = self.find_kept(&l, x, y, l.blur) {
                shown = self.layers[kept].held;
            } else {
                let from = self.layers[pool].texture;
                shown = self.blur(&from, [x - l.x, y - l.y], l.seen_from(x, y), [w, h], l.blur)?;
                if l.keep != 0 {
                    self.hold(shown, l.keep, x, y, l.blur);
                } else {
                    self.layers[pool].busy = false;
                }
            }
        }
        let w = (shown.w as f32 / shown.size) as i32;
        let h = (shown.h as f32 / shown.size) as i32;
        let at = self.screen_mapping(shown, x, y);
        let q = self.add_quad(Quad {
            color: WHITE.alpha(l.opacity.min(1.0)).pack(),
            shape: Shape::Image,
            clip: l.clip,
            b: self.layers[shown.pool].texture.slot,
            c: at,
            flags: ON_SCREEN | u32::from(l.blur == 0.0),
            ..Quad::new(rect(x as f32, y as f32, w as f32, h as f32))
        });
        self.bind_layer();
        self.draw_quads(q, 1);
        if l.keep == 0 {
            self.layers[shown.pool].busy = false;
        }
        Ok(())
    }

    /// Adds the two entries that place a texture on the screen.
    pub(super) fn screen_mapping(&mut self, b: Blurred, x: i32, y: i32) -> u32 {
        let t = &self.layers[b.pool].texture;
        let tw = 1.0 / t.w as f32;
        let th = 1.0 / t.h as f32;
        let first =
            self.add_data([b.size * tw, b.size * th, 0.0 - x as f32 * b.size * tw, 0.0 - y as f32 * b.size * th]);
        self.add_data([0.5 * tw, 0.5 * th, (b.w as f32 - 0.5) * tw, (b.h as f32 - 0.5) * th]);
        first
    }

    pub(super) fn blur_behind(&mut self, scene: &Scene, quad: u32, sigma: f32, by: u32) -> Result<(), Error> {
        if self.is_unseen() || sigma < LEAST_BLUR {
            return Ok(());
        }
        let l = self.top_layer();
        // A window whose images shaders can't read, which no driver is known to have
        if l.pool.is_none() && !self.swap.readable {
            return Ok(());
        }
        if self.blur_ps.is_empty() {
            self.frame.drawn.needs_blur += 1;
            return Ok(());
        }
        let q = scene.quads[quad as usize];
        let near = self.within_reach(scene, &q, sigma * 3.0);
        if near.is_empty() {
            return Ok(());
        }
        let copies = copies_for(sigma);
        let step = if by != 0 { copies_step(copies) } else { blur_plan(sigma).step() };
        let (x, y, w, h) = on_grid(near.x, near.y, near.right(), near.bottom(), step);
        let from = self.layer_texture();
        self.barrier(&from, State::Read);
        let (at, there) = ([x - l.x, y - l.y], l.seen_from(x, y));
        // What's painted into can't be read too, so the sharp picture is copied for a blur that grows
        let (made, shown) = if by != 0 {
            let made = self.make_copies(&from, at, there, [w, h], copies)?;
            (made, self.only_copy(&from, at, there, [w, h])?)
        } else {
            (Vec::new(), self.blur(&from, at, there, [w, h], sigma)?)
        };
        self.barrier(&Texture { state: State::Read, ..from }, State::Target);

        let mut round = 0;
        if q.a != 0 {
            // The same corners without a border
            let ext = q.a as usize;
            round = self.add_data(scene.data[ext]);
            self.add_data([0.0; 4]);
            self.add_data([0.0; 4]);
            self.add_data(scene.data[ext + 3]);
        }
        if by != 0 {
            let i = self.add_quad(Quad { color: 0xffffffff, a: round, ..q });
            return self.draw_growing(i, by, sigma, true, Placed { shown, x, y }, &made, [x, y]);
        }
        let c = self.screen_mapping(shown, x, y);
        let i = self.add_quad(Quad {
            color: 0xffffffff,
            shape: Shape::Image,
            a: round,
            b: self.layers[shown.pool].texture.slot,
            c,
            flags: ON_SCREEN,
            ..q
        });
        self.bind_layer();
        self.draw_quads(i, 1);
        self.layers[shown.pool].busy = false;
        Ok(())
    }

    /// Where a quad is seen in the innermost layer and what's up to `reach` pixels around that, as far as it exists.
    pub(super) fn within_reach(&self, scene: &Scene, q: &Quad, reach: f32) -> Rect {
        let l = self.top_layer();
        let all = rect(l.x as f32, l.y as f32, l.w as f32, l.h as f32);
        let whole =
            if q.xform == 0 { q.rect } else { transformed_bounds(&scene.xforms[q.xform as usize], q.rect) };
        let seen = whole.intersect(all);
        if seen.is_empty() {
            return Rect::DEFAULT;
        }
        rect(seen.x - reach, seen.y - reach, seen.w + 2.0 * reach, seen.h + 2.0 * reach).intersect(all)
    }
}

/// The rectangle around a transformed one.
fn transformed_bounds(m: &Affine, r: Rect) -> Rect {
    let x = [m.a * r.x, m.a * r.right(), m.c * r.y, m.c * r.bottom()];
    let y = [m.b * r.x, m.b * r.right(), m.d * r.y, m.d * r.bottom()];
    let x0 = x[0].min(x[1]) + x[2].min(x[3]);
    let y0 = y[0].min(y[1]) + y[2].min(y[3]);
    let w = x[0].max(x[1]) + x[2].max(x[3]) - x0;
    let h = y[0].max(y[1]) + y[2].max(y[3]) - y0;
    rect(x0 + m.tx, y0 + m.ty, w, h)
}
