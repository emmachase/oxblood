//! Dragging something onto something else. What's carried is only named, the app knows what it is.

use crate::*;

/// What is being carried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payload {
    /// What sort of thing, like `"card"`
    pub kind: String,
    pub id: u64,
}

/// A node that takes a kind of payload.
#[derive(Clone, Debug)]
pub(crate) struct DropTarget {
    pub(crate) node: u64,
    pub(crate) kind: Str,
}

impl Ui {
    /// Dragging the open node carries this. `true` while it does, to fade it for example. To show something under the
    /// pointer, declare a node with `ghost(true)` at [`Ui::pointer`] while [`Ui::carried`] says something.
    pub fn carry(&mut self, kind: &str, id: u64) -> bool {
        self.wants_input(ASK_DRAG);
        let node = self.id();
        let started = self.signals().drag_started;
        if self.used(started) {
            self.input.carry = Some(Payload { kind: kind.into(), id });
            self.input.carry_from = node;
        }
        self.input.carry.is_some() && self.input.carry_from == node
    }

    pub fn carried(&self) -> Option<Payload> {
        self.input.carry.clone()
    }

    /// The open node takes this kind, and one is held over it right now.
    pub fn drop_over(&mut self, kind: &str) -> bool {
        let node = self.id();
        self.input.targets.push(DropTarget { node, kind: kind.into() });
        self.input.over == node && self.input.carry.as_ref().is_some_and(|p| p.kind == kind)
    }

    /// The open node takes this kind, and one was dropped on it: its id.
    pub fn dropped(&mut self, kind: &str) -> Option<u64> {
        let node = self.id();
        self.input.targets.push(DropTarget { node, kind: kind.into() });
        if self.input.landed_on != node {
            return None;
        }
        let id = self.input.landed.as_ref().filter(|p| p.kind == kind).map(|p| p.id);
        self.used(id.is_some());
        id
    }

    /// Paths of files that were dropped on the open node.
    pub fn dropped_files(&mut self) -> Vec<String> {
        self.wants_input(ASK_FILES);
        if self.input.files_on != self.id() {
            return Vec::new();
        }
        self.used(!self.input.files.is_empty());
        self.input.files.clone()
    }
}

/// The nearest node around the pointer that takes what's carried, 0 for none.
pub(crate) fn drop_target_at(ui: &Ui) -> u64 {
    let Some(carried) = &ui.input.carry else { return 0 };
    for (at, node) in ui.outward(node_at(ui, ui.input.pointer)) {
        let takes = ui.input.targets.iter().any(|t| t.node == node.id && *t.kind == *carried.kind);
        if takes && !is_disabled(ui, at) {
            return node.id;
        }
        if node.style.starts_layer() {
            return 0;
        }
    }
    0
}

/// The button went up.
pub(crate) fn drop_carried(ui: &mut Ui) {
    if ui.input.carry.is_none() {
        return;
    }
    let on = drop_target_at(ui);
    let what = ui.input.carry.take();
    if on != 0 {
        ui.input.landed = what;
        ui.input.landed_on = on;
    }
}
