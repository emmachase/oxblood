//! Blurring. An app that wants it calls [`Gpu::use_blur`] once. Only that names the shader, so others don't contain it.

use super::api::{Constants, Format, Load, Texture};
use super::gpu::Pipelines;
use super::grow::ONLY_COPY;
use super::shaders::{BLUR, COMMON, GROW};
use super::{Error, Gpu};

/// Less can't be seen
pub(super) const LEAST_BLUR: f32 = 0.1;

/// Left, top, right, bottom
#[derive(Clone, Copy)]
pub(super) struct IntRect {
    pub(super) l: i32,
    pub(super) t: i32,
    pub(super) r: i32,
    pub(super) b: i32,
}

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
        self.blur_code = &[COMMON, BLUR];
        self.grow_code = &[COMMON, GROW];
    }

    /// The pipeline of all passes but [`ONLY_COPY`]
    pub(super) fn need_blur_pipeline(&mut self) -> Result<(), Error> {
        if self.pipelines.blur.is_none() {
            let made =
                self.device().make_pipeline(&self.blur_code.concat(), "pass_vs", "blur_ps", Format::Rgba16F, false)?;
            self.pipelines.blur = Some(made);
        }
        Ok(())
    }

    /// Blurs `w` by `h` pixels of `from`, whose top left is at `x`, `y` in it. Only what's inside of `there`, relative to
    /// that, exists. Afterwards [`Gpu::bind_layer`] has to be called.
    pub(super) fn blur(
        &mut self,
        from: &Texture,
        [x, y]: [i32; 2],
        there: IntRect,
        [w, h]: [i32; 2],
        sigma: f32,
    ) -> Result<Blurred, Error> {
        self.need_blur_pipeline()?;
        let plan = blur_plan(sigma);
        let mut c = source_constants(from, [x, y], there, [w, h]);
        c.px = plan.offset;
        c.gamma[2] = 1.0;
        if plan.down == 0 {
            let a = self.blur_pass(from, c, 0, w, h)?;
            let down_too = Constants { gamma: [0.0, 0.0, 0.0, 1.0], ..self.blurred_constants(a, plan.offset) };
            let b = self.blur_pass(&self.pooled(a.pool).texture.clone(), down_too, 0, w, h)?;
            self.pooled_mut(a.pool).busy = false;
            return Ok(b);
        }
        let mut last = self.blur_pass(from, c, 1, w / 2, h / 2)?;
        for _ in 1..plan.down {
            last = self.next_pass(last, plan.offset, 1, last.w / 2, last.h / 2)?;
        }
        for _ in 1..plan.down {
            last = self.next_pass(last, plan.offset, 2, last.w * 2, last.h * 2)?;
        }
        Ok(Blurred { size: 0.5, ..last })
    }

    /// Reads all of the last pass and gives its texture back.
    fn next_pass(&mut self, last: Blurred, offset: f32, mode: u32, w: i32, h: i32) -> Result<Blurred, Error> {
        let from = self.pooled(last.pool).texture.clone();
        let next = self.blur_pass(&from, self.blurred_constants(last, offset), mode, w, h)?;
        self.pooled_mut(last.pool).busy = false;
        Ok(next)
    }

    /// For a pass that reads all of the last one.
    pub(super) fn blurred_constants(&self, b: Blurred, offset: f32) -> Constants {
        let t = &self.pooled(b.pool).texture;
        Constants {
            scale: [1.0 / t.w as f32, 1.0 / t.h as f32],
            px: offset,
            pad: [b.w as f32, b.h as f32, 0.0, 0.0],
            ..Constants::DEFAULT
        }
    }

    /// One pass into a texture of `w` by `h`, which can be read afterwards.
    pub(super) fn blur_pass(
        &mut self,
        from: &Texture,
        c: Constants,
        mode: u32,
        w: i32,
        h: i32,
    ) -> Result<Blurred, Error> {
        let format = if mode == ONLY_COPY { Format::Bgra8 } else { Format::Rgba16F };
        let i = self.take_pooled(w as u32, h as u32, format)?;
        let into = self.pooled(i).texture.clone();
        self.begin_pass(&into, 0, w as u32, h as u32, Load::Whatever);
        let Pipelines { blur, copy, .. } = &self.pipelines;
        let pipeline = if mode == ONLY_COPY { copy } else { blur };
        let painter = self.painter();
        painter.set_pipeline(pipeline.as_ref().expect("callers make it"));
        painter.set_texture(from);
        self.set_constants(Constants { numbers: mode, ..c });
        self.draw(3, 1);
        self.stop_encoding();
        Ok(Blurred { pool: i, w, h, size: 1.0 })
    }
}

/// Reads `w` by `h` pixels of `from` at `x`, `y`, as far as they're in `there`.
pub(super) fn source_constants(from: &Texture, [x, y]: [i32; 2], there: IntRect, [w, h]: [i32; 2]) -> Constants {
    Constants {
        origin: [x as f32, y as f32],
        scale: [1.0 / from.w as f32, 1.0 / from.h as f32],
        gamma: [(there.l as f32).max(0.0), (there.t as f32).max(0.0), 0.0, 0.0],
        pad: [there.r.min(w) as f32, there.b.min(h) as f32, 0.0, 0.0],
        ..Constants::DEFAULT
    }
}
