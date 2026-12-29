//! Lists of any length, which only declare the rows that can be seen:
//!
//! ```ignore
//! ui.list("files", app.files.len(), 28.0, reorder: true) { ui, i =>
//!     if ui.pick(mut app.picked, i, many: true) { .. }
//!     ui.text(app.files[i].name)
//! }
//! if ui.reordered("files") is .Some(m) { m.apply(mut app.files) }
//! if ui.activated("files") is .Some(i) { open(app.files[i]) }
//! ```
//!
//! What happened is asked for by key, or by the row, because a call can't change a part of the app and also have a body
//! that uses the app.

use crate::*;

options! {
    /// How a list works, after its key, how many rows it has and how high they are.
    #[derive(Clone, Debug)]
    pub struct Rows {
        /// The number of row 0. When rows are added before the others make it less by as many, when some are dropped from
        /// the start make it more: then all others are known to be the same, and what's in view stays in view.
        pub first: i64 = 0,
        /// Rows are as high as what's in them, and the height given is only about how much that is
        pub vary: bool = false,
        /// Scrolled to the end, it stays there when rows are added
        pub stick_end: bool = false,
        /// Rows can be dragged to another place, or moved with Alt and arrow keys, see [`Ui::reordered`]
        pub reorder: bool = false,
        /// Every row. A column if this doesn't say something else, with what's in it in the middle when all are the same height.
        pub row: Style = Style::DEFAULT,
        /// The whole list
        pub style: Style = Style::DEFAULT,
    }
}

/// Something about a row until the one it's for takes it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowNote {
    pub(crate) list: u64,
    pub(crate) kind: RowNoteKind,
    pub(crate) a: usize,
    pub(crate) b: usize,
    pub(crate) frame: u64,
}

impl RowNote {
    pub(crate) fn new(list: u64, kind: RowNoteKind, a: usize, frame: u64) -> Self {
        Self { list, kind, a, b: 0, frame }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowNoteKind {
    Show,
    Moved,
    Activated,
    Sorted,
    Closed,
    Enter,
}

/// What the keyboard does to the selection
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowKey {
    None,
    Go,
    Toggle,
    All,
}

/// A list while its rows are declared, for [`Ui::pick`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenList {
    pub(crate) node: u32,
    pub(crate) first: i64,
    pub(crate) count: usize,
    pub(crate) row: u32,
    /// Index in [`Ui::said`]
    pub(crate) said: u32,
    pub(crate) key: RowKey,
    pub(crate) mods: Mods,
    pub(crate) cursor: i64,
    pub(crate) picks: bool,
    pub(crate) single: bool,
    /// The focus should be seen on the row of the cursor
    pub(crate) lit: bool,
    /// Its text can be selected
    pub(crate) texts: bool,
}

impl OpenList {
    pub(crate) fn new(node: u32, first: i64, count: usize, cursor: i64, picks: bool, single: bool) -> Self {
        Self {
            node,
            first,
            count,
            row: NIL,
            said: 0,
            key: RowKey::None,
            mods: Mods::DEFAULT,
            cursor,
            picks,
            single,
            lit: false,
            texts: false,
        }
    }
}

defaults! {
    /// What kind of list, for what's made of one.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ListKind {
        /// Whose notes these are, 0 for the list itself
        pub(crate) told: u64 = 0,
        pub(crate) role: Role = Role::List,
        pub(crate) row_role: Role = Role::ListItem,
    }
}

impl Ui {
    /// `count` rows that are `h` high, see [`Rows`] for more. In the body the row is the open node.
    ///
    /// A list without a height is as high as its rows, but never higher than the window, so that it never declares all of
    /// many. Then it scrolls by itself, also in a page that scrolls. Give those that may get long an `h` in their style, or
    /// `h: .Fill` in something that has a height.
    pub fn list(&mut self, key: &str, count: usize, h: f32, how: Rows, body: impl FnMut(&mut Ui, usize)) {
        todo!()
    }

    pub(crate) fn rows_of(
        &mut self,
        key: &str,
        count: usize,
        h: f32,
        kind: ListKind,
        how: Rows,
        body: impl FnMut(&mut Ui, usize),
    ) {
        todo!()
    }
}

/// Notes a list whose text can be selected, and says whether it can.
pub(crate) fn list_texts(ui: &mut Ui, l: TextList) -> bool {
    todo!()
}

impl Ui {
    /// How many rows the list, table or tiles at `n` have, when it's only the window that keeps them from being as high as all
    /// of those, in something that scrolls too. For the lint.
    pub fn list_without_height(&self, n: u32) -> Option<u32> {
        todo!()
    }
}

/// Once the rows are declared and the list is the open node again.
pub(crate) fn end_items(ui: &mut Ui, st: &mut ListPlace, inner: usize, scope: u64, count: usize, reorder: bool) {
    todo!()
}

/// The padding goes inside of what scrolls.
pub(crate) fn clear_padding(s: &mut Style) {
    todo!()
}

/// The same for all rows of a list in this frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowsNow {
    pub(crate) l: ListShape,
    pub(crate) v: ListView,
    pub(crate) told: u64,
    pub(crate) pad: Edges,
    pub(crate) held: Vec2,
    pub(crate) reorder: bool,
}

pub(crate) fn short_count(n: usize) -> u32 {
    todo!()
}

impl Theme {
    /// The background of something selected. Text can be read on it in every color the theme has for text.
    pub fn picked(self) -> Color {
        todo!()
    }
}

/// A row or tile by number and index.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ItemNow {
    pub(crate) n: i64,
    pub(crate) i: usize,
    pub(crate) count: usize,
    pub(crate) told: u64,
    pub(crate) reorder: bool,
}

/// Declares a row or tile with what can happen to it. Says its node, and whether it was let go after dragging.
pub(crate) fn list_item(
    ui: &mut Ui,
    st: &mut ListPlace,
    c: ItemNow,
    style: Style,
    body: impl FnMut(&mut Ui, usize),
) -> (u32, bool) {
    todo!()
}

/// What's dragged is out of the flow, over the others.
pub(crate) fn lift_up(ui: &Ui, style: &mut Style) {
    todo!()
}

impl Ui {
    /// Leaves a note for whoever asks, now or in the next pass.
    pub(crate) fn note(&mut self, list: u64, kind: RowNoteKind, a: usize, b: usize) {
        todo!()
    }

    pub(crate) fn take_note(&mut self, list: u64, kind: RowNoteKind) -> Option<RowNote> {
        todo!()
    }

    /// Brings a row of a list, table or grid of tiles into view, by its index. Call it beside the list, in the same node.
    pub fn show_row(&mut self, key: &str, i: usize) {
        todo!()
    }

    /// A row, tile or tab was dragged somewhere else. The app moves it, see [`Moved::apply`].
    pub fn reordered(&mut self, key: &str) -> Option<Moved> {
        todo!()
    }

    /// A row was pressed twice, or Enter was pressed on it. Its rows have to use [`Ui::pick`].
    pub fn activated(&mut self, key: &str) -> Option<usize> {
        todo!()
    }
}

options! {
    /// How rows are selected.
    #[derive(Clone, Copy, Debug)]
    pub struct Pick {
        /// More than one, with Ctrl and Shift
        pub many: bool = false,
    }
}

/// What the user wants selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PickAct {
    None,
    Only(u64),
    Toggle(u64),
    Extend(u64, bool),
    All,
}

impl Ui {
    /// Lets row `i` be selected, in the body of a list or table. True when the user changed the selection.
    pub fn pick(&mut self, picked: &mut Picked, i: usize, how: Pick) -> bool {
        todo!()
    }

    /// The same for one row that's always selected: `ui.pick_one(mut app.current, i)`.
    pub fn pick_one(&mut self, current: &mut usize, i: usize) -> bool {
        todo!()
    }

    /// Takes the first key that `wants` something from it, when the open node has the focus.
    pub(crate) fn take_key(&mut self, wants: impl FnMut(Key, Mods) -> bool) -> Option<(Key, Mods)> {
        todo!()
    }

    /// The same for the node `id`, which may come later.
    pub(crate) fn take_key_of(&mut self, id: u64, wants: impl FnMut(Key, Mods) -> bool) -> Option<(Key, Mods)> {
        todo!()
    }
}

/// What the cursor moves through: rows, or tiles with several in a row.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Items {
    pub(crate) first: i64,
    pub(crate) count: i64,
    pub(crate) cols: i64,
}

impl Items {
    pub(crate) fn new(first: i64, count: i64) -> Self {
        Self { first, count, cols: 1 }
    }
}

/// How near to an edge the pointer scrolls while dragging, and points per second for each point nearer
pub(crate) const DRAG_EDGE: f32 = 32.0;

pub(crate) const DRAG_EDGE_SPEED: f32 = 20.0;

/// Before the rows are found: scrolls while something is dragged to an edge, and ends what moving it left behind.
pub(crate) fn settle_drag(ui: &mut Ui, st: &mut ListPlace, l: ListShape, told: u64) {
    todo!()
}

/// Where the top left of what's dragged is in the content.
pub(crate) fn held_at(ui: &Ui, st: ListPlace, l: ListShape) -> Vec2 {
    todo!()
}

/// Lets the open row or tile `n` be dragged. True when it was let go after that.
pub(crate) fn take_item(ui: &mut Ui, st: &mut ListPlace, n: i64) -> bool {
    todo!()
}

pub(crate) fn let_land(ui: &mut Ui, st: &mut ListPlace, told: u64, first: i64, from: i64, off: Vec2) {
    todo!()
}

/// In the frame after something moved: rows have other content now, so they are where they belong at once, and only the
/// one that moved comes from where it was let go.
pub(crate) fn land(ui: &mut Ui, st: ListPlace, n: i64) {
    todo!()
}
