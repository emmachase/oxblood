//! The pointer on plain text: links in it, and what's for them and for selecting, which is in `text_select`.

use crate::*;

/// The [`Para`] with the lines of a node's text, or [`NIL`] when it has no text or no layout yet.
pub(crate) fn para_of(ui: &Ui, n: u32) -> u32 {
    let node = &ui.nodes[n as usize];
    if node.text_to <= node.text_from {
        return NIL;
    }
    // `NIL` is past the end
    if ui.texts.paras.get(node.para as usize).is_some_and(|p| !p.lines.is_empty()) { node.para } else { NIL }
}

/// From a point in the window to one in the text.
pub(crate) fn in_text(ui: &Ui, n: u32, at: Vec2) -> Vec2 {
    let pad = ui.nodes[n as usize].style.padding();
    ui.point_from(n, at).sub(vec2(pad.l, pad.t))
}

/// The link under a point, 0 for none.
pub(crate) fn link_at(ui: &Ui, n: u32, at: Vec2) -> u32 {
    if n == NIL {
        return 0;
    }
    let node = &ui.nodes[n as usize];
    if node.spans_from >= node.spans_to {
        return 0;
    }
    let spans = &ui.spans[node.spans_from as usize..node.spans_to as usize];
    if spans.iter().all(|s| s.link == 0) {
        return 0;
    }
    let para = para_of(ui, n);
    if para == NIL {
        return 0;
    }
    let p = in_text(ui, n, at);
    let mut boxes = Vec::new();
    for s in spans.iter().filter(|s| s.link != 0) {
        boxes.clear();
        ui.texts.paras[para as usize].rects(s.from - node.text_from, s.to - node.text_from, &mut boxes);
        if boxes.iter().any(|b| b.contains(p)) {
            return s.link;
        }
    }
    0
}

impl Ui {
    /// The [`Span::link`] that was pressed in the open node or a text in it, 0 for none:
    /// `ui.rich(style(), |p| p.text("the docs", span().link(1u32))); if ui.clicked_span() == 1 { .. }`
    pub fn clicked_span(&mut self) -> u32 {
        let link = self.input.link_clicked;
        if link == 0 || !self.input.link_path.contains(&self.id()) {
            return 0;
        }
        self.used(true);
        link
    }
}

/// The left button went down. `true` when a link took the press, so nothing around it gets it.
pub(crate) fn press_text(ui: &mut Ui, hit: u32, at: Vec2, clicks: u32, mods: Mods) -> bool {
    ui.input.select_held = false;
    ui.input.link_held = 0;
    if is_disabled(ui, hit) {
        return false;
    }
    let link = link_at(ui, hit, at);
    if link != 0 {
        ui.input.link_held = link;
        ui.input.link_node = ui.nodes[hit as usize].id;
    }
    if !press_selectable(ui, hit, at, clicks, mods) && !keeps_selection(ui, hit) {
        ui.input.pick = TextPick::DEFAULT;
    }
    link != 0
}

/// What's pressed may be for the selected text, like an item of a menu that copies it.
fn keeps_selection(ui: &Ui, n: u32) -> bool {
    ui.outward(n).any(|(_, node)| node.style.keep_focus || node.style.role == Role::Menu)
}

/// The left button went up. `true` when something was selected, so it wasn't a click.
pub(crate) fn release_text(ui: &mut Ui, hit: u32, at: Vec2) -> bool {
    let selected = ui.input.select_held && ui.has_selected_text();
    let link = ui.input.link_held;
    ui.input.select_held = false;
    ui.input.link_held = 0;
    let on_link = link != 0
        && !selected
        && hit != NIL
        && ui.nodes[hit as usize].id == ui.input.link_node
        && link_at(ui, hit, at) == link;
    if on_link {
        ui.input.link_clicked = link;
        let mut path = std::mem::take(&mut ui.input.link_path);
        path.extend(ui.outward(hit).map(|(_, node)| node.id));
        ui.input.link_path = path;
    }
    selected
}

/// How many points a second an area scrolls for each point the pointer is outside of it.
pub(crate) const EDGE_SPEED: f32 = 10.0;
pub(crate) const EDGE_MOST: f32 = 2500.0;

/// Scrolls an area on while the pointer at `to` is outside of it. `true` when it moved, and then there will be another frame.
pub(crate) fn scroll_past_edge(ui: &mut Ui, kept: u32, to: Vec2) -> bool {
    let area = &mut ui.kept[kept as usize];
    let r = area.shown;
    let out = vec2(to.x - to.x.max(r.x).min(r.right()), to.y - to.y.max(r.y).min(r.bottom()));
    if out == Vec2::DEFAULT {
        return false;
    }
    let from = area.scroll;
    let step = |out: f32| (out * EDGE_SPEED).clamp(-EDGE_MOST, EDGE_MOST) * ui.dt;
    let next = within_scroll(from.add(vec2(step(out.x), step(out.y))), area.scroll_max);
    let end = within_scroll(from.add(out), area.scroll_max);
    if end != from {
        ui.awake = true;
    }
    if next == from {
        return false;
    }
    area.scroll = next;
    area.scroll_to = next;
    true
}

/// What the pointer looks like over plain text, when its style doesn't say.
pub(crate) fn text_cursor(ui: &Ui, n: u32) -> Cursor {
    if link_at(ui, n, ui.input.pointer) != 0 {
        return Cursor::Pointer;
    }
    let node = &ui.nodes[n as usize];
    if node.text_to > node.text_from && text_scope(ui, n) != NIL { Cursor::Text } else { Cursor::Default }
}

#[cfg(test)]
mod tests;
