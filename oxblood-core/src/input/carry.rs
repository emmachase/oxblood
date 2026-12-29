//! Dragging something onto something else. What's carried is only named, the app knows what it is.

use crate::*;

/// What is being carried.
#[derive(Clone, Debug, PartialEq)]
pub struct Payload {
    /// What sort of thing, like `"card"`
    pub kind: String,
    pub id: u64,
}

/// A node that takes a kind of payload.
#[derive(Clone, Debug)]
pub(crate) struct DropTarget {
    pub(crate) node: u64,
    pub(crate) kind: String,
}

impl Ui {
    /// Dragging the open node carries this. `true` while it does, to fade it for example. To show something under the
    /// pointer, declare a node with `ghost: true` at [`Ui::pointer`] while [`Ui::carried`] says something.
    pub fn carry(&mut self, kind: &str, id: u64) -> bool {
        todo!()
    }

    pub fn carried(&self) -> Option<Payload> {
        todo!()
    }

    /// The open node takes this kind, and one is held over it right now.
    pub fn drop_over(&mut self, kind: &str) -> bool {
        todo!()
    }

    /// The open node takes this kind, and one was dropped on it: its id.
    pub fn dropped(&mut self, kind: &str) -> Option<u64> {
        todo!()
    }

    /// Paths of files that were dropped on the open node.
    pub fn dropped_files(&mut self) -> Vec<String> {
        todo!()
    }
}

/// The nearest node around the pointer that takes what's carried, 0 for none.
pub(crate) fn drop_target_at(ui: &Ui) -> u64 {
    todo!()
}

/// The button went up.
pub(crate) fn drop_carried(ui: &mut Ui) {
    todo!()
}
