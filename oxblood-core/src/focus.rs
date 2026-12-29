//! Who has the keyboard. Tab and Shift+Tab go through the tree in order, inside the topmost modal node. What's in a
//! group (`arrows` in its [`Style`]) counts as one for Tab, and arrow keys go through it.

use crate::*;

/// Which arrow keys move the focus between what's inside a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrows {
    None,
    /// Left and Right, for toolbars and tabs
    X,
    /// Up and Down, for lists and menus
    Y,
    /// All four, for grids
    Both,
}

/// A popover or dialog that's open, and what had the focus before it, in which layer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InputLayer {
    pub(crate) id: u64,
    pub(crate) opener: u64,
    pub(crate) opener_layer: u64,
}

/// One node Tab or arrows can go to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FocusStop {
    pub(crate) node: u32,
    pub(crate) id: u64,
    pub(crate) parent: usize,
    /// The nearest group around it, or [`NIL`]
    pub(crate) group: u32,
}

impl Ui {
    /// Gives the keyboard to a node, or to the first one in it when it can't have it itself. Also to one that's declared
    /// later in this pass. It's seen only if the keyboard was used last. 0 for none.
    pub fn set_focus(&mut self, id: u64) {
        todo!()
    }
}

/// The nodes Tab stays in: all, or what's in the topmost modal one.
pub(crate) fn tab_range(ui: &Ui) -> (u32, u32) {
    todo!()
}

/// All nodes that can have the focus, in tree order.
pub(crate) fn focus_stops(ui: &Ui) -> Vec<FocusStop> {
    todo!()
}

pub(crate) fn focus_to(ui: &mut Ui, id: u64) {
    todo!()
}

pub(crate) fn focus_by_pointer(ui: &mut Ui, hit: u32, on_pressable: bool) {
    todo!()
}

/// Tab. The next one after where the focus is, around the end to the first.
pub(crate) fn focus_step(ui: &mut Ui, back: bool) {
    todo!()
}

/// Arrows, Home and End inside the group of the focus. `false` when they mean nothing there.
pub(crate) fn focus_in_group(ui: &mut Ui, key: Key) -> bool {
    todo!()
}

/// After layout: opening and closing layers, [`Ui::set_focus`], and nodes that went away.
pub(crate) fn settle_focus(ui: &mut Ui) {
    todo!()
}

/// The floating or modal node around `n`, 0 for the window.
pub(crate) fn layer_id_of(ui: &Ui, n: u32) -> u64 {
    todo!()
}
