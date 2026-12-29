//! Sizes and places every node: [`Node::rect`], [`Node::content`] and [`Node::para`].
//!
//! Widths never depend on heights, so nothing is solved twice. For the tree, and then for each placed node:
//!   1. from the leaves up, how wide everything wants to be and how narrow it can get ([`measure`])
//!   2. from the root down, how wide it is and where ([`arrange_inside`])
//!   3. and 4. the same for heights, with texts wrapped to their width in between
//! All of it runs over [`LBox`], a small copy of what matters in a [`Style`], with 0 for x and 1 for y.

mod flex;
mod grid;
mod place;

use crate::*;

pub use flex::*;
pub use grid::*;
pub use place::*;

/// A node while it's laid out. Arrays are for x and y.
#[derive(Clone, Debug)]
pub(crate) struct LBox {
    pub(crate) parent: u32,
    /// Children in the flow only
    pub(crate) first: u32,
    pub(crate) last: u32,
    pub(crate) next: u32,
    /// Where its descendants end
    pub(crate) end: u32,
    /// The root of the tree it's laid out with: a node that isn't in a flow, or [`NIL`] for one that plays its `exit`
    pub(crate) layer: u32,
    pub(crate) para: u32,
    pub(crate) kept: u32,
    pub(crate) lines: u32,
    pub(crate) nowrap: bool,
    pub(crate) text_align: Align,
    pub(crate) flow: Flow,
    pub(crate) align: Align,
    pub(crate) justify: Justify,
    /// Across its parent
    pub(crate) own: Align,
    /// Its first line is the one its parent stands on
    pub(crate) leads: bool,
    pub(crate) wrap: bool,
    /// The first of its line in a wrapping row
    pub(crate) breaks: bool,
    pub(crate) scrolls: [bool; 2],
    pub(crate) len: [Len; 2],
    pub(crate) min: [f32; 2],
    pub(crate) max: [f32; 2],
    pub(crate) aspect: f32,
    pub(crate) gap: f32,
    pub(crate) gap_cross: f32,
    pub(crate) before: [f32; 2],
    pub(crate) after: [f32; 2],
    pub(crate) cols: u32,
    pub(crate) col_min: f32,
    /// Where its columns are in [`GridWork::columns`], [`NIL`] for equal ones
    pub(crate) track: u32,
    /// As a cell of a grid
    pub(crate) col: u32,
    pub(crate) row: u32,
    pub(crate) span: u32,
    pub(crate) row_span: u32,
    /// The smallest and the preferred size
    pub(crate) low: [f32; 2],
    pub(crate) fit: [f32; 2],
    pub(crate) at: [f32; 2],
    pub(crate) size: [f32; 2],
    pub(crate) content: [f32; 2],
    /// In the window
    pub(crate) win: [f32; 2],
    /// From its top to where its first line of text stands, not set without text. Only when something is aligned to it.
    pub(crate) base: f32,
    /// A picture in its own size, which shrinks but doesn't stretch
    pub(crate) natural: bool,
    /// Scrolled to the end, it stays there
    pub(crate) sticks: bool,
    /// How many absolute children still have to be placed
    pub(crate) board: u32,
    /// Out of the flow and already placed
    pub(crate) placed: bool,
}

impl LBox {
    pub(crate) fn new(
        parent: u32,
        end: u32,
        layer: u32,
        kept: u32,
        lines: u32,
        nowrap: bool,
        text_align: Align,
        flow: Flow,
        align: Align,
        justify: Justify,
        own: Align,
        leads: bool,
        wrap: bool,
        scrolls: [bool; 2],
        len: [Len; 2],
        min: [f32; 2],
        max: [f32; 2],
        aspect: f32,
        gap: f32,
        gap_cross: f32,
        before: [f32; 2],
        after: [f32; 2],
        cols: u32,
        col_min: f32,
        sticks: bool,
    ) -> Self {
        Self {
            parent,
            first: NIL,
            last: NIL,
            next: NIL,
            end,
            layer,
            para: NIL,
            kept,
            lines,
            nowrap,
            text_align,
            flow,
            align,
            justify,
            own,
            leads,
            wrap,
            breaks: false,
            scrolls,
            len,
            min,
            max,
            aspect,
            gap,
            gap_cross,
            before,
            after,
            cols,
            col_min,
            track: NIL,
            col: 0,
            row: 0,
            span: 1,
            row_span: 1,
            low: [0.0f32; 2],
            fit: [0.0f32; 2],
            at: [0.0f32; 2],
            size: [0.0f32; 2],
            content: [0.0f32; 2],
            win: [0.0f32; 2],
            base: UNSET,
            natural: false,
            sticks,
            board: 0,
            placed: false,
        }
    }
}

pub(crate) fn layout(ui: &mut Ui) {
    todo!()
}

impl Ui {
    /// Another pass, or another frame when there were enough. But only one, for an app that never settles.
    pub(crate) fn lay_again(&mut self) {
        todo!()
    }
}

/// How often the app declares for one frame at most, also when it never settles.
pub const MOST_PASSES: u32 = 3;

/// Lays out what's inside root `r` for a width, up to how high everything wants to be.
pub(crate) fn layer_widths(ui: &mut Ui, boxes: &mut Vec<LBox>, flex: &mut Vec<FlexItem>, r: u32, w: f32) {
    todo!()
}

/// Lays out what's inside root `r` for a height, after [`layer_widths`].
pub(crate) fn layer_heights(ui: &mut Ui, boxes: &mut Vec<LBox>, flex: &mut Vec<FlexItem>, r: u32, h: f32) {
    todo!()
}

/// Notes how far a node can scroll, and keeps it inside.
pub(crate) fn keep_scroll(ui: &mut Ui, b: &LBox) {
    todo!()
}
