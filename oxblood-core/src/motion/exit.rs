//! Nodes that aren't declared any more: they're forgotten, or come back as ghosts until their `exit` is over.

use crate::*;

/// More nodes than this don't play their exit at the same time.
pub(crate) const MOST_GHOSTS: usize = 64;

/// Forgets nodes that weren't declared, and puts those with an `exit` back until it's over.
///
/// A ghost comes with everything in it, copied from the last frame to the end of [`Ui::nodes`] and linked behind its
/// siblings. It's out of the flow and the pointer goes through. Only the outermost node that's gone plays its
/// exit, and only when its parent is still there, so leaving a page doesn't bring up all its rows once more.
/// Nobody sees an exit in a hidden window, so there nothing comes back.
pub(crate) fn retire(ui: &mut Ui) {
    todo!()
}

/// Before a node that plays its exit is moved: it's back after all, or stays where it was whatever layout says.
pub(crate) fn settle_ghost(node: &mut Node, kept: &mut Kept) {
    todo!()
}
