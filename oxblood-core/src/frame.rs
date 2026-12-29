//! One frame, from input to a [`Scene`]. A host calls [`Ui::begin`], lets the app declare, then [`Ui::finish`]:
//! while that says `.Again` the app declares once more, so what's painted always includes what the input changed.

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Painted,
    Again,
}

impl Ui {
    /// Routes the events against the last tree and opens the root. `now` is in seconds.
    pub fn begin(&mut self, events: Vec<Event>, now: f64) {
        todo!()
    }

    pub fn finish(&mut self) -> Outcome {
        todo!()
    }
}
