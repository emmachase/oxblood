//! Nodes out of the flow. They come after everything else, in the order they were declared, except that what one is
//! declared in or next to comes before it.

use crate::*;

/// How close to the window's edges a floating node may get.
pub const WINDOW_MARGIN: f32 = 8.0;

/// How a floating node hangs on its anchor. The side is kept while it fits there so it doesn't flicker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedSide {
    pub(crate) id: u64,
    pub(crate) wanted: Place,
    pub(crate) side: Place,
    /// 0 when it's at a point of the window
    pub(crate) anchor: u64,
    pub(crate) align: Align,
}

/// A floating node isn't made lower than this to fit beside its anchor.
pub(crate) const MIN_ROOM: f32 = 48.0;

/// Places a node that isn't in a flow, after those it depends on.
pub(crate) fn place_root(ui: &mut Ui, boxes: &mut [LBox], flex: &mut Vec<FlexItem>, r: u32) {
    let Style { place, anchor, .. } = ui.nodes[r as usize].style;
    let b = &mut boxes[r as usize];
    if place == Place::Inline || b.placed {
        return;
    }
    // Before the others, so two that are next to each other don't go round in circles
    b.placed = true;
    let parent = b.parent;
    if parent != NIL {
        let around = boxes[parent as usize].layer;
        place_root(ui, boxes, flex, around);
    }
    match place {
        Place::Inline => {}
        Place::Absolute => place_absolute(ui, boxes, flex, r),
        Place::Window => place_window(ui, boxes, flex, r),
        _ => {
            let anchor = node_of(ui, anchor);
            if anchor != NIL && boxes[anchor as usize].layer != NIL {
                let around = boxes[anchor as usize].layer;
                place_root(ui, boxes, flex, around);
            }
            place_floating(ui, boxes, flex, r);
        }
    }
}

/// `left`, `top`, `right` and `bottom` are from the edges of the parent, over its padding. In a direction where none is
/// set, `self_align` says where it goes.
pub(crate) fn place_absolute(ui: &mut Ui, boxes: &mut [LBox], flex: &mut Vec<FlexItem>, r: u32) {
    let parent = boxes[r as usize].parent;
    let outer = if parent == NIL { [ui.size.x, ui.size.y] } else { boxes[parent as usize].size };
    place_at_sides(ui, boxes, flex, r, outer);
    if parent == NIL {
        return;
    }
    let LBox { at, size, .. } = boxes[r as usize];
    let p = &mut boxes[parent as usize];
    p.board -= 1;
    if !(p.scrolls[0] || p.scrolls[1]) {
        return;
    }
    // A board of absolute nodes scrolls too
    for a in 0..2 {
        p.content[a] = p.content[a].max(at[a] + size[a]);
    }
    if p.board == 0 {
        keep_scroll(ui, p);
    }
}

/// The same, from the edges of the window.
pub(crate) fn place_window(ui: &mut Ui, boxes: &mut [LBox], flex: &mut Vec<FlexItem>, r: u32) {
    let outer = [ui.size.x, ui.size.y];
    place_at_sides(ui, boxes, flex, r, outer);
    let at = boxes[r as usize].at;
    let p = in_parent(ui, boxes, r, vec2(at[0], at[1]));
    boxes[r as usize].at = [p.x, p.y];
}

/// Sizes a node and places it in something `outer` big.
fn place_at_sides(ui: &mut Ui, boxes: &mut [LBox], flex: &mut Vec<FlexItem>, r: u32, outer: [f32; 2]) {
    let i = r as usize;
    let s = &ui.nodes[i].style;
    let from = [s.left, s.top];
    let to = [s.right, s.bottom];
    let align = s.self_align.unwrap_or(Align::Start);
    size_by_sides(s, &mut boxes[i], outer);
    let w = absolute_size(&boxes[i], 0, from[0], to[0], outer[0]);
    layer_widths(ui, boxes, flex, r, w);
    let h = absolute_size(&boxes[i], 1, from[1], to[1], outer[1]);
    layer_heights(ui, boxes, flex, r, h);
    let b = &mut boxes[i];
    for a in 0..2 {
        let free = outer[a] - b.size[a];
        b.at[a] = if is_set(from[a]) {
            from[a]
        } else if is_set(to[a]) {
            free - to[a]
        } else {
            line_up(align, 0.0, free, 0.0)
        };
    }
}

/// From a place in the window to one in the parent, before scrolling.
fn in_parent(ui: &Ui, boxes: &[LBox], r: u32, p: Vec2) -> Vec2 {
    let parent = boxes[r as usize].parent;
    if parent == NIL { p } else { p.sub(window_pos(ui, boxes, parent)).add(scroll_of(ui, boxes, parent)) }
}

/// Two opposite sides say how big a node is, and proportions only count where that leaves something open. A picture has
/// some of its own, so those of the style are what an app can insist on.
fn size_by_sides(s: &Style, b: &mut LBox, outer: [f32; 2]) {
    let fits = b.len.map(|len| matches!(len, Len::Fit));
    let wide = fits[0] && is_set(s.left) && is_set(s.right);
    let tall = fits[1] && is_set(s.top) && is_set(s.bottom);
    let known = (wide || !fits[0]) && (tall || !fits[1]);
    if known && is_set(s.aspect) {
        return;
    }
    if wide {
        b.len[0] = Len::Px((outer[0] - s.left - s.right).max(0.0));
    }
    if tall {
        b.len[1] = Len::Px(b.limit(1, (outer[1] - s.top - s.bottom).max(0.0)));
    }
}

fn absolute_size(b: &LBox, a: usize, from: f32, to: f32, outer: f32) -> f32 {
    let room = (outer - or_else(from, 0.0) - or_else(to, 0.0)).max(0.0);
    let size = match b.len[a] {
        Len::Fit => {
            let fixed = b.fixed_size(a);
            if is_set(from) && is_set(to) && fixed.is_none() {
                room
            } else {
                let wanted = if a == 0 { fixed.unwrap_or(b.fit[a]) } else { b.fit[a] };
                wanted.min(room).max(b.low_across(a))
            }
        }
        Len::Fill | Len::Share(_) => room,
        Len::Px(v) => v,
        Len::Part(p) => p * outer,
    };
    b.limit(a, size)
}

/// Where node `n` is in the window, with everything around it scrolled as it is.
pub(crate) fn window_pos(ui: &Ui, boxes: &[LBox], n: u32) -> Vec2 {
    let mut p = Vec2::DEFAULT;
    let mut at = n;
    while at != NIL {
        let b = &boxes[at as usize];
        p = p.add(vec2(b.at[0], b.at[1]));
        at = b.parent;
        if at != NIL {
            p = p.sub(scroll_of(ui, boxes, at));
        }
    }
    p
}

pub(crate) fn scroll_of(ui: &Ui, boxes: &[LBox], n: u32) -> Vec2 {
    let b = &boxes[n as usize];
    if b.scrolls[0] || b.scrolls[1] { ui.kept[b.kept as usize].scroll } else { Vec2::DEFAULT }
}

/// The node of this frame with this id, or [`NIL`].
pub(crate) fn node_of(ui: &Ui, id: u64) -> u32 {
    let Some(&kept) = ui.index.get(&id) else { return NIL };
    let n = ui.kept[kept as usize].node;
    if ui.nodes.get(n as usize).is_some_and(|node| node.id == id) { n } else { NIL }
}

/// Next to its anchor: `self_align` lines it up with the anchor's edges, where [`Align::Stretch`] makes it at least as
/// wide. A `w` of [`Len::Fill`] is as wide as the anchor above and below it, and such an `h` as high beside it. With both
/// `left` and `top` it's next to that point of the window instead, for menus at the pointer. One of them alone moves it
/// along the anchor.
pub(crate) fn place_floating(ui: &mut Ui, boxes: &mut [LBox], flex: &mut Vec<FlexItem>, r: u32) {
    let i = r as usize;
    let Style { place: wanted, self_align, offset, mut left, mut top, anchor: hangs_on, .. } = ui.nodes[i].style;
    let align = self_align.unwrap_or(Align::Start);
    let parent = boxes[i].parent;
    let mut anchor = if hangs_on == 0 { parent } else { node_of(ui, hangs_on) };
    if anchor == NIL {
        anchor = parent;
    }
    let win = float_room(ui);
    let mut near = win;
    let at_point = is_set(left) && is_set(top) && wanted != Place::Center;
    if at_point {
        near = rect(left, top, 0.0, 0.0);
        left = UNSET;
        top = UNSET;
    } else if anchor != NIL && wanted != Place::Center {
        let p = window_pos(ui, boxes, anchor);
        let size = boxes[anchor as usize].size;
        near = rect(p.x, p.y, size[0], size[1]);
    }
    let beside = matches!(wanted, Place::LeftOf | Place::RightOf);

    let mut w = floating_size(&boxes[i], 0, win.w, if beside { win.w } else { near.w });
    if align == Align::Stretch && !beside {
        w = w.max(near.w);
    }
    w = w.min(win.w);
    layer_widths(ui, boxes, flex, r, w);
    let mut h = floating_size(&boxes[i], 1, win.h, if beside { near.h } else { win.h }).min(win.h);

    let mut x = win.x + (win.w - w) * 0.5;
    let mut y = win.y + (win.h - h) * 0.5;
    if wanted != Place::Center {
        let before = (if beside { near.x - win.x } else { near.y - win.y }) - offset;
        let after = (if beside { win.right() - near.right() } else { win.bottom() - near.bottom() }) - offset;
        let id = ui.nodes[i].id;
        let side = choose_side(ui, id, wanted, if beside { w } else { h }, before, after);
        let holds = if at_point || anchor == NIL { 0 } else { ui.nodes[anchor as usize].id };
        ui.texts.sides.push(PlacedSide { id, wanted, side, anchor: holds, align });
        if !beside {
            let room = if side == Place::Above { before } else { after };
            // With next to no room on both sides it goes over the anchor
            if h > room && room >= h.min(MIN_ROOM) {
                h = room;
            }
        }
        let at = next_to(near, side, align, offset, vec2(left, top), vec2(w, h));
        x = at.x;
        y = at.y;
        // At a point it goes to the other side of it, so it doesn't open under the pointer
        if at_point && !beside && x + w > win.right() && near.x - w >= win.x {
            x = near.x - w;
        }
    }
    layer_heights(ui, boxes, flex, r, h);
    let p = in_parent(ui, boxes, r, kept_in(win, vec2(x, y), vec2(w, h)));
    boxes[i].at = [p.x, p.y];
}

/// Where floating nodes may be.
fn float_room(ui: &Ui) -> Rect {
    rect(0.0, 0.0, ui.size.x, ui.size.y).inset(WINDOW_MARGIN)
}

/// Where something of this size goes on a side of `near`. `along` moves it along that side, where it's set.
fn next_to(near: Rect, side: Place, align: Align, offset: f32, along: Vec2, size: Vec2) -> Vec2 {
    let x = match side {
        Place::RightOf => near.right() + offset,
        Place::LeftOf => near.x - offset - size.x,
        _ => line_up(align, near.x, near.w, size.x) + or_else(along.x, 0.0),
    };
    let y = match side {
        Place::Below => near.bottom() + offset,
        Place::Above => near.y - offset - size.y,
        _ => line_up(align, near.y, near.h, size.y) + or_else(along.y, 0.0),
    };
    vec2(x, y)
}

fn kept_in(win: Rect, p: Vec2, size: Vec2) -> Vec2 {
    vec2(p.x.min(win.right() - size.x).max(win.x), p.y.min(win.bottom() - size.y).max(win.y))
}

/// Where a node that hangs on another is in the window while that one moves: at the edges of it that can be seen now,
/// not at those it will have. `None` when it doesn't hang on anything, or that's gone.
pub(crate) fn hangs_at(ui: &Ui, id: u64, style: &Style) -> Option<Rect> {
    let s = ui.texts.sides.iter().find(|s| s.id == id)?;
    let laid = ui.kept[*ui.index.get(&id)? as usize].laid;
    if s.anchor == 0 {
        return Some(laid);
    }
    let near = ui.kept[*ui.index.get(&s.anchor)? as usize].shown;
    let size = vec2(laid.w, laid.h);
    let at = next_to(near, s.side, s.align, style.offset, vec2(style.left, style.top), size);
    let p = kept_in(float_room(ui), at, size);
    Some(rect(p.x, p.y, laid.w, laid.h))
}

/// What plays its exit isn't laid out, but goes on hanging where it did.
pub(crate) fn keep_hanging(ui: &mut Ui) {
    for s in &ui.texts.old_sides {
        if ui.index.get(&s.id).is_some_and(|&k| ui.kept[k as usize].motion.ghost_in == ui.frame) {
            ui.texts.sides.push(*s);
        }
    }
}

fn floating_size(b: &LBox, a: usize, room: f32, near: f32) -> f32 {
    let size = match b.len[a] {
        Len::Fit => b.fit[a].min(room).max(b.low_across(a)),
        Len::Fill | Len::Share(_) => near,
        Len::Px(v) => v,
        Len::Part(p) => p * room,
    };
    b.limit(a, size)
}

fn line_up(align: Align, at: f32, len: f32, size: f32) -> f32 {
    match align {
        Align::Center => at + (len - size) * 0.5,
        Align::End => at + len - size,
        _ => at,
    }
}

/// The side it was on while it fits there, then the wanted one, then the other, then the one with more room.
/// `before` is the room above or to the left, `after` below or to the right.
fn choose_side(ui: &Ui, id: u64, wanted: Place, size: f32, before: f32, after: f32) -> Place {
    let old = ui.texts.old_sides.iter().rfind(|s| s.id == id && s.wanted == wanted);
    let first = old.map_or(wanted, |s| s.side);
    let (room, other) = if is_before(first) { (before, after) } else { (after, before) };
    if size <= room + WRAP_SLACK {
        return first;
    }
    if size <= other + WRAP_SLACK {
        return opposite(first);
    }
    if room > other || (room == other && first == wanted) { first } else { opposite(first) }
}

fn is_before(side: Place) -> bool {
    matches!(side, Place::Above | Place::LeftOf)
}

fn opposite(side: Place) -> Place {
    match side {
        Place::Below => Place::Above,
        Place::Above => Place::Below,
        Place::LeftOf => Place::RightOf,
        Place::RightOf => Place::LeftOf,
        _ => side,
    }
}
