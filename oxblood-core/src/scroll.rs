//! Scrolling: the wheel, and bringing nodes into view.
//!
//! [`Kept::scroll`] is where an area is and [`Kept::scroll_to`] where it's going, both from 0 to [`Kept::scroll_max`].
//! A touchpad moves both at once, everything else moves `scroll_to` and [`scroll_on`] follows. Layout sets `scroll_max`.

use std::mem;

use crate::*;

/// A wheel that rests this many seconds has ended its gesture, and so has a touchpad of a system that doesn't say when the
/// fingers are gone.
pub(crate) const WHEEL_PAUSE: f64 = 0.5;

/// The same where the system says it: fingers may rest on the touchpad for a while, but this is long enough, since some
/// wheels turn as finely as a touchpad and never end.
pub(crate) const WHEEL_RESTS: f64 = 2.0;

/// Moving the pointer this far ends it too, except where the system says when it ends
pub(crate) const WHEEL_LEAVES: f32 = 8.0;

/// Two thirds of the way in this many seconds, so a notch takes about 0.15
pub(crate) const SCROLL_TIME: f32 = 0.05;

/// Space around a node that's brought into view
pub(crate) const REVEAL_SPACE: f32 = 8.0;

impl Ui {
    /// Scrolls everything around a node so that it can be seen. It can be one that's declared for the first time.
    pub fn scroll_to(&mut self, id: u64) {
        self.input.reveal.push(id);
    }
}

/// Everything from the first turn until the fingers are gone or the wheel rests is one gesture, and all of it goes to one
/// node: the nearest going outward from the pointer that can scroll this way when it begins, or that reads the wheel. What
/// that can't use is lost, so a long scroll over a list ends at its end and doesn't turn the page around it.
pub(crate) fn wheel_turned(ui: &mut Ui, at: Vec2, mut by: Vec2, precise: bool, mods: Mods, phase: Phase) {
    // Shift turns it sideways, unless the system did that already
    if mods.shift && by.x == 0.0 {
        by = vec2(by.y, 0.0);
    }
    if phase == Phase::Ended {
        ui.input.wheel_phases = true;
        end_wheel(ui, by);
        return;
    }
    let begins = ui.input.wheel_area == 0 || !wheel_goes_on(ui, at, phase);
    if begins {
        end_wheel(ui, Vec2::DEFAULT);
        if by == Vec2::DEFAULT {
            return;
        }
        // While nothing can move it hasn't begun, so turning around at an end still finds what can
        let n = wheel_target(ui, node_at(ui, at), by);
        if n == NIL {
            return;
        }
        ui.input.wheel_area = ui.nodes[n as usize].id;
        ui.input.wheel_reads = !wheel_moves(ui, n, by);
        ui.input.wheel_at = at;
    }
    ui.input.wheel_time = ui.now;
    ui.input.wheel_phase = phase;
    let n = ui.find_node(ui.input.wheel_area);
    if n == NIL {
        return;
    }
    if ui.input.wheel_reads {
        tell_wheel(ui, Wheel { delta: by, phase, began: begins, ended: false });
    } else {
        scroll_by(ui, n, by, precise);
    }
}

/// Whether a turn still belongs to the gesture before.
fn wheel_goes_on(ui: &Ui, at: Vec2, phase: Phase) -> bool {
    if ui.now - ui.input.wheel_time >= wheel_rest(ui, phase) {
        return false;
    }
    if ui.input.wheel_phases && phase != Phase::Notch {
        return true;
    }
    // What it turned may be gone, and then a wheel turns what came in its place
    at.sub(ui.input.wheel_at).length() < WHEEL_LEAVES
        && (phase != Phase::Notch || ui.find_node(ui.input.wheel_area) != NIL)
}

fn wheel_rest(ui: &Ui, phase: Phase) -> f64 {
    if ui.input.wheel_phases && phase != Phase::Notch { WHEEL_RESTS } else { WHEEL_PAUSE }
}

/// The gesture is over, and `by` the last of it.
fn end_wheel(ui: &mut Ui, by: Vec2) {
    if ui.input.wheel_area != 0 && ui.input.wheel_reads {
        tell_wheel(ui, Wheel { delta: by, phase: Phase::Ended, began: false, ended: true });
        ui.input.wheel_done = true;
    }
    ui.input.wheel_area = 0;
}

/// Before events are given out: ends the gesture of a wheel that has rested, for whoever reads it.
pub(crate) fn rest_wheel(ui: &mut Ui) {
    if ui.input.wheel_area != 0 && ui.now - ui.input.wheel_time >= wheel_rest(ui, ui.input.wheel_phase) {
        end_wheel(ui, Vec2::DEFAULT);
    }
}

fn tell_wheel(ui: &mut Ui, w: Wheel) {
    let id = ui.input.wheel_area;
    ui.input.wheel_told = id;
    ui.input.signal(id, |s| {
        let was = s.wheel;
        // An end without a turn doesn't hide how the last one was
        let phase = if w.delta == Vec2::DEFAULT && was.delta != w.delta { was.phase } else { w.phase };
        s.wheel =
            Wheel { delta: was.delta.add(w.delta), phase, began: was.began || w.began, ended: was.ended || w.ended };
    });
}

impl Ui {
    /// Scrolling over the open node when nothing in it could scroll that way as the gesture began, for zooming, paging or
    /// pulling to refresh. For most it's enough to use the `delta`:
    /// ```ignore
    /// app.zoom *= 1.0 + ui.wheel(WheelWays::DEFAULT).delta.y * 0.001;
    /// ```
    /// What waits until the user is done has `began` and `ended`:
    /// ```ignore
    /// let w = ui.wheel(WheelWays::DEFAULT);
    /// if w.began {
    ///     app.pulled = 0.0;
    /// }
    /// app.pulled += w.delta.x;
    /// if w.ended {
    ///     app.page = nearest_page(app.page, app.pulled);
    /// }
    /// ```
    ///
    /// What only uses some ways says which, and what's around it gets the others:
    /// `ui.wheel(WheelWays::DEFAULT.left(true).right(true))`.
    pub fn wheel(&mut self, ways: WheelWays) -> Wheel {
        let WheelWays { left, up, right, down, spare } = ways;
        let mut asks = 0;
        for (asked, ask) in [
            (left, ASK_WHEEL_LEFT),
            (up, ASK_WHEEL_UP),
            (right, ASK_WHEEL_RIGHT),
            (down, ASK_WHEEL_DOWN),
            (spare, ASK_WHEEL_SPARE),
        ] {
            if asked {
                asks |= ask;
            }
        }
        self.wants_input(if asks == 0 { ASK_WHEEL } else { asks });
        self.used(self.input.wheel_told == self.id());
        // Nothing else says that it rests
        if self.input.wheel_reads && self.input.wheel_area == self.id() {
            self.wake_in(self.input.wheel_time + wheel_rest(self, self.input.wheel_phase) - self.now);
        }
        self.signals_here().wheel
    }
}

/// Moves an area as far as it goes.
fn scroll_by(ui: &mut Ui, area: u32, by: Vec2, precise: bool) {
    let node = &ui.nodes[area as usize];
    let kept = &mut ui.kept[node.kept as usize];
    // What's left of a smooth scroll is given up for a finger
    let mut wanted = if precise { kept.scroll } else { kept.scroll_to };
    if node.style.scroll_x {
        wanted.x += by.x;
    }
    if node.style.scroll_y {
        wanted.y += by.y;
    }
    let to = within_scroll(wanted, kept.scroll_max);
    if precise {
        kept.scroll = to;
    }
    kept.scroll_to = to;
}

pub(crate) fn wheel_target(ui: &Ui, n: u32, by: Vec2) -> u32 {
    let way = if by.x.abs() > by.y.abs() {
        if by.x < 0.0 { ASK_WHEEL_LEFT } else { ASK_WHEEL_RIGHT }
    } else if by.y < 0.0 {
        ASK_WHEEL_UP
    } else {
        ASK_WHEEL_DOWN
    };
    let mut spare = NIL;
    let mut at = n;
    while at != NIL {
        let node = &ui.nodes[at as usize];
        if wheel_moves(ui, at, by) || wants(node, ASK_WHEEL | way) {
            return at;
        }
        if spare == NIL && wants(node, ASK_WHEEL_SPARE) {
            spare = at;
        }
        if node.style.starts_layer() {
            return spare;
        }
        at = node.parent;
    }
    spare
}

/// Whether node `n` can scroll the way the wheel mostly goes.
fn wheel_moves(ui: &Ui, n: u32, by: Vec2) -> bool {
    let node = &ui.nodes[n as usize];
    let Kept { scroll_to: to, scroll_max: max, .. } = ui.kept[node.kept as usize];
    if by.x.abs() > by.y.abs() {
        node.style.scroll_x && can_scroll(to.x, max.x, by.x)
    } else {
        node.style.scroll_y && can_scroll(to.y, max.y, by.y)
    }
}

fn can_scroll(at: f32, max: f32, by: f32) -> bool {
    if by < 0.0 { at > 0.5 } else { by > 0.0 && at < max - 0.5 }
}

pub(crate) fn within_scroll(at: Vec2, max: Vec2) -> Vec2 {
    vec2(at.x.min(max.x).max(0.0), at.y.min(max.y).max(0.0))
}

/// Moves every area on toward where it's going, by [`Ui::dt`].
pub(crate) fn scroll_on(ui: &mut Ui) {
    let left = if ui.reduced_motion { 0.0 } else { (-ui.dt / SCROLL_TIME).exp() };
    for node in &ui.nodes {
        if !(node.style.scroll_x || node.style.scroll_y) {
            continue;
        }
        let kept = &mut ui.kept[node.kept as usize];
        let to = within_scroll(kept.scroll_to, kept.scroll_max);
        kept.scroll_to = to;
        let rest = to.sub(kept.scroll);
        let next = to.sub(rest.scale(left));
        // Less than half a point is nothing to see, and far down the last bit is more than what's left of a step
        let there = rest.length() * left < 0.5 || (left < 1.0 && next == kept.scroll);
        kept.scroll = if there { to } else { next };
    }
}

pub fn is_scrolling(ui: &Ui) -> bool {
    ui.nodes.iter().any(|n| {
        let kept = &ui.kept[n.kept as usize];
        (n.style.scroll_x || n.style.scroll_y) && kept.scroll != kept.scroll_to
    })
}

/// Does what [`Ui::scroll_to`] asked for, now that layout knows where everything goes.
pub(crate) fn scroll_to_wanted(ui: &mut Ui) {
    for id in mem::take(&mut ui.input.reveal) {
        bring_into_view(ui, ui.find_node(id));
    }
}

pub(crate) fn bring_into_view(ui: &mut Ui, n: u32) {
    if n == NIL {
        return;
    }
    // Where it is in what's around it, going outward
    let mut node = &ui.nodes[n as usize];
    let mut r = node.rect;
    while node.parent != NIL && !node.style.place.floats() {
        node = &ui.nodes[node.parent as usize];
        let area = node.rect;
        let kept = &mut ui.kept[node.kept as usize];
        let mut to = kept.scroll_to;
        if node.style.scroll_x {
            to.x = scroll_showing(to.x, area.w, r.x, r.w);
        }
        if node.style.scroll_y {
            to.y = scroll_showing(to.y, area.h, r.y, r.h);
        }
        if node.style.scroll_x || node.style.scroll_y {
            to = within_scroll(to, kept.scroll_max);
            kept.scroll_to = to;
            r = r.offset(vec2(-to.x, -to.y));
        }
        r = r.offset(vec2(area.x, area.y));
    }
}

/// The nearest scroll position to `now` where `size` points at `at` are visible, or their start when there's no room.
pub(crate) fn scroll_showing(now: f32, room: f32, at: f32, size: f32) -> f32 {
    let first = at - REVEAL_SPACE;
    let last = at + size + REVEAL_SPACE - room;
    if now > first || last > first {
        first
    } else if now < last {
        last
    } else {
        now
    }
}

/// Farther than anything, as a place to scroll to: the end, and with a minus the start
pub const SCROLL_END: f32 = 1.0e18;

defaults! {
    /// Where a scroll area is, see [`Ui::scroll_of`].
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Scrolled {
        pub at: Vec2 = Vec2::DEFAULT,
        /// Where it's going
        pub to: Vec2 = Vec2::DEFAULT,
        /// The farthest it goes, 0 when everything fits
        pub max: Vec2 = Vec2::DEFAULT,
        /// Of the area itself
        pub size: Vec2 = Vec2::DEFAULT,
    }
}

defaults! {
    /// What lists, tables, tabs and scroll bars remember between frames beside their nodes, and what they read from the
    /// last layout.
    #[derive(Clone, Debug)]
    pub struct Rolls {
        pub(crate) scrolls: Vec<ScrollRead> = Vec::new(),
        pub(crate) rects: Vec<RectRead> = Vec::new(),
        pub(crate) rows: Vec<RowsRead> = Vec::new(),
        /// What happened in lists until the app asks, and what it wants from them
        pub(crate) notes: Vec<RowNote> = Vec::new(),
        /// The lists whose rows are being declared
        pub(crate) lists: Vec<OpenList> = Vec::new(),
        pub(crate) tables: Vec<OpenTable> = Vec::new(),
        pub(crate) sorts: Vec<TableSort> = Vec::new(),
        pub(crate) trees: Vec<OpenTree> = Vec::new(),
        pub(crate) choices: Vec<OpenChoice> = Vec::new(),
        pub(crate) choice_groups: Vec<OpenChoices> = Vec::new(),
        pub(crate) choice_items: Vec<u32> = Vec::new(),
        pub(crate) choice_note: ChoiceNote = ChoiceNote::DEFAULT,
        pub(crate) text_lists: Vec<TextList> = Vec::new(),
        pub(crate) text_rows: Vec<TextRow> = Vec::new(),
        pub(crate) row_texts: Vec<u64> = Vec::new(),
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScrollRead {
    pub(crate) id: u64,
    pub(crate) was: Scrolled,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RectRead {
    pub(crate) id: u64,
    pub(crate) outer: u64,
    pub(crate) was: Rect,
}

/// Where a list expects two of its rows, by node. `at` is the top of the first one, `need` how far down the last one has
/// to reach at least and `end` where it has to end, if that matters.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowsRead {
    pub(crate) first: u32,
    pub(crate) at: f32,
    pub(crate) last: u32,
    pub(crate) need: f32,
    pub(crate) end: f32,
}

impl Ui {
    /// Where the scroll area `id` is. When layout finds something else the app declares again, so what's made from it is
    /// right when it's seen. All zero when it isn't there yet.
    pub fn scroll_of(&mut self, id: u64) -> Scrolled {
        let was = self.scroll_now(id);
        self.rolls.scrolls.push(ScrollRead { id, was });
        was
    }

    /// The same without declaring again.
    pub(crate) fn scroll_now(&self, id: u64) -> Scrolled {
        let Some(&k) = self.index.get(&id) else { return Scrolled::DEFAULT };
        let kept = &self.kept[k as usize];
        Scrolled { at: kept.scroll, to: kept.scroll_to, max: kept.scroll_max, size: vec2(kept.laid.w, kept.laid.h) }
    }

    /// Scrolls the area `id` smoothly to `to`. Layout keeps it inside.
    pub fn set_scroll(&mut self, id: u64, to: Vec2) {
        let Some(&k) = self.index.get(&id) else { return };
        let kept = &mut self.kept[k as usize];
        kept.scroll_to = to;
        if kept.scroll != to {
            self.awake = true;
        }
    }

    /// The same at once.
    pub fn jump_scroll(&mut self, id: u64, to: Vec2) {
        let Some(&k) = self.index.get(&id) else { return };
        let kept = &mut self.kept[k as usize];
        let to = within_scroll(to, kept.scroll_max);
        kept.scroll = to;
        kept.scroll_to = to;
    }

    /// Where a node is in another one around it, from the last layout. Unlike [`Ui::rect_of`] scrolling both doesn't change
    /// it. When this layout comes out different the app declares again. Empty when one of them isn't there.
    pub fn rect_in(&mut self, id: u64, outer: u64) -> Rect {
        let was = self.rect_now(id, outer);
        self.rolls.rects.push(RectRead { id, outer, was });
        was
    }

    fn rect_now(&self, id: u64, outer: u64) -> Rect {
        let (Some(&a), Some(&b)) = (self.index.get(&id), self.index.get(&outer)) else { return Rect::DEFAULT };
        let to = self.kept[b as usize].laid;
        self.kept[a as usize].laid.offset(vec2(-to.x, -to.y))
    }
}

/// After layout: declares again when it isn't as widgets thought.
pub(crate) fn check_reads(ui: &mut Ui) {
    let off = ui.rolls.scrolls.iter().any(|r| {
        let is = ui.scroll_now(r.id);
        !close_to(is.at, r.was.at) || !close_to(is.max, r.was.max) || !close_to(is.size, r.was.size)
    }) || ui.rolls.rects.iter().any(|r| {
        let is = ui.rect_now(r.id, r.outer);
        !close_to(vec2(is.x, is.y), vec2(r.was.x, r.was.y)) || !close_to(vec2(is.w, is.h), vec2(r.was.w, r.was.h))
    }) || ui.rolls.rows.iter().any(|r| {
        let end = ui.nodes[r.last as usize].rect.bottom();
        // What isn't set compares as false
        (ui.nodes[r.first as usize].rect.y - r.at).abs() > 0.05 || end < r.need - 0.05 || (end - r.end).abs() > 0.05
    });
    ui.rolls.forget_reads();
    if !off {
        return;
    }
    if ui.passes < MOST_PASSES {
        ui.again = true;
    } else {
        ui.awake = true;
    }
}

impl Rolls {
    pub(crate) fn forget_reads(&mut self) {
        self.scrolls.clear();
        self.rects.clear();
        self.rows.clear();
    }

    pub(crate) fn forget_texts(&mut self) {
        self.text_lists.clear();
        self.text_rows.clear();
        self.row_texts.clear();
    }
}

fn close_to(a: Vec2, b: Vec2) -> bool {
    (a.x - b.x).abs() < 0.05 && (a.y - b.y).abs() < 0.05
}

/// Space around a node that has the keyboard before its area scrolls on, and what an arrow key scrolls
pub(crate) const KEY_SCROLL: f32 = 40.0;

/// Once the app has declared: a key nobody took scrolls the area around the focus, or the one under the pointer, or
/// the first there is.
pub(crate) fn scroll_by_keys(ui: &mut Ui) {
    for i in 0..ui.input.keys.len() {
        if let Event::KeyDown { key, mods, .. } = ui.input.keys[i]
            && let Some((n, to)) = scrolls_by(ui, key, mods)
        {
            ui.input.keys.remove(i);
            ui.set_scroll(ui.nodes[n as usize].id, to);
            // Lists make sense of [`SCROLL_END`] while they're declared
            ui.declare_again();
            break;
        }
    }
    if ui.again {
        ui.rolls.forget_reads();
    }
}

/// The area a key scrolls and where to.
fn scrolls_by(ui: &Ui, key: Key, mods: Mods) -> Option<(u32, Vec2)> {
    if mods.alt || mods.super_key || (mods.ctrl && !matches!(key, Key::Home | Key::End)) {
        return None;
    }
    let none = Vec2::DEFAULT;
    // In parts of the area, then in points
    let (page, by) = match key {
        Key::PageDown => (vec2(0.0, 0.9), none),
        Key::PageUp => (vec2(0.0, -0.9), none),
        Key::Space => (vec2(0.0, if mods.shift { -0.9 } else { 0.9 }), none),
        Key::Home => (none, vec2(0.0, -SCROLL_END)),
        Key::End => (none, vec2(0.0, SCROLL_END)),
        Key::Up => (none, vec2(0.0, -KEY_SCROLL)),
        Key::Down => (none, vec2(0.0, KEY_SCROLL)),
        Key::Left => (none, vec2(-KEY_SCROLL, 0.0)),
        Key::Right => (none, vec2(KEY_SCROLL, 0.0)),
        _ => return None,
    };
    let n = key_area(ui, page.add(by));
    if n == NIL {
        return None;
    }
    let kept = &ui.kept[ui.nodes[n as usize].kept as usize];
    let mut to = kept.scroll_to.add(by).add(vec2(page.x * kept.laid.w, page.y * kept.laid.h));
    if by.y.abs() < SCROLL_END {
        to = within_scroll(to, kept.scroll_max);
    }
    Some((n, to))
}

/// Around the focus, in it, under the pointer, or the first one.
fn key_area(ui: &Ui, way: Vec2) -> u32 {
    let focus = ui.find_node(ui.focus);
    if focus != NIL {
        let found = movable_around(ui, focus, way);
        return if found != NIL { found } else { movable_in(ui, focus, way) };
    }
    let hot = movable_around(ui, ui.find_node(ui.input.hot), way);
    if hot != NIL {
        return hot;
    }
    // Not [`modal_from`], as [`Ui::order`] still is that of the last tree
    if ui.nodes.iter().any(|n| n.style.modal) {
        return NIL;
    }
    movable_in(ui, 0, way)
}

fn movable_around(ui: &Ui, n: u32, way: Vec2) -> u32 {
    let mut at = n;
    while at != NIL {
        if key_moves(ui, at, way) {
            return at;
        }
        let node = &ui.nodes[at as usize];
        if node.style.starts_layer() {
            return NIL;
        }
        at = node.parent;
    }
    NIL
}

fn movable_in(ui: &Ui, n: u32, way: Vec2) -> u32 {
    if ui.nodes.is_empty() {
        return NIL;
    }
    (n..ui.end_of(n)).find(|&i| key_moves(ui, i, way)).unwrap_or(NIL)
}

fn key_moves(ui: &Ui, n: u32, way: Vec2) -> bool {
    let node = &ui.nodes[n as usize];
    let Kept { scroll_to: to, scroll_max: max, .. } = ui.kept[node.kept as usize];
    if way.x != 0.0 {
        node.style.scroll_x && can_scroll(to.x, max.x, way.x)
    } else {
        node.style.scroll_y && can_scroll(to.y, max.y, way.y)
    }
}

#[cfg(test)]
mod tests;
