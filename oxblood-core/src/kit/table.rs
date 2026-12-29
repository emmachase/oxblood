//! Tables: a header that stays, columns that can be made wider, and rows as in a list, so of any number.
//!
//! ```ignore
//! let cols = [sp.column("Name", 200.0, grow: 1.0), sp.column("Size", 80.0, align: .End)]
//! ui.table("files", cols, app.files.len(), 26.0) { ui, i =>
//!     let _ = ui.pick(mut app.picked, i, many: true)
//!     ui.cell { ui => ui.checkbox(app.files[i].name, mut app.files[i].on) }
//!     ui.cell_text("${app.files[i].size} KB")
//! }
//! if ui.sorted("files", mut app.sort) { sort_files(mut app) }
//! ```
//!
//! Everything asked by key works as for lists: [`Ui::reordered`], [`Ui::activated`] and [`Ui::show_row`]. The table doesn't
//! know what's in the cells, so sorting is up to the app.

use crate::*;

/// Column widths are in points. Once the user has made one wider or narrower, that counts instead.
#[derive(Clone, Debug)]
pub struct Column {
    pub name: String,
    pub w: f32,
    /// The share it gets of the width the columns leave
    pub grow: f32,
    pub min_w: f32,
    /// Where the text is, in the header and the cells
    pub align: Align,
    /// Pressing its header doesn't sort
    pub no_sort: bool,
}

impl Column {
    pub fn new(name: String) -> Self {
        Self { name, w: 120.0, grow: 0.0, min_w: 32.0, align: Align::Start, no_sort: false }
    }
}

options! {
    /// The labels of [`column`].
    #[derive(Clone, Copy, Debug)]
    pub struct ColumnHow {
        pub grow: f32 = 0.0,
        pub min_w: f32 = 32.0,
        pub align: Align = Align::Start,
        pub no_sort: bool = false,
    }
}

pub fn column(name: &str, w: f32, how: ColumnHow) -> Column {
    todo!()
}

defaults! {
    /// By which column the app has sorted its rows, [`NIL`] for none.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Sort {
        pub col: u32 = NIL,
        pub down: bool = false,
    }
}

/// The sort of a table as the app last told it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TableSort {
    pub(crate) table: u64,
    pub(crate) sort: Sort,
    pub(crate) frame: u64,
}

defaults! {
    /// A table while its rows are declared.
    #[derive(Clone, Debug)]
    pub(crate) struct OpenTable {
        /// Where every column starts, and where the last one ends
        pub(crate) lefts: Vec<f32> = Vec::new(),
        pub(crate) aligns: Vec<Align> = Vec::new(),
        /// Columns that can be seen
        pub(crate) from: usize = 0,
        pub(crate) to: usize = 0,
        /// The one [`Ui::cell`] is for
        pub(crate) next: usize = 0,
    }
}

defaults! {
    /// What a table remembers: widths the user chose, [`UNSET`] for the others.
    #[derive(Clone, Debug)]
    pub(crate) struct TableWidths {
        pub(crate) all: Vec<f32> = Vec::new(),
    }
}

pub(crate) const TABLE_ROWS: &str = "rows";

impl Ui {
    /// `count` rows of `h` points. Without a `pad_x` in their style, cells have the theme's gap at both sides.
    pub fn table(
        &mut self,
        key: &str,
        columns: &[Column],
        count: usize,
        h: f32,
        how: Rows,
        body: impl FnMut(&mut Ui, usize),
    ) {
        todo!()
    }

    /// The next cell of the row, with anything in it. The body isn't called when its column can't be seen.
    pub fn cell(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// The next cell with only a line of text, which costs half as much as [`Ui::cell`].
    pub fn cell_text(&mut self, text: &str, style: Style) {
        todo!()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CellAt {
    pub(crate) col: usize,
    pub(crate) w: f32,
    pub(crate) align: Align,
}

impl Align {
    pub(crate) fn as_justify(self) -> Justify {
        todo!()
    }
}

impl Ui {
    /// The header of a column was pressed: `sort` is by that column now, or the other way around if it was already. Sort the
    /// rows when this is true. Without this call headers can't be pressed.
    pub fn sorted(&mut self, key: &str, sort: &mut Sort) -> bool {
        todo!()
    }

    /// The widths the user gave the columns of a table, [`UNSET`] for the others. To keep them, use them as the columns' own
    /// widths the next time.
    pub fn column_widths(&mut self, key: &str) -> Vec<f32> {
        todo!()
    }

    /// The corner of a box as an arrow that points down, turned by `turn`: 0.25 to the left, -0.25 to the right.
    pub(crate) fn chevron(&mut self, turn: f32, color: Color, side: f32) {
        todo!()
    }
}
