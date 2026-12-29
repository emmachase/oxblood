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
    ui.motions.whole = true;
    ui.motions.ghosts = 0;
    // Every declared node has a place in `kept` of its own, so equal counts mean nobody's missing
    if ui.kept.len() - ui.motions.free.len() != ui.nodes.len() {
        bring_back(ui);
        for k in 0..ui.kept.len() {
            let kept = &ui.kept[k];
            if kept.id != 0 && kept.seen != ui.frame && kept.motion.ghost_in != ui.frame {
                forget(ui, k);
            }
        }
    }
    forget_numbers(ui);
}

/// Copies ghosts from the last frame's tree.
fn bring_back(ui: &mut Ui) {
    let declared = ui.nodes.len() as u32;
    // Where each old node is now, `NIL` for gone
    let mut places = std::mem::take(&mut ui.motions.places);
    places.clear();
    for i in 0..ui.old_nodes.len() {
        let old = &ui.old_nodes[i];
        let kept = &ui.kept[old.kept as usize];
        if kept.seen == ui.frame {
            places.push(kept.node);
            continue;
        }
        let parent = if old.parent == NIL { NIL } else { places[old.parent as usize] };
        let inside = parent != NIL && parent >= declared;
        let over = ui.hidden || (kept.leaving && kept.motion.gone);
        let leaves = kept.leaving || old.style.exit.says();
        if parent == NIL || over || (!inside && (!leaves || ui.motions.ghosts >= MOST_GHOSTS)) {
            places.push(NIL);
            continue;
        }
        let n = copy_ghost(ui, i, parent);
        link_last(ui, parent, n);
        if !inside {
            ui.motions.ghosts += 1;
            pin(ui, n);
        }
        places.push(n);
    }
    ui.motions.places = places;
}

/// Adds old node `i` to this frame, without links.
fn copy_ghost(ui: &mut Ui, i: usize, parent: u32) -> u32 {
    let n = ui.nodes.len() as u32;
    let mut style = std::mem::take(&mut ui.old_nodes[i].style);
    style.ghost = true;
    style.pressable = false;
    style.focusable = false;
    style.modal = false;
    let old = &ui.old_nodes[i];
    let text_from = ui.text_pool.len() as u32;
    ui.text_pool.push_str(&ui.old_pool[old.text_from as usize..old.text_to as usize]);
    let spans_from = ui.spans.len() as u32;
    ui.spans.extend(ui.old_spans[old.spans_from as usize..old.spans_to as usize].iter().map(|span| Span {
        from: span.from - old.text_from + text_from,
        to: span.to - old.text_from + text_from,
        ..span.clone()
    }));
    let mut node = Node {
        rect: old.rect,
        content: old.content,
        para: old.para,
        text_from,
        text_to: ui.text_pool.len() as u32,
        spans_from,
        spans_to: ui.spans.len() as u32,
        marks_from: ui.marks.len() as u32,
        ..Node::new(old.id, parent, old.kept, style)
    };
    let (marks_from, marks_to) = (old.marks_from, old.marks_to);
    node.style.outline = ui.old_outline(node.style.outline);
    node.style.blur_by.from = ui.old_outline(node.style.blur_by.from);
    node.style.paints = ui.old_paints(node.style.paints);
    ui.copy_marks(marks_from, marks_to);
    node.marks_to = ui.marks.len() as u32;
    // Layout leaves ghosts alone, so their lines have to outlive it
    ui.texts.hold(node.para);
    let kept = &mut ui.kept[node.kept as usize];
    kept.node = NIL;
    kept.motion.ghost_in = ui.frame;
    ui.nodes.push(node);
    n
}

/// Takes the outermost node of an exit out of the flow, where it was and as big as it was.
fn pin(ui: &mut Ui, n: u32) {
    let node = &mut ui.nodes[n as usize];
    let kept = &mut ui.kept[node.kept as usize];
    if !kept.leaving {
        kept.motion.gone = false;
    }
    kept.leaving = true;
    pin_style(&mut node.style, &kept.channels.to);
}

fn pin_style(style: &mut Style, to: &[f32; 32]) {
    style.w = Len::Px(to[2]);
    style.h = Len::Px(to[3]);
    style.min_w = UNSET;
    style.max_w = UNSET;
    style.min_h = UNSET;
    style.max_h = UNSET;
    style.aspect = UNSET;
    style.self_align = None;
    // What floats stays above everything
    if !style.place.floats() {
        style.place = Place::Absolute;
        style.left = to[0];
        style.top = to[1];
        style.right = UNSET;
        style.bottom = UNSET;
    }
}

/// Makes `n` the last child, so it's painted above its siblings with the same `z`.
fn link_last(ui: &mut Ui, parent: u32, n: u32) {
    let parent = &mut ui.nodes[parent as usize];
    let last = std::mem::replace(&mut parent.last, n);
    if last == NIL {
        parent.first = n;
    } else {
        ui.nodes[last as usize].next = n;
    }
}

/// Before a node that plays its exit is moved: it's back after all, or stays where it was whatever layout says.
pub(crate) fn settle_ghost(node: &mut Node, kept: &mut Kept) {
    if kept.node != NIL {
        kept.leaving = false;
        kept.motion.entering = true;
        // Its exit was over, so nothing was left to go on from
        if kept.motion.gone {
            kept.motion.placed = false;
        }
        kept.motion.gone = false;
        return;
    }
    let to = &kept.channels.to;
    node.rect = rect(to[0], to[1], to[2], to[3]);
}

fn forget(ui: &mut Ui, k: usize) {
    let kept = &mut ui.kept[k];
    ui.index.remove(&kept.id);
    ui.motions.runs.give_back(&mut kept.motion);
    *kept = Kept::new(0, 0, 0);
    ui.motions.free.push(k as u32);
}

impl Ui {
    /// An outline of the last frame in this one.
    fn old_outline(&mut self, o: OutlineId) -> OutlineId {
        // `n` counts from 1
        if o.n == 0 || o.n as usize > self.old_outlines.len() {
            return OutlineId::DEFAULT;
        }
        self.outlines.push(self.old_outlines[o.n as usize - 1].clone());
        OutlineId { n: self.outlines.len() as u32 }
    }
}
