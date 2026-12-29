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
    /// The id of what it's in
    pub(crate) parent: u64,
    /// The nearest group around it, or [`NIL`]
    pub(crate) group: u32,
}

impl Ui {
    /// Gives the keyboard to a node, or to the first one in it when it can't have it itself. Also to one that's declared
    /// later in this pass. It's seen only if the keyboard was used last. 0 for none.
    pub fn set_focus(&mut self, id: u64) {
        self.input.want_focus = Some(id);
    }
}

/// The nodes Tab stays in: all, or what's in the topmost modal one.
pub(crate) fn tab_range(ui: &Ui) -> (u32, u32) {
    let at = modal_from(ui);
    if at == 0 {
        return (0, ui.nodes.len() as u32);
    }
    let modal = ui.order[at];
    (modal, ui.end_of(modal))
}

/// All nodes that can have the focus, in tree order.
pub(crate) fn focus_stops(ui: &Ui) -> Vec<FocusStop> {
    let mut out = Vec::new();
    if ui.nodes.is_empty() {
        return out;
    }
    let (from, to) = tab_range(ui);
    // For each node whether it's disabled, and its group
    let mut seen: Vec<(bool, u32)> = Vec::with_capacity(to as usize);
    for (n, node) in (0..to).zip(&ui.nodes) {
        let p = node.parent;
        let mut off = node.style.disabled;
        let mut group = NIL;
        let mut parent = 0;
        if p != NIL {
            let outer = &ui.nodes[p as usize];
            let (outer_off, outer_group) = seen[p as usize];
            off |= outer_off;
            parent = outer.id;
            // A menu opened from a toolbar isn't part of the toolbar
            if !node.style.starts_layer() {
                group = if outer.style.arrows != Arrows::None { p } else { outer_group };
            }
        }
        seen.push((off, group));
        if n >= from && node.style.focusable && !off && ui.is_alive(n) {
            out.push(FocusStop { node: n, id: node.id, parent, group });
        }
    }
    out
}

pub(crate) fn focus_to(ui: &mut Ui, id: u64) {
    ui.focus = id;
    ui.focus_shown = ui.input.by_keyboard && id != 0;
    if ui.focus_shown {
        ui.scroll_to(id);
    }
}

pub(crate) fn focus_by_pointer(ui: &mut Ui, hit: u32, on_pressable: bool) {
    let mut found = None;
    for (_, node) in ui.outward(hit) {
        if node.style.disabled || (found.is_none() && node.style.keep_focus) {
            return;
        }
        if found.is_none() && node.style.focusable {
            found = Some(node.id);
        }
        if node.style.starts_layer() {
            break;
        }
    }
    // A press on nothing takes the focus away, one on a toolbar's button doesn't
    if found.is_some() || !on_pressable {
        ui.focus = found.unwrap_or(0);
        ui.focus_shown = false;
    }
}

/// Tab. The next one after where the focus is, around the end to the first.
pub(crate) fn focus_step(ui: &mut Ui, back: bool) {
    let stops = focus_stops(ui);
    let at = ui.find_node(ui.focus);
    // Of a group only one counts: the one with the focus, or that had it last, or the first
    let mut tabs = Vec::new();
    // Those of a group mostly follow each other, so this looks for it once
    let mut group = NIL;
    let mut entry = NIL;
    for &s in &stops {
        if s.group != NIL && s.group != group {
            group = s.group;
            entry = group_entry(ui, &stops, group, at);
        }
        if s.group == NIL || s.node == entry {
            tabs.push(s);
        }
    }
    let (Some(first), Some(last)) = (tabs.first(), tabs.last()) else { return };
    let beside = if at == NIL {
        None
    } else if back {
        tabs.iter().rfind(|s| s.node < at)
    } else {
        tabs.iter().find(|s| s.node > at)
    };
    focus_to(ui, beside.unwrap_or(if back { last } else { first }).id);
}

fn group_entry(ui: &Ui, stops: &[FocusStop], group: u32, focused: u32) -> u32 {
    let last = ui.kept_at(group).last_focus;
    let mut first = NIL;
    let mut was = NIL;
    for s in stops.iter().filter(|s| s.group == group) {
        if s.node == focused {
            return focused;
        }
        if first == NIL {
            first = s.node;
        }
        if s.id == last {
            was = s.node;
        }
    }
    if was != NIL { was } else { first }
}

/// Arrows, Home and End inside the group of the focus. `false` when they mean nothing there.
pub(crate) fn focus_in_group(ui: &mut Ui, key: Key) -> bool {
    let mut mates = focus_stops(ui);
    let Some(here) = mates.iter().find(|s| s.id == ui.focus).copied() else { return false };
    if here.group == NIL {
        return false;
    }
    mates.retain(|s| s.group == here.group);
    let at = mates.partition_point(|s| s.node < here.node);
    let last = mates.len() - 1;
    let before = at.saturating_sub(1);
    let after = (at + 1).min(last);
    let to = match (key, ui.nodes[here.group as usize].style.arrows) {
        (Key::Home, _) => 0,
        (Key::End, _) => last,
        (Key::Left, Arrows::X | Arrows::Both) | (Key::Up, Arrows::Y) => before,
        (Key::Right, Arrows::X | Arrows::Both) | (Key::Down, Arrows::Y) => after,
        (Key::Up, Arrows::Both) => mate_across(ui, &mates, at, true),
        (Key::Down, Arrows::Both) => mate_across(ui, &mates, at, false),
        _ => return false,
    };
    focus_to(ui, mates[to].id);
    true
}

/// In a grid, the one above or below. Goes by where they are, so columns don't matter.
fn mate_across(ui: &Ui, mates: &[FocusStop], at: usize, up: bool) -> usize {
    let from = ui.kept_at(mates[at].node).shown.center();
    let mut best = at;
    let mut score = 0.0;
    for (i, mate) in mates.iter().enumerate() {
        let r = ui.kept_at(mate.node).shown;
        // Its near edge has to be past the middle of this one, otherwise it's in the same row
        if i == at || (if up { r.bottom() > from.y } else { r.y < from.y }) {
            continue;
        }
        let c = r.center();
        let s = (c.x - from.x).abs() + (c.y - from.y).abs() * 2.0;
        if best == at || s < score {
            best = i;
            score = s;
        }
    }
    best
}

/// After layout: opening and closing layers, [`Ui::set_focus`], and nodes that went away.
pub(crate) fn settle_focus(ui: &mut Ui) {
    let closed = settle_layers(ui);
    let stops = focus_stops(ui);
    let gone = ui.focus != 0 && ui.find_node(ui.focus) == NIL;
    let wanted = ui.input.want_focus.take().and_then(|id| if id == 0 { Some(0) } else { first_stop(ui, &stops, id) });
    if let Some(to) = wanted {
        focus_to(ui, to);
    } else if let Some(opener) = closed
        && (gone || ui.focus == 0)
    {
        focus_to(ui, opener);
    } else if gone {
        let next = heir(ui, &stops);
        focus_to(ui, next);
    }
    hold_in_modal(ui, &stops);

    ui.input.focus_layer = layer_id_of(ui, ui.find_node(ui.focus));
    if let Some(s) = stops.iter().find(|s| s.id == ui.focus && s.group != NIL) {
        let k = ui.nodes[s.group as usize].kept;
        ui.kept[k as usize].last_focus = s.id;
    }
    ui.input.focus_order = stops;
}

/// `id` when it can have the focus, otherwise the first in it that can.
fn first_stop(ui: &Ui, stops: &[FocusStop], id: u64) -> Option<u64> {
    if can_focus(ui, stops, id) {
        return Some(id);
    }
    let n = ui.find_node(id);
    if n == NIL {
        return None;
    }
    let end = ui.end_of(n);
    stops.iter().find(|s| s.node > n && s.node < end).map(|s| s.id)
}

/// When a modal node opens, the focus goes into it. What's above it may have the focus too, after a press.
fn hold_in_modal(ui: &mut Ui, stops: &[FocusStop]) {
    let at = ui.find_node(ui.focus);
    if modal_from(ui) == 0 || (at != NIL && reachable_ranks(ui)[at as usize] != NIL) {
        return;
    }
    let first = stops.first().map_or(0, |s| s.id);
    if ui.focus != first {
        focus_to(ui, first);
    }
}

/// Who gets the focus of a node that's gone: the next one beside it, the one before, or whatever came next.
fn heir(ui: &Ui, stops: &[FocusStop]) -> u64 {
    let old = &ui.input.focus_order;
    let Some(i) = old.iter().position(|s| s.id == ui.focus) else { return 0 };
    let nearest = || old[i + 1..].iter().chain(old[..i].iter().rev());
    let beside = nearest().filter(|s| s.parent == old[i].parent);
    beside.chain(nearest()).find(|s| can_focus(ui, stops, s.id)).map_or(0, |s| s.id)
}

/// Halves its way through the stops, which are in the order of the tree: [`heir`] may ask for thousands.
fn can_focus(ui: &Ui, stops: &[FocusStop], id: u64) -> bool {
    let n = ui.find_node(id);
    n != NIL && stops.binary_search_by_key(&n, |s| s.node).is_ok()
}

/// The floating or modal node around `n`, 0 for the window.
pub(crate) fn layer_id_of(ui: &Ui, n: u32) -> u64 {
    ui.outward(n).find(|(_, node)| is_layer(node)).map_or(0, |(_, node)| node.id)
}

fn is_layer(n: &Node) -> bool {
    // What the pointer goes through, like a tooltip, doesn't take the focus from anywhere
    !n.style.ghost && (n.style.starts_layer() || (n.asks & (ASK_OUTSIDE | ASK_ESCAPE)) != 0)
}

/// Remembers what had the focus when a layer opens. When the one with the focus closes, says who gets it back.
fn settle_layers(ui: &mut Ui) -> Option<u64> {
    let mut opener = None;
    // The focus was in this one, or nowhere, which counts for the last one to close
    let mut was_in = ui.input.focus_layer;
    for l in ui.input.layers.iter().rev() {
        if ui.find_node(l.id) != NIL {
            continue;
        }
        if was_in == l.id || (ui.focus == 0 && opener.is_none()) {
            // If that's gone as well, the one that opened the layer it was in
            was_in = l.opener_layer;
            if ui.find_node(l.opener) != NIL {
                opener = Some(l.opener);
            }
        }
    }
    // One that opens as another closes, like the next menu of a bar, gives the focus back to where that one got it
    let mut from = ui.focus;
    let mut from_layer = ui.input.focus_layer;
    if let Some(o) = opener
        && ui.find_node(from) == NIL
    {
        from = o;
        from_layer = layer_id_of(ui, ui.find_node(o));
    }
    let mut open = std::mem::take(&mut ui.input.layers);
    open.retain(|l| ui.find_node(l.id) != NIL);
    for node in ui.nodes.iter().filter(|node| is_layer(node)) {
        if open.iter().all(|l| l.id != node.id) {
            open.push(InputLayer { id: node.id, opener: from, opener_layer: from_layer });
        }
    }
    ui.input.layers = open;
    opener
}

#[cfg(test)]
mod tests;
