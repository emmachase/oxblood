//! Layers with an opacity, a clip or a blur of their own, and blurring what's behind.

use oxblood_core::{Affine, CLEAR, Quad, Rect, Scene, Shape, WHITE, rect};

use super::api as dx;
use super::api::State;
use super::blur::{Blurred, LEAST_BLUR, blur_plan, source_constants};
use super::gpu::{Garbage, Texture};
use super::grow::{Placed, copies_for, copies_step};
use super::render::{Layer, LayerKind};
use super::{Failed, Gpu};
use crate::win32::Box32;

/// A texture for layers and blurs, kept for the next frames.
pub(super) struct Pooled {
    /// `None` when it was freed, which leaves the place for another one
    texture: Option<Texture>,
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
    fn new(texture: Option<Texture>) -> Self {
        let held = Blurred { pool: 0, w: 0, h: 0, size: 1.0 };
        Self { texture, busy: false, idle: 0, keep: 0, sigma: 0.0, held, x: 0, y: 0 }
    }

    pub(super) fn texture(&self) -> &Texture {
        self.texture.as_ref().expect("a texture that's in use")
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
    pub(super) fn seen_from(&self, x: i32, y: i32) -> Box32 {
        Box32 { l: self.x - x, t: self.y - y, r: self.x - x + self.w, b: self.y - y + self.h }
    }
}

impl Gpu {
    /// A texture of at least this size, whose content is whatever was in it.
    pub(super) fn take_pooled(&mut self, w: u32, h: u32, format: u32) -> Result<usize, Failed> {
        let mut best = None;
        let mut least = u64::MAX;
        // Holding on to a much bigger one is worse than making a fitting one once
        let most = u64::from(w) * u64::from(h) * 4 + 65536;
        for (i, p) in self.pool.iter().enumerate() {
            let Some(t) = &p.texture else { continue };
            let area = u64::from(t.w) * u64::from(t.h);
            if p.busy || t.format != format || t.w < w || t.h < h || area > most {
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
                let t = self.make_texture(w.next_multiple_of(64), h.next_multiple_of(64), 1, format, true)?;
                let new = Pooled::new(Some(t));
                if let Some(i) = self.pool.iter().rposition(|p| p.texture.is_none()) {
                    self.pool[i] = new;
                    i
                } else {
                    self.pool.push(new);
                    self.pool.len() - 1
                }
            }
        };
        let p = &mut self.pool[i];
        p.busy = true;
        p.idle = 0;
        p.keep = 0;
        Ok(i)
    }

    pub(super) fn pool_state(&mut self, i: usize, state: State) {
        let t = self.pool[i].texture();
        self.device().barrier(&t.object, t.state, state);
        if let Some(t) = &mut self.pool[i].texture {
            t.state = state;
        }
    }

    /// Gets the texture of the innermost layer ready for something else, for a moment.
    pub(super) fn layer_state(&self, before: State, after: State) {
        self.device().barrier(&self.layer_texture().object, before, after);
    }

    /// Before a frame: everything is free except what the last one kept.
    pub(super) fn trim_pool(&mut self) {
        for i in 0..self.pool.len() {
            let p = &mut self.pool[i];
            let kept = p.keep != 0 && p.idle == 0;
            if !kept {
                p.keep = 0;
            }
            p.busy = kept;
            p.idle += 1;
            if p.idle > POOL_PATIENCE
                && let Some(old) = p.texture.take()
            {
                *p = Pooled::new(None);
                self.retire(Garbage::Texture(old));
            }
        }
    }

    /// Of `asked` only what a [`Step::Begin`](oxblood_core::Step) says is read.
    pub(super) fn begin_layer(&mut self, bounds: Rect, asked: Layer) -> Result<(), Failed> {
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
        let i = self.take_pooled(w as u32, h as u32, dx::BGRA8)?;
        self.pool_state(i, State::TARGET);
        self.device().clear(self.pool[i].texture().target(), CLEAR, Box32 { l: 0, t: 0, r: w, b: h });
        self.frame.layers.push(Layer { pool: Some(i), ..l });
        self.bind_layer();
        Ok(())
    }

    /// The layer as it was in the last frame, blurred by `sigma`.
    pub(super) fn find_kept(&mut self, l: &Layer, x: i32, y: i32, sigma: f32) -> Option<usize> {
        if l.keep == 0 {
            return None;
        }
        let i = self.pool.iter().position(|p| {
            p.keep == l.keep
                && p.sigma == sigma
                && (p.x, p.y) == (x, y)
                // A sharp one has to show the same part
                && (sigma != 0.0 || (p.held.w, p.held.h) == (l.w, l.h))
        })?;
        self.pool[i].idle = 0;
        Some(i)
    }

    pub(super) fn hold(&mut self, b: Blurred, keep: u64, x: i32, y: i32, sigma: f32) {
        let p = &mut self.pool[b.pool];
        p.held = b;
        p.keep = keep;
        p.x = x;
        p.y = y;
        p.sigma = sigma;
    }

    pub(super) fn end_layer(&mut self) -> Result<(), Failed> {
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
            self.pool_state(pool, State::READ);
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
                shown = self.pool[kept].held;
            } else {
                let from = self.pool[pool].texture();
                let c = source_constants(from, [x - l.x, y - l.y], l.seen_from(x, y), [w, h]);
                shown = self.blur(c, [w, h], l.blur)?;
                if l.keep != 0 {
                    self.hold(shown, l.keep, x, y, l.blur);
                } else {
                    self.pool[pool].busy = false;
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
            b: self.pool[shown.pool].texture().slot,
            c: at,
            flags: ON_SCREEN | u32::from(l.blur == 0.0),
            ..Quad::new(rect(x as f32, y as f32, w as f32, h as f32))
        });
        self.bind_layer();
        self.draw_quads(q, 1);
        if l.keep == 0 {
            self.pool[shown.pool].busy = false;
        }
        Ok(())
    }

    /// Adds the two entries that place a texture on the screen.
    pub(super) fn screen_mapping(&mut self, b: Blurred, x: i32, y: i32) -> u32 {
        let t = self.pool[b.pool].texture();
        let tw = 1.0 / t.w as f32;
        let th = 1.0 / t.h as f32;
        let first =
            self.add_data([b.size * tw, b.size * th, 0.0 - x as f32 * b.size * tw, 0.0 - y as f32 * b.size * th]);
        self.add_data([0.5 * tw, 0.5 * th, (b.w as f32 - 0.5) * tw, (b.h as f32 - 0.5) * th]);
        first
    }

    pub(super) fn blur_behind(&mut self, scene: &Scene, quad: u32, sigma: f32, by: u32) -> Result<(), Failed> {
        if self.is_unseen() || sigma < LEAST_BLUR {
            return Ok(());
        }
        let l = self.top_layer();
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
        let c = source_constants(self.layer_texture(), [x - l.x, y - l.y], l.seen_from(x, y), [w, h]);
        self.layer_state(State::TARGET, State::READ);
        // What's painted into can't be read too, so the sharp picture is copied for a blur that grows
        let done = if by != 0 {
            self.make_copies(c, [w, h], copies).and_then(|made| Ok((made, self.only_copy(c, [w, h])?)))
        } else {
            self.blur(c, [w, h], sigma).map(|shown| (Vec::new(), shown))
        };
        // In any case, because the texture is noted as a target
        self.layer_state(State::READ, State::TARGET);
        let (made, shown) = done?;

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
            b: self.pool[shown.pool].texture().slot,
            c,
            flags: ON_SCREEN,
            ..q
        });
        self.bind_layer();
        self.draw_quads(i, 1);
        self.pool[shown.pool].busy = false;
        Ok(())
    }

    /// Where a quad is seen in the innermost layer and what's up to `reach` pixels around that, as far as it exists.
    pub(super) fn within_reach(&self, scene: &Scene, q: &Quad, reach: f32) -> Rect {
        let l = self.top_layer();
        let all = rect(l.x as f32, l.y as f32, l.w as f32, l.h as f32);
        let whole = if q.xform == 0 { q.rect } else { transformed_bounds(&scene.xforms[q.xform as usize], q.rect) };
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
