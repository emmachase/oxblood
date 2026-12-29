//! Pages the user turns with the wheel or a touchpad:
//! ```ignore
//! if (ui.pager("welcome", app.page, 3) { ui, i => .. }) is .Some(to) { app.page = to }
//! ```

use crate::*;

options! {
    /// How a [`Ui::pager`] works.
    #[derive(Clone, Debug)]
    pub struct PagerLook {
        /// The pages are beside each other instead of below. A wheel that only goes up and down turns them too, unless
        /// something around them can scroll that way.
        pub across: bool = false,
        /// For pages that belong to something that moves, as for [`Ui::pages`]
        pub ids: Vec<u64> = Vec::new(),
        /// Pages that were shown once stay as they were, see [`PagesLook`]
        pub keep: bool = false,
        /// It has the size it's given: `.{ h: .Fill }`, or that of the page when none is. Its `motion` is that of the pages.
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct PagerPlace {
        /// The page of the last frame, its node, and whether there was one
        pub(crate) page: usize = 0,
        pub(crate) node: u64 = 0,
        pub(crate) known: bool = false,
        /// Where the sheet with all pages is, in pages from the first
        pub(crate) spot: f32 = 0.0,
        /// How far it's pulled over without being turned yet, positive is toward the next one
        pub(crate) pull: f32 = 0.0,
        /// How far from its page the sheet still was when the fingers took it
        pub(crate) slip: f32 = 0.0,
        /// This scroll has turned one already, that way, at that time
        pub(crate) turned: f32 = 0.0,
        pub(crate) at: f64 = 0.0,
    }
}

/// So many points turn a page, or one notch of a wheel
pub(crate) const PAGER_PULL: f32 = 60.0;

/// A wheel that goes on turning takes the next page after so many seconds
pub(crate) const PAGER_AGAIN: f64 = 0.4;

/// The number that moves the sheet
pub(crate) const PAGER_SHEET: &str = "sheet";

impl Ui {
    /// Where the pager `key` in the open node is, from 0.0 at the first page: 0.5 is halfway to the second. It has the slide and
    /// the fingers in it, for something that moves along: `ui.block(image: art, y: -80.0 * ui.pager_at("steps"))`.
    pub fn pager_at(&self, key: &str) -> f32 {
        todo!()
    }

    /// Shows page `current` of `count`. `.Some` with another one when the user turned to it with the wheel or a touchpad. One
    /// scroll turns one page, however long it is. The page follows the fingers and goes back when they stop too early. A
    /// change by the app slides too. The pages are one sheet: on the way to one further off those between them pass. What
    /// scrolls inside of a page goes first, and at its first and last page the scroll is for what's around it.
    ///
    /// The body is called with the number of the page to declare, and for each that's seen while they slide. It can change the
    /// page too, with a button on it: `if ui.button("Next") { app.page = i + 1 }`.
    pub fn pager(
        &mut self,
        key: &str,
        current: usize,
        count: usize,
        how: PagerLook,
        body: impl FnMut(&mut Ui, usize),
    ) -> Option<usize> {
        todo!()
    }
}
