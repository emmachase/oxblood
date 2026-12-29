//! Columns, rows and stacks, and what grids share with them, for one direction at a time: `a` is 0 for x and 1 for y.

use std::iter;

use crate::*;

/// Something that gets a part of a line: a child, or a column or row of a grid.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FlexItem {
    pub(crate) node: u32,
    /// What it wants, and what's left of it when there's too little room
    pub(crate) basis: f32,
    pub(crate) low: f32,
    pub(crate) max: f32,
    /// Its share of the space that's left, 0 for none
    pub(crate) weight: f32,
    pub(crate) size: f32,
    pub(crate) done: bool,
    // Only for columns and rows of a grid
    pub(crate) at: f32,
    /// How far below the top of a row its texts stand
    pub(crate) base: f32,
    /// Gets larger for a cell that needs more
    pub(crate) grows: bool,
}

impl FlexItem {
    pub(crate) fn new(node: u32, basis: f32, low: f32, max: f32, weight: f32) -> Self {
        Self { node, basis, low, max, weight, size: 0.0, done: false, at: 0.0, base: 0.0, grows: false }
    }
}

/// Child `from` and those after it, up to but not including `to`, with their indices.
pub(super) fn siblings(boxes: &[LBox], from: u32, to: u32) -> impl Iterator<Item = (u32, &LBox)> {
    let mut next = from;
    iter::from_fn(move || {
        if next == to {
            return None;
        }
        let at = next;
        let b = &boxes[at as usize];
        next = b.next;
        Some((at, b))
    })
}

impl LBox {
    pub(crate) fn limit(&self, a: usize, size: f32) -> f32 {
        size.min(self.max[a]).max(or_else(self.min[a], 0.0))
    }

    #[inline]
    fn main_axis(&self) -> usize {
        if self.flow == Flow::Row { 0 } else { 1 }
    }

    /// How narrow a child gets when it isn't next to others.
    #[inline]
    pub(crate) fn low_across(&self, a: usize) -> f32 {
        if a == 0 && self.natural { or_else(self.min[0], 0.0).min(self.fit[0]) } else { self.low[a] }
    }

    /// A size that doesn't depend on what's inside or around it.
    pub(super) fn fixed_size(&self, a: usize) -> Option<f32> {
        if let Len::Px(v) = self.len[a] {
            return Some(v);
        }
        if !is_set(self.aspect) || !matches!(self.len[a], Len::Fit) {
            return None;
        }
        if a == 1 {
            return Some(self.size[0] / self.aspect);
        }
        if let Len::Px(h) = self.len[1] { Some(h * self.aspect) } else { None }
    }

    /// From its top to the line it stands on.
    #[inline]
    pub(crate) fn stands(&self) -> f32 {
        or_else(self.base, self.fit[1])
    }

    /// Sizes a child across the flow and places it in `room` from `start` on. `inner` is what a [`Len::Part`] is of.
    pub(crate) fn put(&mut self, a: usize, start: f32, room: f32, inner: f32, align: Align, stretches: bool) {
        let stretch = align == Align::Stretch && stretches && !(a == 0 && self.natural) && self.fixed_size(a).is_none();
        let size = match self.len[a] {
            Len::Fit if stretch => room,
            Len::Fit => self.fit[a].min(room).max(self.low_across(a)),
            Len::Fill | Len::Share(_) => room,
            Len::Px(v) => v,
            Len::Part(p) => p * inner,
        };
        let size = self.limit(a, size);
        self.size[a] = size;
        self.at[a] = start + moved(align, room - size);
    }
}

impl Len {
    /// The share of the space that's left which a child wants.
    #[inline]
    pub(crate) fn weight(self) -> f32 {
        match self {
            Len::Fill => 1.0,
            Len::Share(s) => s.max(0.0),
            _ => 0.0,
        }
    }

    #[inline]
    pub(crate) fn is_share(self) -> bool {
        matches!(self, Len::Fill | Len::Share(_))
    }
}

/// Works out `low` and `fit` of nodes `from` to `to` that are in `layer`, or in any when that's [`NIL`].
/// With `bases` also where the first line of text is.
pub(crate) fn measure(
    boxes: &mut [LBox],
    flex: &mut Vec<FlexItem>,
    work: &mut GridWork,
    a: usize,
    from: usize,
    to: usize,
    layer: u32,
    bases: bool,
) {
    for i in (from..to).rev() {
        let b = &boxes[i];
        if b.layer == NIL || (layer != NIL && b.layer != layer) {
            continue;
        }
        let (mut low, mut fit) = if b.para != NIL || (a == 0 && b.natural) {
            (b.low[a], b.fit[a])
        } else if b.flow == Flow::Grid && b.first != NIL {
            measure_grid(boxes, flex, work, a, i)
        } else {
            measure_children(boxes, a, i)
        };
        let b = &mut boxes[i];
        let pad = b.before[a] + b.after[a];
        low = if b.scrolls[a] { pad } else { low + pad };
        fit += pad;
        if let Some(v) = b.fixed_size(a) {
            low = v;
            fit = v;
        }
        fit = b.limit(a, fit);
        // A minimum of its own counts instead of the content's
        b.low[a] = or_else(b.min[a], low).min(fit);
        b.fit[a] = fit;
        if bases && a == 1 && b.first != NIL {
            let grid = b.flow == Flow::Grid;
            boxes[i].base = if grid { grid_base(boxes, flex, i) } else { first_base(boxes, i) };
        }
    }
}

/// Where the first line of text inside node `i` stands when it's as high as it wants to be.
fn first_base(boxes: &[LBox], i: usize) -> f32 {
    let b = &boxes[i];
    let inner = b.fit[1] - b.before[1] - b.after[1];
    let column = b.flow == Flow::Column;
    // All of a column moves together, elsewhere each child on its own
    let mut y = b.before[1];
    if column {
        let mut used = 0.0 - b.gap;
        for (_, c) in siblings(boxes, b.first, NIL) {
            used += c.fit[1] + b.gap;
        }
        y += moved(stack_align(b.justify), (inner - used).max(0.0));
    }
    let (line, _) = row_base(boxes, b.first, NIL);
    let lead = leading(boxes, b.first);
    for (at, c) in siblings(boxes, b.first, NIL) {
        if is_set(c.base) && (lead == NIL || lead == at) {
            if column {
                return y + c.base;
            }
            let align = if b.flow == Flow::Stack { stack_align(b.justify) } else { c.own };
            if align == Align::Baseline {
                return y + line;
            }
            // The first row of several is as high as it needs to be
            return y + c.base + if b.wrap { 0.0 } else { moved(align, inner - c.fit[1]) };
        }
        if column {
            y += c.fit[1] + b.gap;
        }
    }
    UNSET
}

/// The first of these siblings that says its line is the one that counts.
pub(crate) fn leading(boxes: &[LBox], first: u32) -> u32 {
    siblings(boxes, first, NIL).find(|(_, b)| b.leads && is_set(b.base)).map_or(NIL, |(at, _)| at)
}

/// How far something goes with `free` around it.
#[inline]
pub(super) fn moved(align: Align, free: f32) -> f32 {
    match align {
        Align::Center => free * 0.5,
        Align::End => free,
        _ => 0.0,
    }
}

/// How far below the top of a line its texts stand, and how high it is, for children `from` up to `to`.
fn row_base(boxes: &[LBox], from: u32, to: u32) -> (f32, f32) {
    let mut above: f32 = 0.0;
    let mut below: f32 = 0.0;
    let mut h: f32 = 0.0;
    for (_, c) in siblings(boxes, from, to) {
        let fit = c.fit[1];
        if c.own == Align::Baseline {
            // Without text its bottom stands on the line
            let base = or_else(c.base, fit);
            above = above.max(base);
            below = below.max(fit - base);
        } else {
            h = h.max(fit);
        }
    }
    (above, h.max(above + below))
}

/// How little room the children of node `i` can do with and how much they want, without the padding.
fn measure_children(boxes: &[LBox], a: usize, i: usize) -> (f32, f32) {
    let b = &boxes[i];
    if b.first == NIL {
        return (0.0, 0.0);
    }
    if b.wrap && a == 1 {
        return measure_lines(boxes, i);
    }
    let mut low: f32 = 0.0;
    let mut fit: f32 = 0.0;
    if b.flow == Flow::Stack || a != b.main_axis() {
        for (_, c) in siblings(boxes, b.first, NIL) {
            low = low.max(c.low_across(a));
            fit = fit.max(c.fit[a]);
        }
        if a == 1 && b.flow == Flow::Row {
            let (_, h) = row_base(boxes, b.first, NIL);
            if h > fit {
                return (h, h);
            }
        }
        return (low, fit);
    }
    let mut gaps = 0.0 - b.gap;
    let mut widest: f32 = 0.0;
    // Shares keep their proportions, so the one that needs the most for its share decides
    let mut share: f32 = 0.0;
    let mut weights: f32 = 0.0;
    for (_, c) in siblings(boxes, b.first, NIL) {
        let weight = c.len[a].weight();
        if weight > 0.0 {
            share = share.max(c.fit[a] / weight);
            weights += weight;
        } else {
            fit += c.fit[a];
        }
        low += c.low[a];
        widest = widest.max(c.low[a]);
        gaps += b.gap;
    }
    (if b.wrap { widest } else { low + gaps }, fit + share * weights + gaps)
}

/// The heights of the lines of a wrapping row.
fn measure_lines(boxes: &[LBox], i: usize) -> (f32, f32) {
    let mut sum = 0.0;
    let mut from = boxes[i].first;
    loop {
        let to = next_line(boxes, from);
        sum += row_base(boxes, from, to).1;
        if to == NIL {
            return (sum, sum);
        }
        sum += boxes[i].gap_cross;
        from = to;
    }
}

/// Gives the children of node `i` their size and place, now that it has its own.
pub(crate) fn arrange_inside(boxes: &mut [LBox], flex: &mut Vec<FlexItem>, work: &mut GridWork, a: usize, i: usize) {
    let b = &mut boxes[i];
    let first = b.first;
    if first == NIL {
        if b.para == NIL {
            b.content[a] = b.before[a] + b.after[a];
        }
        return;
    }
    let start = b.before[a];
    let after = b.after[a];
    let inner = (b.size[a] - start - after).max(0.0);
    let scrolls = b.scrolls[a];
    if b.flow == Flow::Grid {
        arrange_grid(boxes, flex, work, a, i, start, inner);
    } else if b.flow == Flow::Stack {
        let align = if a == 1 { stack_align(b.justify) } else { Align::Start };
        let mut at = first;
        while at != NIL {
            let c = &mut boxes[at as usize];
            let own = if a == 0 { c.own } else { align };
            let room = if scrolls { inner.max(c.fit[a]) } else { inner };
            c.put(a, start, room, inner, own, a == 0);
            at = c.next;
        }
    } else if a == b.main_axis() {
        if b.wrap {
            arrange_wrapped(boxes, flex, i, start, inner);
        } else {
            arrange_line(boxes, flex, a, i, first, NIL, start, inner);
        }
    } else if b.wrap {
        arrange_lines_down(boxes, i, start, inner);
    } else {
        // Without a limit everything is as wide as the widest
        let room = if scrolls { inner.max(b.fit[a] - start - after) } else { inner };
        let base = if a == 1 { row_base(boxes, first, NIL).0 } else { 0.0 };
        let mut at = first;
        while at != NIL {
            let c = &mut boxes[at as usize];
            c.put(a, start, room, inner, c.own, true);
            if a == 1 && c.own == Align::Baseline {
                c.at[1] += base - c.stands();
            }
            at = c.next;
        }
    }
    let end = siblings(boxes, first, NIL).fold(start, |end, (_, c)| end.max(c.at[a] + c.size[a]));
    boxes[i].content[a] = end + after;
}

/// The first child of the line after the one `from` starts, or [`NIL`].
fn next_line(boxes: &[LBox], from: u32) -> u32 {
    siblings(boxes, boxes[from as usize].next, NIL).find(|(_, b)| b.breaks).map_or(NIL, |(at, _)| at)
}

/// How `justify` places a single thing.
fn stack_align(j: Justify) -> Align {
    match j {
        Justify::Start | Justify::Between => Align::Start,
        Justify::Center | Justify::Around | Justify::Evenly => Align::Center,
        Justify::End => Align::End,
    }
}

/// Lays out children `from` up to but not including `to` behind each other.
fn arrange_line(
    boxes: &mut [LBox],
    flex: &mut Vec<FlexItem>,
    a: usize,
    i: usize,
    from: u32,
    to: u32,
    start: f32,
    inner: f32,
) {
    let LBox { scrolls, mut gap, justify, .. } = boxes[i];
    let scrolls = scrolls[a];
    flex.clear();
    flex.extend(siblings(boxes, from, to).map(|(at, c)| {
        let basis = match c.len[a] {
            Len::Part(p) => c.limit(a, p * inner),
            Len::Fill | Len::Share(_) => c.low[a],
            _ => c.fit[a],
        };
        // Without a limit there's always room for all of it
        let low = if scrolls && c.len[a].is_share() { c.fit[a] } else { c.low[a] };
        FlexItem::new(at, basis, low, c.max[a], c.len[a].weight())
    }));
    let count = flex.len();
    if count == 0 {
        return;
    }
    let gaps = gap * (count - 1) as f32;
    let used = distribute(flex, inner - gaps, !scrolls) + gaps;
    let mut free = inner - used;
    if scrolls {
        free = free.max(0.0);
    }
    let n = count as f32;
    let mut x = start;
    match justify {
        Justify::Start => {}
        Justify::Center => x += free * 0.5,
        Justify::End => x += free,
        Justify::Between => {
            if count > 1 {
                gap += free.max(0.0) / (n - 1.0);
            }
        }
        Justify::Around => {
            gap += free.max(0.0) / n;
            x += free.max(0.0) / n * 0.5;
        }
        Justify::Evenly => {
            gap += free.max(0.0) / (n + 1.0);
            x += free.max(0.0) / (n + 1.0);
        }
    }
    for item in flex {
        let c = &mut boxes[item.node as usize];
        c.size[a] = item.size;
        c.at[a] = x;
        x += item.size + gap;
    }
}

/// Sizes the items for `room` and returns how much they take.
///
/// Those with a weight share what the others leave. Whoever ends up under its smallest or over its largest size gets
/// just that, and the rest is shared again among the others. If it's too little even so, the others shrink in
/// proportion to what they can give, so all of them reach their smallest size at the same time.
pub(crate) fn distribute(items: &mut [FlexItem], room: f32, shrinks: bool) -> f32 {
    let mut fixed = 0.0;
    let mut weights = 0.0;
    for item in &mut *items {
        item.size = item.basis;
        item.done = item.weight <= 0.0;
        if item.done {
            fixed += item.size;
        } else {
            weights += item.weight;
        }
    }
    let mut left = room - fixed;
    while weights > 0.0 {
        // Positive when more is needed for smallest sizes than largest ones give back
        let mut off = 0.0;
        for item in items.iter_mut().filter(|item| !item.done) {
            let share = left * item.weight / weights;
            item.size = share.min(item.max).max(item.low);
            off += item.size - share;
        }
        let mut next = left;
        let mut rest = 0.0;
        let mut froze = false;
        for item in items.iter_mut().filter(|item| !item.done) {
            let share = left * item.weight / weights;
            if (off >= 0.0 && item.size > share) || (off <= 0.0 && item.size < share) {
                item.done = true;
                froze = true;
                next -= item.size;
            } else {
                rest += item.weight;
            }
        }
        if !froze {
            break;
        }
        left = next;
        weights = rest;
    }
    let mut used = 0.0;
    let mut give = 0.0;
    for item in &*items {
        used += item.size;
        if item.weight <= 0.0 {
            give += (item.basis - item.low).max(0.0);
        }
    }
    if used <= room || !shrinks || give <= 0.0 {
        return used;
    }
    let part = ((used - room) / give).min(1.0);
    used = 0.0;
    for item in items {
        if item.weight <= 0.0 {
            item.size -= (item.basis - item.low).max(0.0) * part;
        }
        used += item.size;
    }
    used
}

/// Breaks a row into lines, each as full as it gets.
fn arrange_wrapped(boxes: &mut [LBox], flex: &mut Vec<FlexItem>, i: usize, start: f32, inner: f32) {
    let gap = boxes[i].gap;
    let mut from = boxes[i].first;
    let mut at = from;
    let mut w = 0.0;
    while at != NIL {
        let c = &mut boxes[at as usize];
        let size = match c.len[0] {
            Len::Part(p) => c.limit(0, p * inner),
            _ => c.fit[0],
        };
        let next = c.next;
        c.breaks = at != from && w + gap + size > inner + WRAP_SLACK;
        if c.breaks {
            arrange_line(boxes, flex, 0, i, from, at, start, inner);
            from = at;
            w = size;
        } else {
            w += if at == from { size } else { gap + size };
        }
        at = next;
    }
    arrange_line(boxes, flex, 0, i, from, NIL, start, inner);
}

/// The heights of a wrapping row's children. A single line is as high as the row, more are as high as they need to be.
fn arrange_lines_down(boxes: &mut [LBox], i: usize, start: f32, inner: f32) {
    let LBox { first, gap_cross, .. } = boxes[i];
    let mut from = first;
    let mut y = start;
    while from != NIL {
        let to = next_line(boxes, from);
        let (base, mut h) = row_base(boxes, from, to);
        if from == first && to == NIL {
            h = h.max(inner);
        }
        while from != to {
            let c = &mut boxes[from as usize];
            c.put(1, y, h, inner, c.own, true);
            if c.own == Align::Baseline {
                c.at[1] += base - c.stands();
            }
            from = c.next;
        }
        y += h + gap_cross;
    }
}
