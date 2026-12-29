//! Puts carets where they belong once their text is laid out, so that a caret is never a frame behind what was typed.

use crate::*;

/// What a field wants from the layout, of this pass only.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EditPin {
    /// The pass it was made in
    pub(crate) frame: u64,
    /// The nodes of the field, of what scrolls in it, of the text with the caret and of the caret, [`NIL`] for none
    pub(crate) field: u32,
    pub(crate) area: u32,
    pub(crate) text: u32,
    pub(crate) caret: u32,
    pub(crate) spot: TextSpot,
    /// Scroll so that the caret can be seen
    pub(crate) reveal: bool,
    /// Text is typed here, so the input method has to know the place
    pub(crate) types: bool,
    /// Something was declared from an older layout, so it has to be declared again
    pub(crate) stale: bool,
    /// For long texts: a node that should stay where it was seen, and where that was in the area
    pub(crate) anchor: u32,
    pub(crate) anchor_y: f32,
    /// Only this part of the area has text in it, from top to bottom
    pub(crate) from: f32,
    pub(crate) to: f32,
}

impl EditPin {
    pub(crate) fn new(frame: u64, field: u32, area: u32) -> Self {
        Self {
            frame,
            field,
            area,
            text: NIL,
            caret: NIL,
            spot: TextSpot::new(0),
            reveal: false,
            types: false,
            stale: false,
            anchor: NIL,
            anchor_y: 0.0,
            from: 0.0,
            to: f32::INFINITY,
        }
    }
}

pub const CARET_W: f32 = 1.5;

/// After layout and before motion.
pub(crate) fn settle_edits(ui: &mut Ui) {
    let mut pins = std::mem::take(&mut ui.input.pins);
    for p in pins.drain(..) {
        if p.frame == ui.frame {
            settle_edit(ui, p);
        }
    }
    ui.input.pins = pins;
}

fn settle_edit(ui: &mut Ui, p: EditPin) {
    let area = p.area as usize;
    let k = ui.nodes[area].kept as usize;
    if p.anchor != NIL {
        // What's above it turned out higher or lower than guessed
        let moved = pos_in(ui, p.anchor, p.area).y - p.anchor_y;
        if moved.abs() > 0.01 {
            let kept = &mut ui.kept[k];
            kept.scroll = within_scroll(kept.scroll.add(vec2(0.0, moved)), kept.scroll_max);
            kept.scroll_to = within_scroll(kept.scroll_to.add(vec2(0.0, moved)), kept.scroll_max);
        }
    }
    if p.caret != NIL && ui.nodes[p.text as usize].para != NIL {
        settle_caret(ui, p);
    }
    let at = ui.kept[k].scroll.y;
    let bare = at + 0.5 < p.from || at + ui.nodes[area].rect.h > p.to + 0.5;
    if p.stale || bare {
        if ui.passes < MOST_PASSES {
            ui.again = true;
            return;
        }
        ui.awake = true;
    }
    let id = ui.nodes[p.field as usize].id;
    if let Some(f) = ui.input.fields.iter_mut().find(|f| f.id == id) {
        f.reveal = false;
    }
}

fn settle_caret(ui: &mut Ui, p: EditPin) {
    let (area, caret) = (p.area as usize, p.caret as usize);
    let k = ui.nodes[area].kept as usize;
    let node = &ui.nodes[p.text as usize];
    let c = ui.texts.paras[node.para as usize].caret(p.spot);
    let pad = node.style.padding();
    let text = pos_in(ui, p.text, p.area);
    // Behind the letter before it, as Windows and macOS do
    let r = rect(text.x + pad.l + c.x, text.y + pad.t + c.y, CARET_W, c.h);
    let outer = pos_in(ui, ui.nodes[caret].parent, p.area);
    ui.nodes[caret].rect = r.offset(vec2(0.0 - outer.x, 0.0 - outer.y));
    if p.reveal {
        let mut s = ui.kept[k].scroll;
        let Node { rect: room, style, .. } = &ui.nodes[area];
        if style.scroll_x {
            // With the space beside the text, so that the caret isn't at the edge
            let sides = style.padding();
            s.x = scroll_showing(s.x, room.w, r.x - sides.l, r.w + sides.l + sides.r);
        }
        if style.scroll_y {
            s.y = scroll_showing(s.y, room.h, r.y, r.h);
        }
        s = within_scroll(s, ui.kept[k].scroll_max);
        ui.kept[k].scroll = s;
        ui.kept[k].scroll_to = s;
        let id = ui.nodes[caret].id;
        ui.scroll_to(id);
    }
    let Kept { laid, scroll, .. } = ui.kept[k];
    let seen = r.offset(vec2(0.0 - scroll.x, 0.0 - scroll.y));
    let own = ui.nodes[caret].kept as usize;
    ui.kept[own].laid = seen.offset(vec2(laid.x, laid.y));
    if p.types {
        let at = pos_in(ui, p.area, p.field);
        ui.input.ime_node = ui.nodes[p.field as usize].id;
        ui.input.want_ime = Some(seen.offset(at));
    }
}

/// Where node `n` is in `outer`, which it's inside of, before that scrolls. Nothing in between does.
fn pos_in(ui: &Ui, n: u32, outer: u32) -> Vec2 {
    let mut p = Vec2::DEFAULT;
    let mut at = n;
    while at != outer && at != NIL {
        let node = &ui.nodes[at as usize];
        p = p.add(vec2(node.rect.x, node.rect.y));
        at = node.parent;
    }
    p
}
