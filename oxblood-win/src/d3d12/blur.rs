//! Blurring. An app that wants it calls [`Gpu::use_blur`] once. Only that names the shader, so others don't contain it.

use super::api as dx;
use super::api::State;
use super::gpu::Texture;
use super::grow::ONLY_COPY;
use super::render::Constants;
use super::shaders::{BLUR_PS, BLUR_VS, GROW_PS};
use super::{Failed, Gpu};
use crate::win32::Box32;

/// Less can't be seen
pub(super) const LEAST_BLUR: f32 = 0.1;

/// The result of a blur: the top left `w` by `h` texels of a pooled texture, `size` texels to a pixel.
#[derive(Clone, Copy)]
pub(super) struct Blurred {
    pub(super) pool: usize,
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) size: f32,
}

/// How to get a blur of a certain sigma: `down` times to half the size with taps at `offset`, or 0 for a Gaussian.
#[derive(Clone, Copy)]
pub(super) struct BlurPlan {
    pub(super) down: u32,
    pub(super) offset: f32,
}

impl BlurPlan {
    /// The grid the area has to lie on, so that moving content doesn't shimmer
    pub(super) fn step(self) -> f32 {
        (1u32 << self.down) as f32
    }
}

/// What bilinear filtering adds to the variance, `x` from the middle of a texel
fn between(x: f32) -> f32 {
    let f = x - x.floor();
    f * (1.0 - f)
}

/// The variance in pixels of `down` halvings, `down - 1` doublings and the sampler's last one.
pub(super) fn blur_variance(down: u32, o: f32) -> f32 {
    let halving = 0.125 + 0.5 * (o * o + between(0.5 + o));
    let doubling = (2.0 * o * o
        + between(0.25 + o)
        + between(0.25 - o)
        + 2.0 * between(0.25)
        + 4.0 * (0.5 * o * o + between(0.25 + 0.5 * o) + between(0.25 - 0.5 * o)))
        / 12.0;
    let mut sum = 4.0 * between(0.25);
    let mut size = 1.0;
    for i in 0..down {
        sum += size * halving;
        size *= 4.0;
        if i + 1 < down {
            sum += size * 4.0 * doubling;
        }
    }
    sum
}

/// As many halvings as possible with taps at least a texel apart, then the distance that gives exactly this sigma.
pub(super) fn blur_plan(sigma: f32) -> BlurPlan {
    let wanted = sigma * sigma;
    let mut down = 1;
    while down < 8 && blur_variance(down + 1, 1.0) <= wanted {
        down += 1;
    }
    if down < 2 {
        return BlurPlan { down: 0, offset: sigma };
    }
    let mut lo = 1.0;
    let mut hi = 3.0;
    for _ in 0..16 {
        let o = (lo + hi) * 0.5;
        if blur_variance(down, o) < wanted {
            lo = o;
        } else {
            hi = o;
        }
    }
    BlurPlan { down, offset: lo }
}

impl Gpu {
    /// Turns on layers with a blur and backdrops.
    pub fn use_blur(&mut self) {
        self.blur_ps = BLUR_PS;
        self.grow_ps = GROW_PS;
        self.pass_vs = BLUR_VS;
    }

    /// Paints with the pipeline of all passes but [`ONLY_COPY`] from now on.
    pub(super) fn set_blur_pipeline(&mut self) -> Result<(), Failed> {
        if self.pipelines.blur.is_none() {
            let made = self.device().make_pipeline(self.pass_vs, self.blur_ps, dx::RGBA16F, dx::REPLACE)?;
            self.pipelines.blur = Some(made);
        }
        self.device().set_pipeline(self.pipelines.blur.as_ref());
        self.device().list.ia_set_primitive_topology(dx::TRIANGLES);
        Ok(())
    }

    /// Blurs `w` by `h` pixels of what [`source_constants`] says, which can be read. Afterwards [`Gpu::bind_layer`] has
    /// to be called.
    pub(super) fn blur(&mut self, mut c: Constants, [w, h]: [i32; 2], sigma: f32) -> Result<Blurred, Failed> {
        self.set_blur_pipeline()?;
        let plan = blur_plan(sigma);
        c.px = plan.offset;
        c.gamma[2] = 1.0;
        if plan.down == 0 {
            let a = self.blur_pass(c, 0, w, h)?;
            let down_too = Constants { gamma: [0.0, 0.0, 0.0, 1.0], ..self.blurred_constants(a, plan.offset) };
            let b = self.blur_pass(down_too, 0, w, h)?;
            self.pool[a.pool].busy = false;
            return Ok(b);
        }
        let mut last = self.blur_pass(c, 1, w / 2, h / 2)?;
        for _ in 1..plan.down {
            let next = self.blur_pass(self.blurred_constants(last, plan.offset), 1, last.w / 2, last.h / 2)?;
            self.pool[last.pool].busy = false;
            last = next;
        }
        for _ in 1..plan.down {
            let next = self.blur_pass(self.blurred_constants(last, plan.offset), 2, last.w * 2, last.h * 2)?;
            self.pool[last.pool].busy = false;
            last = next;
        }
        Ok(Blurred { size: 0.5, ..last })
    }

    /// Reads all of the last pass.
    pub(super) fn blurred_constants(&self, b: Blurred, offset: f32) -> Constants {
        let t = self.pool[b.pool].texture();
        Constants {
            scale: [1.0 / t.w as f32, 1.0 / t.h as f32],
            first: t.slot,
            px: offset,
            pad: [b.w as f32, b.h as f32, 0.0, 0.0],
            ..Constants::DEFAULT
        }
    }

    /// One pass with the pipeline that's set into a texture of `w` by `h`, which can be read afterwards.
    pub(super) fn blur_pass(&mut self, c: Constants, mode: u32, w: i32, h: i32) -> Result<Blurred, Failed> {
        let format = if mode == ONLY_COPY { dx::BGRA8 } else { dx::RGBA16F };
        let i = self.take_pooled(w as u32, h as u32, format)?;
        self.pool_state(i, State::TARGET);
        self.device().set_target(self.pool[i].texture().target(), w as u32, h as u32);
        self.device().set_constants(&Constants { numbers: mode, ..c });
        self.draw(3, 1);
        self.pool_state(i, State::READ);
        Ok(Blurred { pool: i, w, h, size: 1.0 })
    }
}

/// Reads `w` by `h` pixels of `from`, whose top left is at `x`, `y` in it. Only what's inside of `there`, relative to that,
/// exists.
pub(super) fn source_constants(from: &Texture, [x, y]: [i32; 2], there: Box32, [w, h]: [i32; 2]) -> Constants {
    Constants {
        origin: [x as f32, y as f32],
        scale: [1.0 / from.w as f32, 1.0 / from.h as f32],
        first: from.slot,
        gamma: [(there.l as f32).max(0.0), (there.t as f32).max(0.0), 0.0, 0.0],
        pad: [there.r.min(w) as f32, there.b.min(h) as f32, 0.0, 0.0],
        ..Constants::DEFAULT
    }
}
