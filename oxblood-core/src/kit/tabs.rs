//! Tabs, and the pages they switch between:
//!
//! ```ignore
//! let _ = ui.tabs("docs", mut app.tab, app.names, closable: true, reorder: true)
//! if ui.closed("docs", mut app.tab) is .Some(i) { let _ = app.names.try_remove(i) }
//! if ui.reordered("docs") is .Some(m) { m.apply(mut app.names); app.tab = m.follow(app.tab) }
//! ui.pages("pages", app.tab, app.names.len(), keep: true) { ui, i => .. }
//! ```
//!
//! With more than a text in them, here a picture above its name:
//! ```ignore
//! if (ui.tabs_of("rooms", app.room, app.rooms.len(), tab: .{ flow: .Column, gap: 4.0 }) { ui, i, on =>
//!     ui.image(app.rooms[i].picture, w: .Px(64.0), h: .Px(40.0))
//!     ui.text(app.rooms[i].name)
//! }) is .Some(i) { app.room = i }
//! ```
//!
//! `style: .{ flow: .Column }` stacks them, with Up and Down for keys. `gap` and `pad` of the style are inside of what
//! scrolls and cuts off, so with a `pad_t` the chosen one can stand out of the row: `ui.row(y: if on { -4.0 } else { 0.0 })`.
//!
//! Tabs only tell that one should close or move, the app does it.

use crate::*;

options! {
    /// How tabs work, after their labels.
    #[derive(Clone, Debug)]
    pub struct TabsLook {
        /// Something for each that never changes, for tabs whose labels do or that have the same one
        pub ids: Vec<u64> = Vec::new(),
        /// With a cross, also closed by Delete, see [`Ui::closed`]
        pub closable: bool = false,
        /// Can be dragged to another place, or moved with Ctrl, Shift and arrow keys, see [`Ui::reordered`]
        pub reorder: bool = false,
        /// Share all the width equally instead of being as wide as their labels
        pub fill: bool = false,
        /// What each is called, for tabs without a text in them
        pub names: Vec<String> = Vec::new(),
        /// No line, marker or color under the pointer, for tabs that show by themselves which one is chosen
        pub bare: bool = false,
        /// Of what slides to the chosen tab. Across the tabs it's 2 thick or as `h` says (`w` for stacked ones), with `.Fill`
        /// as big as the tab, behind it with `z: -1`. `pad_x` (`pad_y`) is how far its ends stay away from those of the tab.
        pub marker: Style = Style::DEFAULT,
        /// Of each tab
        pub tab: Style = Style::DEFAULT,
        /// Of all of it, with the `label` for what they're about
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    /// What tabs remember.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct TabsPlace {
        pub(crate) known: bool = false,
        /// The one that was in view for being chosen
        pub(crate) shown: u64 = 0,
        /// Id of what's dragged, where on it the pointer is, and how long it is
        pub(crate) drag: u64 = 0,
        pub(crate) grab: f32 = 0.0,
        pub(crate) wide: f32 = 0.0,
    }
}

/// How far the ends of tabs that don't fit fade out
pub(crate) const TABS_FADE: f32 = 24.0;

impl Ui {
    /// Chooses one of `labels`. True when the user did. When there's no room for all they scroll, also with the wheel.
    pub fn tabs(&mut self, key: &str, current: &mut usize, labels: &[String], how: TabsLook) -> bool {
        todo!()
    }

    /// `count` tabs with anything in them. `.Some` with the one the user chose instead of `current`, so that the body can use
    /// and change the app too. It's called with the number of a tab and whether that's the chosen one. The text inside is its
    /// name, or the `label` of a picture. They need `ids` when they can move or close.
    pub fn tabs_of(
        &mut self,
        key: &str,
        current: usize,
        count: usize,
        how: TabsLook,
        body: impl FnMut(&mut Ui, usize, bool),
    ) -> Option<u64> {
        todo!()
    }

    /// The tab that should close. `current` becomes the one to show after the app has removed it.
    pub fn closed(&mut self, key: &str, current: &mut usize) -> Option<u64> {
        todo!()
    }
}

impl Moved {
    /// Where the item at `i` is after the move.
    pub fn follow(self, i: usize) -> usize {
        todo!()
    }
}

/// One tab while it's declared.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OneTab {
    pub(crate) mark: u64,
    pub(crate) i: usize,
    pub(crate) count: usize,
    pub(crate) on: bool,
    pub(crate) way_in: bool,
    pub(crate) lifted: bool,
    /// Where it is while it's lifted
    pub(crate) put: Vec2,
    /// Only a text, so as high as controls
    pub(crate) words: bool,
    pub(crate) down: bool,
    pub(crate) strip: u64,
}

/// How the tabs lie in their row.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TabRow {
    pub(crate) down: bool,
    pub(crate) gap: f32,
    pub(crate) start: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TabDid {
    pub(crate) chosen: bool,
    pub(crate) lifted: bool,
    pub(crate) dropped: bool,
}

options! {
    /// How [`Ui::pages`] work.
    #[derive(Clone, Debug)]
    pub struct PagesLook {
        /// The same as the tabs have, for pages that belong to something that moves
        pub ids: Vec<u64> = Vec::new(),
        /// Pages that were shown once stay as they were, with their scrolling, text and focus. They go on being declared
        /// out of sight, so this is for a few pages that aren't long.
        pub keep: bool = false,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct PagePlace {
        pub(crate) since: usize = 0,
    }
}

impl Ui {
    /// Shows page `current` of `count`. The body is called with the number of the page to declare.
    pub fn pages(&mut self, key: &str, current: usize, count: usize, how: PagesLook, body: impl FnMut(&mut Ui, usize)) {
        todo!()
    }
}

/// Out of every window
pub(crate) const AWAY: f32 = 100000.0;
