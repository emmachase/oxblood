//! Whether a point is inside a box's [`Outline`]. The same distances as in the shader, from [`SdfOp`]s in points.

use crate::*;

pub(crate) const FULL_TURN: f32 = 6.2831853;

impl Ui {
    /// `n` has no outline, or `at` in the window is inside of it.
    pub(crate) fn inside_outline(&self, n: u32, at: Vec2) -> bool {
        todo!()
    }

    /// How far `at` is outside, negative inside.
    pub(crate) fn outline_distance(&self, n: u32, o: &Outline, boxed: Rect, at: Vec2) -> f32 {
        todo!()
    }
}

/// The distance `d` of the operations before, with this one.
pub(crate) fn sdf_join(d: f32, op: SdfOp, at: Vec2) -> f32 {
    todo!()
}
