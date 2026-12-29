//! Where the lines of a laid out text are, for [`Editor`].

use crate::*;

impl EditLines for Para {
    fn total(&self) -> usize {
        todo!()
    }
    fn bytes(&self, _line: usize) -> EditRange {
        todo!()
    }
    fn x_at(&self, _line: usize, _at: usize) -> f32 {
        todo!()
    }
    fn at_x(&self, _line: usize, _x: f32) -> usize {
        todo!()
    }
    fn under(&self, _line: usize, _x: f32) -> Option<usize> {
        todo!()
    }
}

impl Para {
    /// [`Para::rects`] for a text whose newline isn't in it: `past` when that is selected too.
    pub(crate) fn selected_rects(&self, s: EditRange, past: bool) -> Vec<Rect> {
        todo!()
    }
}
