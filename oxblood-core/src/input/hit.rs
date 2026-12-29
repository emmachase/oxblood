//! What's where: which node is on top, and which of the nodes around it wants something.

use crate::*;

pub const ASK_PRESS: u32 = 1;

pub const ASK_RIGHT: u32 = 2;

pub const ASK_DRAG: u32 = 4;

pub const ASK_WHEEL: u32 = 8;

pub const ASK_FILES: u32 = 16;

/// Presses outside of it, and Escape
pub const ASK_OUTSIDE: u32 = 32;

pub const ASK_ESCAPE: u32 = 64;

/// Keys that edit text, and with `LINES` also Enter, Up and Down
pub const ASK_KEYS: u32 = 128;

pub const ASK_LINES: u32 = 256;

pub const ASK_PINCH: u32 = 512;

/// With `ASK_KEYS`, Tab too, but not Shift+Tab
pub const ASK_TABS: u32 = 1024;

/// The wheel, but only when it goes this way
pub const ASK_WHEEL_LEFT: u32 = 4096;

pub const ASK_WHEEL_UP: u32 = 8192;

pub const ASK_WHEEL_RIGHT: u32 = 16384;

pub const ASK_WHEEL_DOWN: u32 = 32768;

/// The wheel, whichever way it goes, when nothing further out wants it either
pub const ASK_WHEEL_SPARE: u32 = 65536;

/// Every key but Tab, before shortcuts and all else
pub const ASK_ALL_KEYS: u32 = 2048;

impl Ui {
    /// Its place in the tree, or [`NIL`] when it isn't declared right now.
    pub fn find_node(&self, id: u64) -> u32 {
        todo!()
    }

    /// A point of the window to where it would be if neither `n` nor anything around it was scaled or turned, which is how
    /// [`Kept::shown`] counts. Floats don't turn with what they're declared in.
    pub(crate) fn point_in(&self, n: u32, at: Vec2) -> Vec2 {
        todo!()
    }

    /// Where a point of the window is from the node's own top left.
    pub(crate) fn point_from(&self, n: u32, at: Vec2) -> Vec2 {
        todo!()
    }

    /// Where a node's top left is in the window, before scale and rotation.
    pub(crate) fn shown_at(&self, n: u32) -> Vec2 {
        todo!()
    }
}

impl Style {
    pub(crate) fn starts_layer(&self) -> bool {
        todo!()
    }
}

impl Ui {
    /// Declared in this frame, and not a node that only plays its `exit`.
    pub(crate) fn is_alive(&self, n: u32) -> bool {
        todo!()
    }
}

/// Where the topmost modal node is in [`Ui::order`], 0 when there's none. What's before it can't be reached.
pub(crate) fn modal_from(ui: &Ui) -> u64 {
    todo!()
}

/// For each node its place in [`Ui::order`], and [`NIL`] when something modal is above it.
pub(crate) fn reachable_ranks(ui: &Ui) -> Vec<u32> {
    todo!()
}

impl Ui {
    /// The end of the nodes that are inside `n`, which are all right behind it.
    pub(crate) fn end_of(&self, n: u32) -> u32 {
        todo!()
    }
}

/// `n` is `outer` or inside it.
pub(crate) fn is_inside(ui: &Ui, n: u32, outer: u32) -> bool {
    todo!()
}

/// `n` was declared to float above `popover`, like a toast above a dialog, so it isn't what's around it.
pub(crate) fn is_above(ui: &Ui, n: u32, popover: u32) -> bool {
    todo!()
}

/// The topmost node at a point of the window, or [`NIL`]. A node that's a `ghost` doesn't count, and what's in it only
/// counts when it wants input, so a layer over everything can hold buttons and a tooltip is out of the way. Nothing in a
/// ghost that's disabled counts. Goes by [`Ui::order`], so it's only right after a layout.
pub fn node_at(ui: &Ui, at: Vec2) -> u32 {
    todo!()
}

/// A point as one node sees it, whether nothing around cuts it off there, and whether it's in the node's box too.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TurnedPoint {
    pub(crate) at: Vec2,
    pub(crate) open: bool,
    pub(crate) inside: bool,
}

/// Whether a node with `at` in its box is really there: not a ghost, and inside its outline and those that cut it.
pub(crate) fn takes_point(ui: &Ui, n: u32, at: Vec2) -> bool {
    todo!()
}

pub(crate) fn wants(n: &Node, ask: u32) -> bool {
    todo!()
}

/// The nearest node around `n` that wants something, or [`NIL`]. Nothing disabled gets anything, and what floats
/// doesn't pass it on to what it's declared in: pressing a menu isn't pressing the button it belongs to.
pub(crate) fn target_of(ui: &Ui, n: u32, ask: u32) -> u32 {
    todo!()
}

/// The topmost node that wants to know about presses outside of it or Escape.
pub(crate) fn top_popover(ui: &Ui, ask: u32) -> u32 {
    todo!()
}
