//! Selecting plain text with the pointer, in one text or through many, and copying it.
//!
//! `selectable` on a text lets it be selected by itself. On a container all text in it is one selection, from its start to
//! its end as declared. Text on something that's pressed, and in fields, has no part in it. There's one selection in a
//! window at a time. It goes away with a press anywhere else, except in menus and on what has `keep_focus`.
//!
//! ```ignore
//! ui.col(selectable: true) { ui => for p in app.report { ui.text(p) } }
//! ```
//!
//! A list, table or grid of tiles always is a selection of its own, also in a selectable container. It's told by the
//! numbers of rows ([`Rows::first`] plus index), so it stays when rows leave the view, are added at the end or dropped from
//! the start. Rows that aren't declared have no text to copy, so the app gives it, see [`Ui::copy_rows`].

use crate::*;

defaults! {
    /// A place in a selectable text.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct PickSpot {
        /// Of a list, otherwise 0
        pub(crate) row: i64 = 0,
        /// The text, or 0 for the start or the end of all that's in the row
        pub(crate) id: u64 = 0,
        /// In bytes of the text. Without a text 0 is the start and [`ROW_END`] the end.
        pub(crate) at: usize = 0,
        /// What the text was, to notice when it's another one
        pub(crate) len: usize = 0,
        pub(crate) hash: u64 = 0,
    }
}

pub(crate) const ROW_END: usize = usize::MAX;

defaults! {
    /// The text of a list's row up to an end of the selection and after it, as it was when the row was last declared, and
    /// whether that end is at the start or the end of the row.
    #[derive(Clone, Debug)]
    pub(crate) struct SpotText {
        pub(crate) head: Str = Str::EMPTY,
        pub(crate) tail: Str = Str::EMPTY,
        pub(crate) at_start: bool = true,
        pub(crate) at_end: bool = true,
    }
}

defaults! {
    /// What's selected.
    #[derive(Clone, Debug)]
    pub(crate) struct TextPick {
        /// The text, container or list, 0 for none
        pub(crate) scope: u64 = 0,
        /// What a list is asked by, 0 for others, its rows, and whether the app gives their text
        pub(crate) list: u64 = 0,
        pub(crate) first: i64 = 0,
        pub(crate) count: i64 = 0,
        pub(crate) given: bool = false,
        /// Everything between these two. The first stays where it is while the pointer or Shift moves the other.
        pub(crate) anchor: PickSpot = PickSpot::DEFAULT,
        pub(crate) caret: PickSpot = PickSpot::DEFAULT,
        /// The caret comes first
        pub(crate) turned: bool = false,
        /// What was pressed: a place, a word or a line, up to byte `pivot_to` of the same text. The anchor is one of its ends.
        pub(crate) pivot: PickSpot = PickSpot::DEFAULT,
        pub(crate) pivot_to: usize = 0,
        pub(crate) clicks: u32 = 1,
        /// For so many frames the selection follows what moves under the pointer
        pub(crate) follows: u32 = 0,
        /// Every declared text that's selected, by node, for painting
        pub(crate) chosen: Vec<ChosenText> = Vec::new(),
        pub(crate) anchor_text: SpotText = SpotText::DEFAULT,
        pub(crate) caret_text: SpotText = SpotText::DEFAULT,
        /// All of it when it's in one row
        pub(crate) in_row: Str = Str::EMPTY,
        /// The frame in which it should be copied, 0 for no
        pub(crate) copy_at: usize = 0,
    }
}

/// A part of a text. `past` when the selection goes on below it, which is seen as a selected line break.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChosenText {
    pub(crate) id: u64,
    pub(crate) node: u32,
    pub(crate) part: EditRange,
    pub(crate) past: bool,
}

impl ChosenText {
    pub(crate) fn new(id: u64, node: u32, part: EditRange) -> Self {
        Self { id, node, part, past: false }
    }
}

/// A text that can be selected, in the order they're declared.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PickText {
    pub(crate) node: u32,
    pub(crate) row: i64,
}

/// A list whose text can be selected, and its declared rows. Kept in [`Rolls`] until the next tree.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextList {
    pub(crate) node: u32,
    pub(crate) told: u64,
    pub(crate) first: i64,
    pub(crate) count: i64,
    pub(crate) picks: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TextRow {
    pub(crate) node: u32,
    pub(crate) list: u32,
    pub(crate) row: i64,
}

impl Ui {
    /// The node that says that the text in the open one can be selected, for lists.
    pub(crate) fn in_selectable(&self) -> bool {
        todo!()
    }
}

/// The text, container or list whose selection node `n` belongs to, or [`NIL`].
pub(crate) fn text_scope(ui: &Ui, n: u32) -> u32 {
    todo!()
}

impl Ui {
    /// The text the user has selected. Of a list it's only what's declared, use [`Ui::copy_selected`] to copy all of it.
    pub fn selected_text(&self) -> String {
        todo!()
    }

    /// Whether the user has selected text.
    pub fn has_selected_text(&self) -> bool {
        todo!()
    }

    /// Which bytes of a node's text are selected, for painting. Empty for none. `to` is one more than there are when the
    /// selection goes on below.
    pub fn selected_in(&self, n: u32) -> EditRange {
        todo!()
    }
}

/// The left button went down on `hit`. False when there's no text to select.
pub(crate) fn press_selectable(ui: &mut Ui, hit: u32, at: Vec2, clicks: u32, mods: Mods) -> bool {
    todo!()
}

/// `true` when the pointer is selecting, so it doesn't drag anything else.
pub(crate) fn drag_selection(ui: &mut Ui, to: Vec2) -> bool {
    todo!()
}

/// Before the app declares: while the pointer selects and is outside of what the text scrolls in, that scrolls on.
pub(crate) fn scroll_selecting(ui: &mut Ui) {
    todo!()
}

/// After layout: finds what's selected in the new tree. A selection ends with what it's in, and when a text at one of its
/// ends becomes another one, but not when that only gets longer.
pub(crate) fn settle_selection(ui: &mut Ui) {
    todo!()
}

pub(crate) const WITH_COMMAND: Mods = Mods { ctrl: true, ..Mods::DEFAULT };

/// Ctrl+C and Ctrl+A for selected plain text, when no field has the keyboard.
pub(crate) fn copies_selection(ui: &mut Ui, key: Key, mods: Mods) -> bool {
    todo!()
}

impl Ui {
    /// Puts the text the user has selected on the clipboard, as Ctrl+C does. For a button with `keep_focus` or an item of a
    /// menu. False when nothing is selected.
    pub fn copy_selected(&mut self) -> bool {
        todo!()
    }

    /// Gives the text of a list's rows when they're copied, by index. Call it beside a list, table or tiles whose text can be
    /// selected, in the same node. Without it only rows that are declared can be copied, and the lint says so.
    /// ```ignore
    /// ui.list("log", app.lines.len(), 20.0, style: .{ h: .Fill, selectable: true }) { ui, i => ui.text(app.lines[i]) }
    /// ui.copy_rows("log") { i => app.lines[i].clone() }
    /// ```
    /// It's only asked for rows that are selected as a whole, when they are copied. There's a line break between rows, and of
    /// the first and the last row what's selected is copied as it was seen.
    pub fn copy_rows(&mut self, key: &str, text: impl FnMut(usize) -> String) {
        todo!()
    }

    /// How many rows the list, table or tiles at `n` have, when their text can be selected but the app doesn't give that of rows
    /// that aren't declared. For the lint.
    pub fn list_without_text(&self, n: u32) -> Option<u32> {
        todo!()
    }
}
