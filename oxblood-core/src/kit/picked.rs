//! What's selected in a list or table, as ranges, so that a million rows are no more than one.

use crate::*;

/// `from` up to but not including `to`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowRange {
    pub from: usize,
    pub to: usize,
}

defaults! {
    /// The app owns it: `picked: sp.Picked = .{}`. Rows are counted from 0. When rows are added, removed or moved, tell it
    /// with [`Picked::inserted`], [`Picked::removed`] and [`Picked::moved`].
    #[derive(Clone, Debug)]
    pub struct Picked {
        /// In order, without touching each other
        pub ranges: Vec<RowRange> = Vec::new(),
        /// Where Shift selects from
        pub anchor: usize = 0,
    }
}

impl Picked {
    pub fn has(&self, i: usize) -> bool {
        todo!()
    }

    pub fn count(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// The first one.
    pub fn first(&self) -> Option<usize> {
        todo!()
    }

    pub fn clear(&mut self) {
        todo!()
    }

    pub fn only(&mut self, i: usize) {
        todo!()
    }

    pub fn all(&mut self, count: usize) {
        todo!()
    }

    pub fn toggle(&mut self, i: usize) {
        todo!()
    }

    /// From the anchor to `i`, and nothing else unless `keep`.
    pub fn extend(&mut self, i: usize, keep: bool) {
        todo!()
    }

    pub fn add(&mut self, from: usize, to: usize) {
        todo!()
    }

    pub fn cut(&mut self, from: usize, to: usize) {
        todo!()
    }

    /// `n` rows came in at `at`, they aren't selected.
    pub fn inserted(&mut self, at: usize, n: usize) {
        todo!()
    }

    /// `n` rows from `at` on are gone.
    pub fn removed(&mut self, at: usize, n: usize) {
        todo!()
    }

    /// Row `from` went to `to`, as [`Moved`] says it.
    pub fn moved(&mut self, m: Moved) {
        todo!()
    }
}

/// Something was dragged from one place to another. Take it out at `from`, then put it in at `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub from: usize,
    pub to: usize,
}

impl Moved {
    /// Does it: `if ui.reordered("files") is .Some(m) { m.apply(mut app.files) }`
    pub fn apply<T>(self, items: &mut Vec<T>) {
        todo!()
    }
}
