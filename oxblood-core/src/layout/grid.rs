//! Grids: which columns and rows a cell covers, and how wide and high those are.
//!
//! Cells go from left to right, and into the next row when there isn't room. A cell takes the first place after the one
//! before it where all of its `span` columns are free, so it flows around what still reaches down from above with
//! `row_span`. Holes stay empty, the order is always the one of the children. A `span` wider than the grid is cut to it.
//! A row that no cell starts in doesn't exist, so a `row_span` past the last row is cut to it, and a large one simply
//! means all the way down.
//!
//! Without `columns` all are equally wide. With it, a column has a [`Len`] as if it were a child of a row:
//!   - [`Len::Fit`] is as wide as its widest cell. When there's too little room, all of these get narrower in proportion to
//!     what they can give, down to their longest word, and texts in them wrap.
//!   - [`Len::Fill`] and [`Len::Share`] divide what the others leave, and are never narrower than the longest word. Texts wrap.
//!   - [`Len::Px`] stays as it is, and [`Len::Part`] is of the inside of the grid.
//!
//! When it's too narrow even so, columns stick out at the right. Room that nobody fills stays empty there.
//!
//! `min_w` and `max_w` of a cell count for how much it asks of its columns. The column isn't limited by them: a cell with
//! a `max_w` in a wider column is placed in it with `align`, which is for both directions.
//!
//! A cell over several columns asks only for what they're missing together. If some of them fill, these take it in
//! proportion to their shares and the others don't grow. Otherwise the [`Len::Fit`] ones do, each by the same. [`Len::Px`] never
//! grows, and what doesn't fit in it sticks out. Cells with a smaller `span` are asked first.
//!
//! Rows are as high as their highest cell and never lower. A row with a cell that fills shares what's left of the height.
//! `row_span` works like `span`: what's missing goes to the rows that fill, or to all of them evenly. When a cell over
//! several rows fills and none of its rows does so already, they all do.
//!
//! Cells with [`Align::Baseline`] stand on one line with the others of the row they start in, and at the left of their column.

use super::flex::{moved, siblings};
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
const MOST_ROWS: u32 = 10000;

/// And no more columns than this fit next to each other, however small they are and wide the grid is.
const MOST_COLUMNS: f32 = 1000.0;

impl LBox {
    /// Notes the columns of a grid.
    pub(crate) fn use_columns(&mut self, work: &mut GridWork, columns: &[Len]) {
        if columns.is_empty() {
            return;
        }
        self.track = work.columns.len() as u32;
        self.cols = columns.len() as u32;
        work.columns.extend_from_slice(columns);
    }

    /// Notes how many columns and rows a cell covers.
    pub(crate) fn use_spans(&mut self, s: &Style) {
        self.span = s.span.max(1);
        self.row_span = s.row_span.clamp(1, MOST_ROWS);
    }

    /// The first column or row it covers.
    #[inline]
    fn track_from(&self, a: usize) -> usize {
        (if a == 0 { self.col } else { self.row }) as usize
    }

    #[inline]
    fn track_count(&self, a: usize) -> usize {
        (if a == 0 { self.span } else { self.row_span }) as usize
    }

    #[inline]
    fn track_gap(&self, a: usize) -> f32 {
        if a == 0 { self.gap } else { self.gap_cross }
    }
}

/// Finds the place of every cell of grid `i`, whose number of columns is known.
fn place_cells(boxes: &mut [LBox], work: &mut GridWork, i: usize) {
    let LBox { cols, first, .. } = boxes[i];
    let free = &mut work.free;
    free.clear();
    free.resize(cols as usize, 0);
    let mut row = 0;
    let mut col = 0;
    let mut at = first;
    while at != NIL {
        let c = &mut boxes[at as usize];
        let span = c.span.min(cols);
        loop {
            let whole = col == 0;
            // How many columns next to each other are free up to `col`
            let mut run = 0;
            while col < cols && run < span {
                run = if free[col as usize] <= row { run + 1 } else { 0 };
                col += 1;
            }
            if run == span {
                break;
            }
            col = 0;
            row = if whole { next_free(free, row) } else { row + 1 };
        }
        c.span = span;
        c.col = col - span;
        c.row = row;
        free[c.col as usize..col as usize].fill(row + c.row_span);
        at = c.next;
    }
    drop_empty_rows(boxes, first);
}

/// The next row where another column gets free, after `row` had no room.
fn next_free(free: &[u32], row: u32) -> u32 {
    free.iter().copied().filter(|&f| f > row).min().unwrap_or(NIL)
}

/// Counts only rows that a cell starts in, for the cells from `first` on. They are in the order of their rows.
fn drop_empty_rows(boxes: &mut [LBox], first: u32) {
    let mut at = first;
    let mut last = boxes[at as usize].row;
    let mut row = 0;
    while at != NIL {
        let LBox { row: own, row_span, next, .. } = boxes[at as usize];
        if own != last {
            row += 1;
        }
        last = own;
        if row_span > 1 {
            let mut rows = 1;
            let mut seen = own;
            for (_, below) in siblings(boxes, next, NIL).take_while(|(_, b)| b.row < own + row_span) {
                if below.row != seen {
                    rows += 1;
                }
                seen = below.row;
            }
            boxes[at as usize].row_span = rows;
        }
        boxes[at as usize].row = row;
        at = next;
    }
}

/// How little room the cells of grid `i` can do with and how much they want, without the padding.
/// Going down, `flex` has the rows afterwards.
pub(crate) fn measure_grid(
    boxes: &mut [LBox],
    flex: &mut Vec<FlexItem>,
    work: &mut GridWork,
    a: usize,
    i: usize,
) -> (f32, f32) {
    if a == 0 {
        let b = &mut boxes[i];
        if b.cols == 0 && !is_set(b.col_min) {
            b.cols = 1;
        }
        let equal = b.track == NIL;
        // With `col_min` it's not known yet how many there are
        if b.cols > 0 {
            place_cells(boxes, work, i);
        }
        if equal {
            return measure_equal(boxes, i);
        }
    }
    ask_cells(boxes, flex, work, a, i, UNSET);
    let mut low = 0.0;
    let mut fit = 0.0;
    let mut share: f32 = 0.0;
    let mut weights = 0.0;
    for t in &*flex {
        low += t.low;
        if a == 0 && t.weight > 0.0 {
            share = share.max(t.basis / t.weight);
            weights += t.weight;
        } else {
            fit += t.basis;
        }
    }
    let gaps = boxes[i].track_gap(a) * (flex.len() - 1) as f32;
    fit += share * weights + gaps;
    (if a == 0 { low + gaps } else { fit }, fit)
}

/// The same for columns that are all as wide as the one that needs the most.
fn measure_equal(boxes: &[LBox], i: usize) -> (f32, f32) {
    let b = &boxes[i];
    let mut low: f32 = 0.0;
    let mut fit: f32 = 0.0;
    // As a float, since a span may be as large as there is to mean all columns
    let mut count = 0.0;
    for (_, c) in siblings(boxes, b.first, NIL) {
        let n = c.span as f32;
        let gaps = b.gap * (n - 1.0);
        low = low.max((c.low_across(0) - gaps) / n);
        fit = fit.max((c.fit[0] - gaps) / n);
        count += n;
    }
    if b.cols == 0 {
        // All of them next to each other
        return (b.col_min, fit.max(b.col_min) * count + b.gap * (count - 1.0));
    }
    let gaps = b.gap * (b.cols - 1) as f32;
    (low * b.cols as f32 + gaps, fit * b.cols as f32 + gaps)
}

/// Fills `flex` with the columns or rows of grid `i`, each with how much its cells need. `inner` is the room there is, or
/// [`UNSET`] as long as that isn't known.
fn ask_cells(boxes: &[LBox], flex: &mut Vec<FlexItem>, work: &GridWork, a: usize, i: usize, inner: f32) {
    let b = &boxes[i];
    flex.clear();
    if a == 0 {
        let from = b.track as usize;
        flex.extend(work.columns[from..from + b.cols as usize].iter().map(|&len| column_item(len, inner)));
    } else {
        let rows = boxes[b.last as usize].row as usize + 1;
        flex.resize(rows, column_item(Len::Fit, inner));
        for (_, c) in siblings(boxes, b.first, NIL) {
            let row = &mut flex[c.row as usize];
            if c.own == Align::Baseline {
                row.base = row.base.max(c.stands());
            }
            if c.row_span == 1 {
                row.weight = row.weight.max(c.len[1].weight());
            }
        }
    }
    let gap = b.track_gap(a);
    let mut n = 1;
    while n > 0 {
        // The next larger span
        let mut more = 0;
        for (_, c) in siblings(boxes, b.first, NIL) {
            let count = c.track_count(a);
            if count == n {
                let from = c.track_from(a);
                let tracks = &mut flex[from..from + n];
                if a == 1 && n > 1 {
                    fill_rows(tracks, c.len[1].weight());
                }
                let above = if a == 1 && c.own == Align::Baseline { tracks[0].base - c.stands() } else { 0.0 };
                widen_tracks(tracks, gap, c.low_across(a) + above, c.fit[a] + above);
            } else if count > n && (more == 0 || count < more) {
                more = count;
            }
        }
        n = more;
    }
}

fn column_item(len: Len, inner: f32) -> FlexItem {
    let mut item = FlexItem::new(NIL, 0.0, 0.0, f32::INFINITY, len.weight());
    item.grows = true;
    match len {
        Len::Px(v) => {
            item.basis = v;
            item.low = v;
            item.grows = false;
        }
        Len::Part(p) if is_set(inner) => {
            item.basis = p * inner;
            item.grows = false;
        }
        _ => {}
    }
    item
}

/// Makes the rows of a cell that fills do so too, if none does.
fn fill_rows(rows: &mut [FlexItem], weight: f32) {
    if rows.iter().any(|t| t.weight > 0.0) {
        return;
    }
    let each = weight / rows.len() as f32;
    for t in rows {
        t.weight = each;
    }
}

/// Makes room for a cell that covers these tracks.
fn widen_tracks(tracks: &mut [FlexItem], gap: f32, low: f32, fit: f32) {
    let gaps = gap * (tracks.len() - 1) as f32;
    let mut have = gaps;
    let mut weights = 0.0;
    let mut growing = 0.0;
    for t in &*tracks {
        if t.weight > 0.0 {
            weights += t.weight;
        } else {
            have += t.basis;
            if t.grows {
                growing += 1.0;
            }
        }
    }
    let missing = fit - have;
    let mut lows = gaps;
    let mut give = 0.0;
    for t in &mut *tracks {
        if t.weight > 0.0 {
            t.basis = t.basis.max(missing * t.weight / weights);
        } else if weights == 0.0 && t.grows && missing > 0.0 {
            t.basis += missing / growing;
        }
        lows += t.low;
        give += (t.basis - t.low).max(0.0);
    }
    // The smallest sizes go up in proportion to how far they're from the preferred ones, so they never pass those
    if low <= lows || give <= 0.0 {
        return;
    }
    let part = ((low - lows) / give).min(1.0);
    for t in tracks {
        t.low += (t.basis - t.low).max(0.0) * part;
    }
}

/// Gives the cells of grid `i` their size and place.
pub(crate) fn arrange_grid(
    boxes: &mut [LBox],
    flex: &mut Vec<FlexItem>,
    work: &mut GridWork,
    a: usize,
    i: usize,
    start: f32,
    inner: f32,
) {
    let gap = boxes[i].track_gap(a);
    if a == 0 && boxes[i].track == NIL {
        equal_columns(boxes, flex, work, i, inner);
    } else {
        ask_cells(boxes, flex, work, a, i, inner);
        let scrolls = boxes[i].scrolls[a];
        for (t, item) in flex.iter_mut().enumerate() {
            // Rows don't get lower than their cells, and without a limit columns don't get narrower either
            if a == 1 || (scrolls && item.weight > 0.0) {
                item.low = item.basis;
            } else if work.columns[boxes[i].track as usize + t].is_share() {
                item.basis = item.low;
            }
        }
        let gaps = gap * (flex.len() - 1) as f32;
        distribute(flex, inner - gaps, a == 0 && !scrolls);
    }
    let mut x = start;
    for t in &mut *flex {
        t.at = x;
        x += t.size + gap;
    }
    let mut at = boxes[i].first;
    while at != NIL {
        let c = &mut boxes[at as usize];
        let from = c.track_from(a);
        let to = from + c.track_count(a) - 1;
        let first = flex[from];
        let room = if from == to { first.size } else { flex[to].at + flex[to].size - first.at };
        c.put(a, first.at, room, room, c.own, true);
        if a == 1 && c.own == Align::Baseline {
            c.at[1] += first.base - c.stands();
        }
        at = c.next;
    }
}

fn equal_columns(boxes: &mut [LBox], flex: &mut Vec<FlexItem>, work: &mut GridWork, i: usize, inner: f32) {
    let b = &mut boxes[i];
    let gap = b.gap;
    if b.cols == 0 {
        b.cols = ((inner + gap + WRAP_SLACK) / (b.col_min + gap).max(1.0)).clamp(1.0, MOST_COLUMNS) as u32;
        place_cells(boxes, work, i);
    }
    let cols = boxes[i].cols;
    let mut item = column_item(Len::Fit, inner);
    item.size = ((inner - gap * (cols - 1) as f32) / cols as f32).max(0.0);
    flex.clear();
    flex.resize(cols as usize, item);
}

/// Where the first line of text in grid `i` stands, right after [`measure_grid`] for its height.
pub(crate) fn grid_base(boxes: &[LBox], rows: &[FlexItem], i: usize) -> f32 {
    let b = &boxes[i];
    let mut y = b.before[1];
    let mut row = 0;
    let lead = leading(boxes, b.first);
    for (at, c) in siblings(boxes, b.first, NIL) {
        while row < c.row as usize {
            y += rows[row].basis + b.gap_cross;
            row += 1;
        }
        if is_set(c.base) && (lead == NIL || lead == at) {
            if c.own == Align::Baseline {
                return y + rows[row].base;
            }
            let mut h = b.gap_cross * (c.row_span - 1) as f32;
            for r in &rows[row..row + c.row_span as usize] {
                h += r.basis;
            }
            return y + c.base + moved(c.own, h - c.fit[1]);
        }
    }
    UNSET
}

#[cfg(test)]
mod tests;
