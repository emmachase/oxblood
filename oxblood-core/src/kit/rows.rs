//! Where the rows of a long list are. Works out what [`Ui::list`] declares, never looking at more rows than can be seen.
//!
//! Rows have a number that stays with them: [`Rows::first`] plus their index. One row, the reference, has a known place in
//! the scrolled content, and all others are counted from there with the heights they had in the last layout, or the
//! average for those that aren't declared. So whatever is added, dropped or turns out higher than thought, what's in
//! view stays where it is.
//!
//! Points are `f32`, which are too coarse for the last of a million rows. So the content is never longer than
//! [`CONTENT_MOST`]: far from the start it's a part of the list, moved along when an end comes near.

use crate::*;

/// Exact to 1/64 point up to here
pub(crate) const CONTENT_MOST: f32 = 262144.0;

/// Rows declared beyond what's seen, on both sides, for Tab and to know how high the next one is
pub(crate) const ROWS_BEYOND: i64 = 2;

/// How many rows are walked one by one before their place is estimated
pub(crate) const ROWS_WALKED: i64 = 300;

pub(crate) const NO_ROW: i64 = i64::MIN;

defaults! {
    /// What a list remembers.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ListPlace {
        pub(crate) known: bool = false,
        /// The reference row and where its top is in the content
        pub(crate) row: i64 = 0,
        pub(crate) y: f32 = 0.0,
        /// Heights that have been seen, for the average, and the rows they're from
        pub(crate) sum: f64 = 0.0,
        pub(crate) seen: f64 = 0.0,
        pub(crate) low: i64 = 0,
        pub(crate) high: i64 = NO_ROW,
        /// The row to bring into view
        pub(crate) show: i64 = NO_ROW,
        /// On the way to the end, until it's known how high the last rows are
        pub(crate) ending: bool = false,
        /// The row the keyboard is on
        pub(crate) cursor: i64 = NO_ROW,
        /// Its rows can be selected
        pub(crate) picks: bool = false,
        /// One of several selected ones is held, and will be the only one unless it's dragged
        pub(crate) single: bool = false,
        /// The row that's dragged, where on it the pointer is, how high it is and where it would go
        pub(crate) drag: i64 = NO_ROW,
        pub(crate) grab: Vec2 = Vec2::DEFAULT,
        pub(crate) lift: Vec2 = Vec2::DEFAULT,
        pub(crate) to: i64 = 0,
        /// Rows that seem to come from somewhere else after moving, how far from, and the step in time it happens in
        pub(crate) landing: i64 = NO_ROW,
        pub(crate) landing_from: Vec2 = Vec2::DEFAULT,
        pub(crate) passing: i64 = NO_ROW,
        pub(crate) passing_from: Vec2 = Vec2::DEFAULT,
        pub(crate) landed: u64 = 0,
    }
}

/// The list as it's declared now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ListShape {
    pub(crate) area: u64,
    pub(crate) inner: usize,
    pub(crate) first: i64,
    pub(crate) count: i64,
    pub(crate) h: f32,
    pub(crate) gap: f32,
    pub(crate) above: f32,
    pub(crate) below: f32,
    pub(crate) vary: bool,
    pub(crate) stick: bool,
    pub(crate) scope: u64,
}

defaults! {
    /// What to declare, all in the coordinates of the content.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ListView {
        /// Rows from here up to but not including there
        pub(crate) from: i64 = 0,
        pub(crate) to: i64 = 0,
        /// The top of the first one
        pub(crate) y: f32 = 0.0,
        /// The first one that's seen
        pub(crate) top: i64 = 0,
        pub(crate) top_y: f32 = 0.0,
        /// The content's height
        pub(crate) all: f32 = 0.0,
        pub(crate) at: f32 = 0.0,
        pub(crate) room: f32 = 0.0,
        /// How many rows are above what's seen, and are seen, with fractions
        pub(crate) passed: f64 = 0.0,
        pub(crate) shown: f64 = 0.0,
        /// The rows are too low to ever fill the room
        pub(crate) flat: bool = false,
    }
}

/// A row and its top.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowAt {
    pub(crate) n: i64,
    pub(crate) y: f32,
}

pub(crate) fn row_id_of(inner: usize, scope: u64, n: i64) -> u64 {
    todo!()
}

pub(crate) fn clamp_row(n: i64, low: i64, high: i64) -> i64 {
    todo!()
}

/// For ids, also when it's less than 0
pub(crate) fn row_bits(n: i64) -> u64 {
    todo!()
}

impl ListShape {
    pub(crate) fn last(self) -> i64 {
        todo!()
    }

    /// From one row's top to the next on average.
    pub(crate) fn step(self, st: ListPlace) -> f32 {
        todo!()
    }
}

/// How high a row was in the last layout, or [`UNSET`].
pub(crate) fn known_height(ui: &Ui, l: ListShape, n: i64) -> f32 {
    todo!()
}

/// From row `n` to the next, as far as it's known.
pub(crate) fn row_step(ui: &Ui, l: ListShape, st: ListPlace, n: i64) -> f32 {
    todo!()
}

/// Goes from `p` to row `n`.
pub(crate) fn walk_to_row(ui: &Ui, l: ListShape, st: ListPlace, p: RowAt, n: i64) -> RowAt {
    todo!()
}

/// Works out what's in view, and scrolls the area as far as rows, sizes and `st.show` ask for it.
pub(crate) fn list_window(ui: &mut Ui, st: &mut ListPlace, l: ListShape) -> ListView {
    todo!()
}

/// Scrolling while it's worked out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mover {
    pub(crate) at: f32,
    pub(crate) to: f32,
    pub(crate) max: f32,
    pub(crate) room: f32,
    pub(crate) jumped: bool,
}

impl Mover {
    pub(crate) fn new(at: f32, to: f32, max: f32, room: f32) -> Self {
        Self { at, to, max, room, jumped: false }
    }
}

/// Goes to a part of the way, 0 for the start and 1 for the end, for the bar.
pub(crate) fn list_jump(ui: &mut Ui, st: &mut ListPlace, l: ListShape, v: ListView, part: f64) {
    todo!()
}
