//! Panels that float next to something, and what all things that float share: growing out of the side they're on, hiding
//! with what they belong to, and what's open.
//!
//! The app says whether one is open and hears when the user closes it, see [`Closed`]. It isn't changed in place because a
//! body that uses `app` can't be in the same call as `mut app.open`:
//! ```ignore
//! ui.row { ui =>
//!     if ui.button("Filter") { app.filtering = !app.filtering }
//!     if (ui.popover(app.filtering, anchor: ui.last_id()) { ui =>
//!         let _ = ui.checkbox("Only unread", mut app.unread)
//!         if ui.button("Done") { ui.close() }
//!     }) is .Some(_) { app.filtering = false }
//! }
//! ```
//! The body can also just say `app.filtering = false`.

use crate::*;

defaults! {
    /// What menus, combos, toasts and tooltips remember between frames. One menu or list is open at a time, so none of them
    /// needs a place of its own.
    #[derive(Clone, Debug)]
    pub struct Floats {
        /// [`Ui::close`] was called and the thing around it hasn't heard yet
        pub(crate) closing: bool = false,
        /// [`Ui::enter_pressed`] was called and the dialog around it hasn't heard yet
        pub(crate) enter: bool = false,
        pub(crate) opened: Opened = Opened::DEFAULT,
        pub(crate) typed: Typed = Typed::DEFAULT,
        pub(crate) menus: Vec<MenuLevel> = Vec::new(),
        pub(crate) in_menus: Vec<MenuSpot> = Vec::new(),
        pub(crate) bar: Bar = Bar::DEFAULT,
        pub(crate) combo: ComboOpen = ComboOpen::DEFAULT,
        pub(crate) suggest: Suggesting = Suggesting::DEFAULT,
        pub(crate) tip: TipTime = TipTime::DEFAULT,
        pub(crate) toasts: Toasts = Toasts::DEFAULT,
    }
}

options! {
    /// The menu or list that's open, by the node it belongs to. For those where the app doesn't keep that itself.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Opened {
        pub(crate) owner: u64 = 0,
        /// The last pass its owner was declared in. If that's longer ago, nothing is open.
        pub(crate) seen: u64 = 0,
        /// Where in the window, for a menu at the pointer
        pub(crate) at: Vec2 = Vec2::DEFAULT,
        pub(crate) by_keyboard: bool = false,
        /// The menu bar the owner is in
        pub(crate) bar: u64 = 0,
    }
}

/// How something that was open got closed. It's told once, by [`Ui::popover`], [`Ui::menu`], [`Ui::dialog`] and [`Ui::sheet`],
/// and the app then doesn't declare it as open any more. Without that it stays, for one that asks first:
/// `.Some(_) => if app.changed { app.asking = true } else { app.editing = false }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// [`Ui::close`] was called in it. Choosing something in a menu does that too.
    Called,
    /// Escape was pressed
    Escape,
    /// A press somewhere else
    Outside,
    /// A sheet was pushed back to where it came from
    Pushed,
}

options! {
    /// How a popover is placed and looks.
    #[derive(Clone, Debug)]
    pub struct Popover {
        pub place: Place = Place::Below,
        /// How it lines up with the edges of what it's next to, `.Stretch` makes it at least as wide
        pub align: Align = Align::Start,
        /// The node it's next to, or the open one when 0. See [`Ui::last_id`].
        pub anchor: u64 = 0,
        /// Points at what it's next to
        pub arrow: bool = false,
        pub style: Style = Style::DEFAULT,
    }
}

impl Ui {
    /// A panel next to the open node or `anchor`, while `open`. `.Some` when it should close: by Escape, a press anywhere else
    /// or [`Ui::close`] in it. The focus goes to the first thing in it, and back afterwards.
    ///
    /// Give it a `label` or `key` in its style when there are two in one node.
    pub fn popover(&mut self, open: bool, how: Popover, body: impl FnOnce(&mut Ui)) -> Option<Closed> {
        todo!()
    }

    /// Closes the popover, menu or dialog around the open node.
    pub fn close(&mut self) {
        todo!()
    }

    /// Whether [`Ui::close`] was called in what's just been declared.
    pub(crate) fn take_close(&mut self) -> bool {
        todo!()
    }

    /// How the open node was closed, after its body. It has asked for the presses outside and the Escape it goes by.
    pub(crate) fn take_closed(&mut self) -> Option<Closed> {
        todo!()
    }

    /// The id of the node declared last in the open one, to put something next to it: `let b = ui.last_id()`. 0 for none.
    pub fn last_id(&self) -> u64 {
        todo!()
    }

    /// How everything that floats looks.
    pub(crate) fn panel_style(&self) -> Style {
        todo!()
    }

    /// The open node wasn't there in the last frame. True in every pass until it's seen.
    pub fn appears(&self) -> bool {
        todo!()
    }

    /// Starts a floating node, which grows out of what it's next to and can't be seen or used while that is out of view.
    /// Says whether it's new.
    pub(crate) fn start_float(&mut self, s: Style, arrow: bool) -> bool {
        todo!()
    }
}

/// How far an arrow sticks out, and half of how wide it is
pub(crate) const ARROW: f32 = 7.0;

/// The point of `r` that's nearest to `p`.
pub(crate) fn nearest_in(r: Rect, p: Vec2) -> Vec2 {
    todo!()
}

impl Look {
    /// Nodes scale around their middle. With this added to its `scale`, the point `from` of the node at `r` stays in place.
    pub(crate) fn grown_from(self, r: Rect, from: Vec2) -> Look {
        todo!()
    }
}

impl Ui {
    /// Nothing of a node can be seen, because it's scrolled away or cut off, or it's in a float for which that's true.
    pub fn is_out_of_view(&mut self, id: u64) -> bool {
        todo!()
    }

    /// Opens the menu or list of `owner`, and closes any other.
    pub(crate) fn open_for(&mut self, owner: u64, how: Opened) {
        todo!()
    }

    pub(crate) fn is_open_for(&mut self, owner: u64) -> bool {
        todo!()
    }

    pub(crate) fn close_for(&mut self, owner: u64) {
        todo!()
    }
}

defaults! {
    /// What was typed lately at the node `owner`.
    #[derive(Clone, Debug)]
    pub(crate) struct Typed {
        pub(crate) owner: u64 = 0,
        pub(crate) text: Str = Str::EMPTY,
        pub(crate) at: f64 = 0.0,
    }
}

/// A pause this long starts over.
pub(crate) const TYPING_PAUSE: f64 = 1.0;

impl Ui {
    /// Takes what was typed since the last pass. True when there's something new to look for in `ui.floats.typed.text`.
    /// Only while `owner` or something in it has the focus.
    pub(crate) fn take_typed(&mut self, owner: u64) -> bool {
        todo!()
    }

    /// Something is being typed at `owner`, so Space is a part of it.
    pub(crate) fn is_typing(&self, owner: u64) -> bool {
        todo!()
    }
}

/// The next name after `from` that starts with `typed`, or `from` itself if it still does. The same letter again and
/// again goes through all that start with it, as in the system's lists. `names.len()` when there's none.
pub(crate) fn find_typed(names: &[String], from: usize, typed: &str) -> usize {
    todo!()
}

/// `name` starts with `with`, in small or capital letters.
pub(crate) fn starts_like(name: &str, with: &str) -> bool {
    todo!()
}

impl Ui {
    /// [`Ui::shortcut_of`] for another node than the open one.
    pub(crate) fn shortcut_on(&mut self, node: u64, keys: Shortcut) -> bool {
        todo!()
    }

    /// A key without modifiers, on the open node.
    pub(crate) fn plain_key(&mut self, key: Key) -> bool {
        todo!()
    }
}
