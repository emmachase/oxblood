//! How far something is, or that it's still going on.

use crate::*;

impl Ui {
    /// A bar that's filled up to `part`, 0 to 1: `ui.progress("Download", app.loaded / app.total)`. It moves there by itself.
    pub fn progress(&mut self, label: &str, part: f32, style: Style) {
        todo!()
    }

    /// A bar for when nobody knows how far it is: a piece of it runs from one end to the other.
    pub fn progress_busy(&mut self, label: &str, style: Style) {
        todo!()
    }

    /// The same as [`Ui::progress`] as a ring, as high as a control: `ui.progress_ring("Battery", 0.8, w: .Px(48.0))`
    pub fn progress_ring(&mut self, label: &str, part: f32, style: Style) {
        todo!()
    }

    /// Something is going on: a turning arc, a little larger than the text. In a button: `ui.spinner("Saving")` instead of
    /// its icon.
    pub fn spinner(&mut self, label: &str, style: Style) {
        todo!()
    }
}

/// The middle, radius and width of a ring that just fits.
pub(crate) fn ring_in(size: Vec2) -> (Vec2, f32, f32) {
    todo!()
}

impl Ui {
    /// Holds the place of something that's still loading, a box that breathes: `ui.skeleton(w: .Px(120.0))`. It's as high as a
    /// line of text unless you say otherwise.
    pub fn skeleton(&mut self, style: Style) {
        todo!()
    }
}
