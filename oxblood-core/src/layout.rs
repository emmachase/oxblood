//! Sizes and places every node: [`Node::rect`], [`Node::content`] and [`Node::para`].
//!
//! Widths never depend on heights, so nothing is solved twice. For the tree, and then for each placed node:
//!   1. from the leaves up, how wide everything wants to be and how narrow it can get ([`measure`])
//!   2. from the root down, how wide it is and where ([`arrange_inside`])
//!   3. and 4. the same for heights, with texts wrapped to their width in between
//! All of it runs over [`LBox`], a small copy of what matters in a [`Style`], with 0 for x and 1 for y.

mod flex;
mod grid;
mod place;

use std::mem;

use crate::*;

pub(crate) use flex::*;
pub(crate) use grid::*;
pub use place::*;

/// A node while it's laid out. Arrays are for x and y.
#[derive(Clone, Debug)]
pub(crate) struct LBox {
    pub(crate) parent: u32,
    /// Children in the flow only
    pub(crate) first: u32,
    pub(crate) last: u32,
    pub(crate) next: u32,
    /// Where its descendants end
    pub(crate) end: u32,
    /// The root of the tree it's laid out with: a node that isn't in a flow, or [`NIL`] for one that plays its `exit`
    pub(crate) layer: u32,
    pub(crate) para: u32,
    pub(crate) kept: u32,
    pub(crate) lines: u32,
    pub(crate) nowrap: bool,
    pub(crate) text_align: Align,
    pub(crate) flow: Flow,
    pub(crate) align: Align,
    pub(crate) justify: Justify,
    /// Across its parent
    pub(crate) own: Align,
    /// Its first line is the one its parent stands on
    pub(crate) leads: bool,
    pub(crate) wrap: bool,
    /// The first of its line in a wrapping row
    pub(crate) breaks: bool,
    pub(crate) scrolls: [bool; 2],
    pub(crate) len: [Len; 2],
    pub(crate) min: [f32; 2],
    pub(crate) max: [f32; 2],
    pub(crate) aspect: f32,
    pub(crate) gap: f32,
    pub(crate) gap_cross: f32,
    pub(crate) before: [f32; 2],
    pub(crate) after: [f32; 2],
    pub(crate) cols: u32,
    pub(crate) col_min: f32,
    /// Where its columns are in [`GridWork::columns`], [`NIL`] for equal ones
    pub(crate) track: u32,
    /// As a cell of a grid
    pub(crate) col: u32,
    pub(crate) row: u32,
    pub(crate) span: u32,
    pub(crate) row_span: u32,
    /// The smallest and the preferred size
    pub(crate) low: [f32; 2],
    pub(crate) fit: [f32; 2],
    pub(crate) at: [f32; 2],
    pub(crate) size: [f32; 2],
    pub(crate) content: [f32; 2],
    /// In the window
    pub(crate) win: [f32; 2],
    /// From its top to where its first line of text stands, not set without text. Only when something is aligned to it.
    pub(crate) base: f32,
    /// A picture in its own size, which shrinks but doesn't stretch
    pub(crate) natural: bool,
    /// Scrolled to the end, it stays there
    pub(crate) sticks: bool,
    /// How many absolute children still have to be placed
    pub(crate) board: u32,
    /// Out of the flow and already placed
    pub(crate) placed: bool,
}

pub(crate) fn layout(ui: &mut Ui) {
    // Out of `ui` while they're worked on, for the borrow checker
    let mut boxes = mem::take(&mut ui.texts.boxes);
    let mut flex = mem::take(&mut ui.texts.flex);
    let mut roots = mem::take(&mut ui.texts.roots);
    gather(ui, &mut boxes, &mut roots);
    let all = boxes.len();
    measure(&mut boxes, &mut flex, &mut ui.texts.grid, 0, 0, all, NIL, false);
    for &r in &roots {
        if ui.nodes[r as usize].style.place != Place::Inline {
            continue;
        }
        let w = root_size(&boxes[r as usize], 0, ui.size.x);
        layer_widths(ui, &mut boxes, &mut flex, r, w);
        let h = root_size(&boxes[r as usize], 1, ui.size.y);
        layer_heights(ui, &mut boxes, &mut flex, r, h);
    }
    mem::swap(&mut ui.texts.sides, &mut ui.texts.old_sides);
    ui.texts.sides.clear();
    keep_hanging(ui);
    for &r in &roots {
        place_root(ui, &mut boxes, &mut flex, r);
    }
    for i in 0..boxes.len() {
        if boxes[i].layer == NIL {
            continue;
        }
        note_place(ui, &mut boxes, i);
        let b = &boxes[i];
        let node = &mut ui.nodes[i];
        node.rect = Rect { x: b.at[0], y: b.at[1], w: b.size[0], h: b.size[1] };
        node.content = Vec2 { x: b.content[0], y: b.content[1] };
        node.para = b.para;
    }
    ui.texts.boxes = boxes;
    ui.texts.flex = flex;
    ui.texts.roots = roots;
    ui.texts.sweep();
}

/// Works out where a node is in the window for [`Kept::laid`], whose parent has been here. When the app has read
/// another place in this pass it declares again, but not forever.
fn note_place(ui: &mut Ui, boxes: &mut [LBox], n: usize) {
    let parent = boxes[n].parent;
    let mut p = vec2(boxes[n].at[0], boxes[n].at[1]);
    if parent != NIL {
        let win = boxes[parent as usize].win;
        p = p.add(vec2(win[0], win[1])).sub(scroll_of(ui, boxes, parent));
    }
    boxes[n].win = [p.x, p.y];
    let laid = rect(p.x, p.y, boxes[n].size[0], boxes[n].size[1]);
    let kept = &mut ui.kept[boxes[n].kept as usize];
    let moved = mem::take(&mut kept.laid_read) && !is_close(kept.laid, laid);
    kept.laid = laid;
    kept.cut = false;
    if moved {
        ui.lay_again();
    }
    if boxes[n].para == NIL || !ui.texts.paras[boxes[n].para as usize].cut {
        return;
    }
    // What's around it is asked, as texts can't be open
    let mut at = n as u32;
    while at != NIL {
        let b = &boxes[at as usize];
        if mem::replace(&mut ui.kept[b.kept as usize].cut, true) {
            break;
        }
        at = b.parent;
    }
}

impl Ui {
    /// Another pass, or another frame when there were enough. But only one, for an app that never settles.
    pub(crate) fn lay_again(&mut self) {
        if self.passes < MOST_PASSES {
            self.again = true;
        } else if self.motions.late + 1 != self.motions.tick {
            self.motions.late = self.motions.tick;
            self.awake = true;
        }
    }
}

/// How often the app declares for one frame at most, also when it never settles.
pub const MOST_PASSES: u32 = 3;

fn is_close(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01
}

/// Fills `boxes`, finds every text and its style, and collects what isn't in a flow in `roots`.
fn gather(ui: &mut Ui, boxes: &mut Vec<LBox>, roots: &mut Vec<u32>) {
    boxes.clear();
    roots.clear();
    ui.texts.looks.clear();
    ui.texts.look_of.clear();
    ui.texts.scrollers.clear();
    ui.texts.baselines = false;
    ui.texts.grid.columns.clear();
    let base = theme_look(ui.theme, &ui.font);
    ui.texts.looks.push(base);
    for (i, node) in ui.nodes.iter().enumerate() {
        let n = i as u32;
        let parent = node.parent;
        let up = parent as usize;
        let s = &node.style;
        let mut look = if parent == NIL { 0 } else { ui.texts.look_of[up] };
        if let Some(own) = own_look(s, ui.texts.looks[look as usize], base, n, &ui.nodes, &ui.font) {
            look = ui.texts.looks.len() as u32;
            ui.texts.looks.push(own);
        }
        ui.texts.look_of.push(look);
        let above = if parent == NIL { Align::Start } else { boxes[up].align };
        let mut b = to_box(s, parent, n, node.kept, above);
        let kept = &mut ui.kept[b.kept as usize];
        if kept.node != n || (parent != NIL && boxes[up].layer == NIL) {
            b.layer = NIL;
            boxes.push(b);
            continue;
        }
        if parent == NIL || s.place != Place::Inline {
            roots.push(n);
            if parent != NIL && s.place == Place::Absolute {
                boxes[up].board += 1;
            }
        } else {
            b.layer = boxes[up].layer;
            if boxes[up].flow == Flow::Grid {
                b.use_spans(s);
            }
            let last = mem::replace(&mut boxes[up].last, n);
            if last == NIL {
                boxes[up].first = n;
            } else {
                boxes[last as usize].next = n;
            }
        }
        if b.flow == Flow::Grid {
            b.use_columns(&mut ui.texts.grid, &s.columns);
        }
        if b.scrolls[0] || b.scrolls[1] {
            ui.texts.scrollers.push(n);
        } else if kept.scroll != Vec2::DEFAULT {
            // It did until now, and painting goes by `scroll` alone
            kept.stick(Vec2::DEFAULT);
        }
        if b.own == Align::Baseline {
            ui.texts.baselines = true;
        }
        if s.image.n != 0 && node.first == NIL {
            b.use_picture(ui.images.size(s.image));
        }
        let is_text = node.text_to > node.text_from || matches!(s.role, Role::Text | Role::Heading);
        if is_text && node.first == NIL {
            let text = &ui.text_pool[node.text_from as usize..node.text_to as usize];
            let l = ui.texts.looks[look as usize];
            let key = spans_key(&ui.spans, node, l.key);
            b.para = find_para(&mut ui.texts, text, key, b.kept);
            if b.para == NIL {
                let spec = l.spec(&ui.nodes, &ui.font);
                let parts = text_parts(&ui.spans, node, &spec);
                b.para = make_para(&*ui.fonts, &mut ui.texts, text, key, l, spec, &parts, b.kept);
            }
            let para = &ui.texts.paras[b.para as usize];
            b.fit[0] = para.natural_w;
            // A line that ends with dots can get very short
            let dots = b.lines == 1 || (b.lines > 0 && b.nowrap);
            b.low[0] = if dots {
                b.fit[0].min(l.size)
            } else if b.nowrap {
                b.fit[0]
            } else {
                para.word_w
            };
        }
        boxes.push(b);
    }
    for i in (0..boxes.len()).rev() {
        let LBox { parent, layer, end, .. } = boxes[i];
        if parent == NIL || layer == NIL {
            continue;
        }
        let above = &mut boxes[parent as usize];
        above.end = above.end.max(end);
    }
}

fn to_box(s: &Style, parent: u32, n: u32, kept: u32, above: Align) -> LBox {
    let pad = s.padding();
    LBox {
        parent,
        first: NIL,
        last: NIL,
        next: NIL,
        end: n + 1,
        layer: n,
        para: NIL,
        kept,
        lines: s.lines,
        nowrap: s.nowrap,
        text_align: s.text_align,
        flow: s.flow,
        align: s.align,
        justify: s.justify,
        own: s.self_align.unwrap_or(above),
        leads: s.baseline,
        wrap: s.wrap && s.flow == Flow::Row && !s.scroll_x,
        breaks: false,
        scrolls: [s.scroll_x, s.scroll_y],
        len: [s.w, s.h],
        min: [s.min_w, s.min_h],
        max: [or_else(s.max_w, f32::INFINITY), or_else(s.max_h, f32::INFINITY)],
        aspect: s.aspect,
        gap: s.gap,
        gap_cross: or_else(s.gap_cross, s.gap),
        before: [pad.l, pad.t],
        after: [pad.r, pad.b],
        cols: s.cols,
        col_min: s.col_min,
        track: NIL,
        col: 0,
        row: 0,
        span: 1,
        row_span: 1,
        low: [0.0; 2],
        fit: [0.0; 2],
        at: [0.0; 2],
        size: [0.0; 2],
        content: [0.0; 2],
        win: [0.0; 2],
        base: UNSET,
        natural: false,
        sticks: s.stick_end,
        board: 0,
        placed: false,
    }
}

impl LBox {
    /// Gives a node without children the size of its picture, where the style leaves it open.
    fn use_picture(&mut self, size: Vec2) {
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        if !is_set(self.aspect) {
            self.aspect = size.x / size.y;
        }
        if !matches!(self.len[0], Len::Fit) || matches!(self.len[1], Len::Px(_)) {
            return;
        }
        self.natural = true;
        let w = size.x.min(self.max[1] * self.aspect);
        self.low[0] = w;
        self.fit[0] = w;
    }
}

fn root_size(b: &LBox, a: usize, room: f32) -> f32 {
    let size = match b.len[a] {
        Len::Fit => b.fit[a],
        Len::Fill | Len::Share(_) => room,
        Len::Px(v) => v,
        Len::Part(p) => p * room,
    };
    b.limit(a, size)
}

/// Lays out what's inside root `r` for a width, up to how high everything wants to be.
pub(crate) fn layer_widths(ui: &mut Ui, boxes: &mut [LBox], flex: &mut Vec<FlexItem>, r: u32, w: f32) {
    let from = r as usize;
    boxes[from].size[0] = w;
    let to = boxes[from].end as usize;
    for i in from..to {
        if boxes[i].layer == r {
            arrange_inside(boxes, flex, &mut ui.texts.grid, 0, i);
        }
    }
    for b in &mut boxes[from..to] {
        if b.para != NIL && b.layer == r {
            wrap_node(ui, b);
        }
    }
    let bases = ui.texts.baselines;
    measure(boxes, flex, &mut ui.texts.grid, 1, from, to, r, bases);
}

/// Lays out what's inside root `r` for a height, after [`layer_widths`].
pub(crate) fn layer_heights(ui: &mut Ui, boxes: &mut [LBox], flex: &mut Vec<FlexItem>, r: u32, h: f32) {
    let from = r as usize;
    boxes[from].size[1] = h;
    for i in from..boxes[from].end as usize {
        if boxes[i].layer == r {
            arrange_inside(boxes, flex, &mut ui.texts.grid, 1, i);
        }
    }
    for i in 0..ui.texts.scrollers.len() {
        let b = &boxes[ui.texts.scrollers[i] as usize];
        // With absolute children it isn't known yet how far
        if b.layer == r && b.board == 0 {
            keep_scroll(ui, b);
        }
    }
}

/// Wraps the text of a node to its width, which says how high it is.
fn wrap_node(ui: &mut Ui, b: &mut LBox) {
    let room = (b.size[0] - b.before[0] - b.after[0]).max(0.0);
    let fit = ParaFit { w: room, lines: b.lines, nowrap: b.nowrap, align: b.text_align };
    b.para = fit_para(&*ui.fonts, &mut ui.texts, b.para, fit, b.kept);
    let para = &ui.texts.paras[b.para as usize];
    b.content = [para.w + b.before[0] + b.after[0], para.h + b.before[1] + b.after[1]];
    b.low[1] = para.h;
    b.fit[1] = para.h;
    b.base = b.before[1] + para.lines[0].base;
}

/// Notes how far a node can scroll, and keeps it inside.
pub(crate) fn keep_scroll(ui: &mut Ui, b: &LBox) {
    let k = &mut ui.kept[b.kept as usize];
    let max = Vec2 { x: scroll_room(b, 0), y: scroll_room(b, 1) };
    if b.sticks {
        let old = k.scroll_max;
        if b.flow == Flow::Row {
            if b.scrolls[0] && k.scroll_to.x >= old.x - 0.5 {
                k.stick(vec2(max.x, k.scroll.y));
            }
        } else if b.scrolls[1] && k.scroll_to.y >= old.y - 0.5 {
            k.stick(vec2(k.scroll.x, max.y));
        }
    }
    k.scroll_max = max;
    k.scroll = clamp_to(k.scroll, max);
    k.scroll_to = clamp_to(k.scroll_to, max);
}

impl Kept {
    fn stick(&mut self, to: Vec2) {
        self.scroll = to;
        self.scroll_to = to;
    }
}

fn scroll_room(b: &LBox, a: usize) -> f32 {
    let over = b.content[a] - b.size[a];
    // Less is rounding
    if b.scrolls[a] && over > 0.01 { over } else { 0.0 }
}

fn clamp_to(v: Vec2, max: Vec2) -> Vec2 {
    Vec2 { x: v.x.clamp(0.0, max.x), y: v.y.clamp(0.0, max.y) }
}

#[cfg(test)]
mod tests;
