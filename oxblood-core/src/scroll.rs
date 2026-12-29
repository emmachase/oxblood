//! Scrolling: the wheel, and bringing nodes into view.
//!
//! [`Kept::scroll`] is where an area is and [`Kept::scroll_to`] where it's going, both from 0 to [`Kept::scroll_max`].
//! A touchpad moves both at once, everything else moves `scroll_to` and [`scroll_on`] follows. Layout sets `scroll_max`.

use crate::*;

/// A wheel that rests this many seconds has ended its gesture, and so has a touchpad of a system that doesn't say when the
/// fingers are gone.
pub(crate) const WHEEL_PAUSE: f64 = 0.5;

/// The same where the system says it: fingers may rest on the touchpad for a while, but this is long enough, since some
/// wheels turn as finely as a touchpad and never end.
pub(crate) const WHEEL_RESTS: f64 = 2.0;

/// Moving the pointer this far ends it too, except where the system says when it ends
pub(crate) const WHEEL_LEAVES: f32 = 8.0;

/// Two thirds of the way in this many seconds, so a notch takes about 0.15
pub(crate) const SCROLL_TIME: f32 = 0.05;

/// Space around a node that's brought into view
pub(crate) const REVEAL_SPACE: f32 = 8.0;

impl Ui {
    /// Scrolls everything around a node so that it can be seen. It can be one that's declared for the first time.
    pub fn scroll_to(&mut self, id: u64) {
        todo!()
    }
}

/// Everything from the first turn until the fingers are gone or the wheel rests is one gesture, and all of it goes to one
/// node: the nearest going outward from the pointer that can scroll this way when it begins, or that reads the wheel. What
/// that can't use is lost, so a long scroll over a list ends at its end and doesn't turn the page around it.
pub(crate) fn wheel_turned(ui: &mut Ui, at: Vec2, by: Vec2, precise: bool, mods: Mods, phase: Phase) {
    todo!()
}

/// Before events are given out: ends the gesture of a wheel that has rested, for whoever reads it.
pub(crate) fn rest_wheel(ui: &mut Ui) {
    todo!()
}

impl Ui {
    /// Scrolling over the open node when nothing in it could scroll that way as the gesture began, for zooming, paging or
    /// pulling to refresh. For most it's enough to use the `delta`:
    /// ```ignore
    /// app.zoom *= 1.0 + ui.wheel().delta.y * 0.001
    /// ```
    /// What waits until the user is done has `began` and `ended`:
    /// ```ignore
    /// let w = ui.wheel()
    /// if w.began { app.pulled = 0.0 }
    /// app.pulled += w.delta.x
    /// if w.ended { app.page = nearest_page(app.page, app.pulled) }
    /// ```
    ///
    /// What only uses some ways says which, and what's around it gets the others: `ui.wheel(.{ left: true, right: true })`.
    pub fn wheel(&mut self, ways: WheelWays) -> Wheel {
        todo!()
    }
}

pub(crate) fn wheel_target(ui: &Ui, n: u32, by: Vec2) -> u32 {
    todo!()
}

pub(crate) fn within_scroll(at: Vec2, max: Vec2) -> Vec2 {
    todo!()
}

/// Moves every area on toward where it's going, by [`Ui::dt`].
pub(crate) fn scroll_on(ui: &mut Ui) {
    todo!()
}

pub(crate) fn is_scrolling(ui: &Ui) -> bool {
    todo!()
}

/// Does what [`Ui::scroll_to`] asked for, now that layout knows where everything goes.
pub(crate) fn scroll_to_wanted(ui: &mut Ui) {
    todo!()
}

pub(crate) fn bring_into_view(ui: &mut Ui, n: u32) {
    todo!()
}

/// The nearest scroll position to `now` where `size` points at `at` are visible, or their start when there's no room.
pub(crate) fn scroll_showing(now: f32, room: f32, at: f32, size: f32) -> f32 {
    todo!()
}

/// Farther than anything, as a place to scroll to: the end, and with a minus the start
pub const SCROLL_END: f32 = 1.0e18;

defaults! {
    /// Where a scroll area is, see [`Ui::scroll_of`].
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Scrolled {
        pub at: Vec2 = Vec2::DEFAULT,
        /// Where it's going
        pub to: Vec2 = Vec2::DEFAULT,
        /// The farthest it goes, 0 when everything fits
        pub max: Vec2 = Vec2::DEFAULT,
        /// Of the area itself
        pub size: Vec2 = Vec2::DEFAULT,
    }
}

defaults! {
    /// What lists, tables, tabs and scroll bars remember between frames beside their nodes, and what they read from the
    /// last layout.
    #[derive(Clone, Debug)]
    pub struct Rolls {
        pub(crate) scrolls: Vec<ScrollRead> = Vec::new(),
        pub(crate) rects: Vec<RectRead> = Vec::new(),
        pub(crate) rows: Vec<RowsRead> = Vec::new(),
        /// What happened in lists until the app asks, and what it wants from them
        pub(crate) notes: Vec<RowNote> = Vec::new(),
        /// The lists whose rows are being declared
        pub(crate) lists: Vec<OpenList> = Vec::new(),
        pub(crate) tables: Vec<OpenTable> = Vec::new(),
        pub(crate) sorts: Vec<TableSort> = Vec::new(),
        pub(crate) trees: Vec<OpenTree> = Vec::new(),
        pub(crate) choices: Vec<OpenChoice> = Vec::new(),
        pub(crate) choice_groups: Vec<OpenChoices> = Vec::new(),
        pub(crate) choice_items: Vec<u32> = Vec::new(),
        pub(crate) choice_note: ChoiceNote = ChoiceNote::DEFAULT,
        pub(crate) text_lists: Vec<TextList> = Vec::new(),
        pub(crate) text_rows: Vec<TextRow> = Vec::new(),
        pub(crate) row_texts: Vec<u64> = Vec::new(),
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScrollRead {
    pub(crate) id: u64,
    pub(crate) was: Scrolled,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RectRead {
    pub(crate) id: u64,
    pub(crate) outer: u64,
    pub(crate) was: Rect,
}

/// Where a list expects two of its rows, by node. `at` is the top of the first one, `need` how far down the last one has
/// to reach at least and `end` where it has to end, if that matters.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowsRead {
    pub(crate) first: u32,
    pub(crate) at: f32,
    pub(crate) last: u32,
    pub(crate) need: f32,
    pub(crate) end: f32,
}

impl RowsRead {
    pub(crate) fn new(first: u32, at: f32, last: u32) -> Self {
        Self { first, at, last, need: UNSET, end: UNSET }
    }
}

impl Ui {
    /// Where the scroll area `id` is. When layout finds something else the app declares again, so what's made from it is
    /// right when it's seen. All zero when it isn't there yet.
    pub fn scroll_of(&mut self, id: u64) -> Scrolled {
        todo!()
    }

    /// The same without declaring again.
    pub(crate) fn scroll_now(&self, id: u64) -> Scrolled {
        todo!()
    }

    /// Scrolls the area `id` smoothly to `to`. Layout keeps it inside.
    pub fn set_scroll(&mut self, id: u64, to: Vec2) {
        todo!()
    }

    /// The same at once.
    pub fn jump_scroll(&mut self, id: u64, to: Vec2) {
        todo!()
    }

    /// Where a node is in another one around it, from the last layout. Unlike [`Ui::rect_of`] scrolling both doesn't change
    /// it. When this layout comes out different the app declares again. Empty when one of them isn't there.
    pub fn rect_in(&mut self, id: u64, outer: u64) -> Rect {
        todo!()
    }
}

/// After layout: declares again when it isn't as widgets thought.
pub(crate) fn check_reads(ui: &mut Ui) {
    todo!()
}

impl Rolls {
    pub(crate) fn forget_reads(&mut self) {
        todo!()
    }

    pub(crate) fn forget_texts(&mut self) {
        todo!()
    }
}

/// Space around a node that has the keyboard before its area scrolls on, and what an arrow key scrolls
pub(crate) const KEY_SCROLL: f32 = 40.0;

/// Once the app has declared: a key nobody took scrolls the area around the focus, or the one under the pointer, or
/// the first there is.
pub(crate) fn scroll_by_keys(ui: &mut Ui) {
    todo!()
}
