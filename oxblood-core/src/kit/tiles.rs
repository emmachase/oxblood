//! A grid of tiles of the same size, as many beside each other as fit: photos, files, cards. Works like [`Ui::list`].
//!
//! Every tile has its own place in the content, so when the width changes or one is dragged they move to where they
//! belong now.

use crate::*;

impl Ui {
    /// `count` tiles at least `tile.x` wide, which get wider to fill the row, and `tile.y` high, with the `gap` of the style
    /// between them. [`Rows::vary`] and [`Rows::first`] don't count here. Selecting, dragging and [`Ui::show_row`] are as in a list.
    pub fn tiles(&mut self, key: &str, count: usize, tile: Vec2, how: Rows, body: impl FnMut(&mut Ui, usize)) {
        todo!()
    }
}

/// Where tiles are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TileGrid {
    pub(crate) count: i64,
    pub(crate) cols: i64,
    pub(crate) rows: i64,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) gap: f32,
    pub(crate) left: f32,
}
