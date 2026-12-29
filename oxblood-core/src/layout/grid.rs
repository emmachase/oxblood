//! Grids: which columns and rows a cell covers, and how wide and high those are.
//!
//! Cells go from left to right, and into the next row when there isn't room. A cell takes the first place after the one
//! before it where all of its `span` columns are free, so it flows around what still reaches down from above with
//! `row_span`. Holes stay empty, the order is always the one of the children. A `span` wider than the grid is cut to it.
//! A row that no cell starts in doesn't exist, so a `row_span` past the last row is cut to it, and a large one simply
//! means all the way down.
//!
//! Without `columns` all are equally wide. With it, a column has a [`Len`] as if it were a child of a row:
//!   - `.Fit` is as wide as its widest cell. When there's too little room, all of these get narrower in proportion to
//!     what they can give, down to their longest word, and texts in them wrap.
//!   - `.Fill` and `.Share` divide what the others leave, and are never narrower than the longest word. Texts wrap.
//!   - `.Px` stays as it is, and `.Part` is of the inside of the grid.
//! When it's too narrow even so, columns stick out at the right. Room that nobody fills stays empty there.
//!
//! `min_w` and `max_w` of a cell count for how much it asks of its columns. The column isn't limited by them: a cell with
//! a `max_w` in a wider column is placed in it with `align`, which is for both directions.
//!
//! A cell over several columns asks only for what they're missing together. If some of them fill, these take it in
//! proportion to their shares and the others don't grow. Otherwise the `.Fit` ones do, each by the same. `.Px` never
//! grows, and what doesn't fit in it sticks out. Cells with a smaller `span` are asked first.
//!
//! Rows are as high as their highest cell and never lower. A row with a cell that fills shares what's left of the height.
//! `row_span` works like `span`: what's missing goes to the rows that fill, or to all of them evenly. When a cell over
//! several rows fills and none of its rows does so already, they all do.
//!
//! Cells with `Align.Baseline` stand on one line with the others of the row they start in, and at the left of their column.

use crate::*;

defaults! {
    /// Buffers for grids, which stay from frame to frame.
    #[derive(Clone, Debug)]
    pub(crate) struct GridWork {
        /// The `columns` of all grids, from [`LBox::track`] on
        pub(crate) columns: Vec<Len> = Vec::new(),
        /// The first row that's free again, for every column
        pub(crate) free: Vec<u32> = Vec::new(),
    }
}

/// Row spans are cut to this, so that rows can be counted without a check.
pub(crate) const MOST_ROWS: u32 = 10000;

/// And no more columns than this fit next to each other, however small they are and wide the grid is.
pub(crate) const MOST_COLUMNS: f32 = 1000.0;

impl LBox {
    /// Notes the columns of a grid.
    pub(crate) fn use_columns(&mut self, work: &mut GridWork, columns: &[Len]) {
        todo!()
    }

    /// Notes how many columns and rows a cell covers.
    pub(crate) fn use_spans(&mut self, s: &Style) {
        todo!()
    }
}

/// How little room the cells of grid `i` can do with and how much they want, without the padding.
/// Going down, `flex` has the rows afterwards.
pub(crate) fn measure_grid(
    boxes: &mut Vec<LBox>,
    flex: &mut Vec<FlexItem>,
    work: &mut GridWork,
    a: usize,
    i: u32,
) -> (f32, f32) {
    todo!()
}

/// Gives the cells of grid `i` their size and place.
pub(crate) fn arrange_grid(
    boxes: &mut Vec<LBox>,
    flex: &mut Vec<FlexItem>,
    work: &mut GridWork,
    a: usize,
    i: u32,
    start: f32,
    inner: f32,
) {
    todo!()
}

/// Where the first line of text in grid `i` stands, right after [`measure_grid`] for its height.
pub(crate) fn grid_base(boxes: &[LBox], rows: &[FlexItem], i: u32) -> f32 {
    todo!()
}
