//! Pictures in boxes: where they go, which part of them, and what's outside their edges.

use crate::*;

/// A picture and how it's shown.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    pub(crate) image: ImageId,
    /// In points, 0 when there's no such picture
    pub(crate) size: Vec2,
    pub(crate) fit: Fit,
    pub(crate) at: Vec2,
    pub(crate) beyond: Beyond,
    pub(crate) silhouette: bool,
    pub(crate) tint: Color,
    /// In pixels, empty when `fit` says it
    pub(crate) whole: Rect,
}

impl Shown {
    pub(crate) fn new(
        image: ImageId,
        size: Vec2,
        fit: Fit,
        at: Vec2,
        beyond: Beyond,
        silhouette: bool,
        tint: Color,
    ) -> Self {
        Self { image, size, fit, at, beyond, silhouette, tint, whole: Rect::DEFAULT }
    }
}

impl Shown {
    /// Where all of the picture would be when shown in `r`, which can be larger than `r`. In pixels.
    pub(crate) fn place(self, r: Rect, k: f32) -> Rect {
        todo!()
    }

    /// The part of `r` that has something of it.
    pub(crate) fn area(self, r: Rect, k: f32) -> Rect {
        todo!()
    }
}

impl Brush {
    /// Paints it in the box `r`, in pixels. With a `spill` its edges go on that far outside, for a blur that shouldn't
    /// fade there.
    pub(crate) fn picture(&mut self, s: Spot, r: Rect, radii: Corners, p: Shown, spill: f32) {
        todo!()
    }
}
