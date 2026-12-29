//! The arithmetic of motion, without the tree: springs, curves and the space colors move in.

use crate::*;

defaults! {
    /// What one time step does to a spring. It's linear in the distance from the target `y` and the speed `v`, so the
    /// same four numbers serve every value that moves with it: `y' = yy*y + yv*v` and `v' = vy*y + vv*v`.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct SpringStep {
        pub(crate) yy: f32 = 0.0,
        pub(crate) yv: f32 = 0.0,
        pub(crate) vy: f32 = 0.0,
        pub(crate) vv: f32 = 0.0,
        /// How fast it swings, in radians per second
        pub(crate) omega: f32 = 0.0,
    }
}

impl SpringStep {
    /// Far from 0 the last steps are less than the last bit of a place, so it stays short of its target at a speed that
    /// doesn't change any more. A step without time doesn't count.
    #[inline]
    pub(crate) fn stalls(self, was: f32, is: f32, was_speed: f32, speed: f32) -> bool {
        todo!()
    }
}

/// Solves `y'' + 2*z*w*y' + w*w*y = 0` over `dt`, exactly, so one long step equals many short ones.
/// With `c` and `s` the two basic solutions (`s` starts at 0 with slope 1, `c` is what's left of `y`), it's
/// `y' = (c + z*w*s)*y + s*v` and `v' = -w*w*s*y + (c - z*w*s)*v` in all three cases.
pub(crate) fn spring_step(response: f32, bounce: f32, dt: f32) -> SpringStep {
    todo!()
}

defaults! {
    /// Where a curve is and how steep.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct CurveAt {
        pub(crate) at: f32 = 0.0,
        pub(crate) slope: f32 = 0.0,
    }
}

/// A cubic Bezier from (0, 0) to (1, 1) as in CSS, at `s` of its time. The slope stays under 100 where it's vertical.
pub(crate) fn bezier_at(x1: f32, y1: f32, x2: f32, y2: f32, s: f32) -> CurveAt {
    todo!()
}

/// A curve as a mix: `value = from + way*at + push*secs*rush` and
/// `speed = way*slope/secs + push*rush_slope`, with `way` from start to target and `push` the speed at the start.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EaseStep {
    pub(crate) at: f32,
    pub(crate) slope: f32,
    pub(crate) rush: f32,
    pub(crate) rush_slope: f32,
}

/// `cut` is for a curve that takes over from another motion. It then starts flat, so the speed at the start is
/// `push` alone, and `rush` (a cubic that starts with slope 1 and ends flat at 0) lets that speed run out.
pub(crate) fn ease_step(curve: CurveAt, s: f32, cut: bool) -> EaseStep {
    todo!()
}

/// The cube root of a number that isn't negative, within a few units of the last place. Three of these for each color
/// that moves in each frame are worth being quick: a guess from the exponent, then two of Halley's steps.
#[inline]
pub(crate) fn quick_cbrt(x: f32) -> f32 {
    todo!()
}

/// The space colors move in: OKLab, times alpha. So a color fades in as itself instead of coming out of black, and
/// halfway between two colors looks halfway.
pub(crate) fn to_moving(c: Color) -> [f32; 4] {
    todo!()
}

/// Back to a [`Color`]. One that's all but gone looks like `gone`, there's nothing left to divide by.
pub(crate) fn from_moving(p: [f32; 4], gone: Color) -> Color {
    todo!()
}
