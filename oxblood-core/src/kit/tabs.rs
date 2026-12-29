//! Tabs, and the pages they switch between:
//!
//! ```ignore
//! ui.tabs("docs", &mut app.tab, &app.names, TabsLook::DEFAULT.closable(true).reorder(true));
//! if let Some(i) = ui.closed("docs", &mut app.tab) { app.names.remove(i); }
//! if let Some(m) = ui.reordered("docs") { m.apply(&mut app.names); app.tab = m.follow(app.tab); }
//! ui.pages("pages", app.tab, app.names.len(), PagesLook::DEFAULT.keep(true), |ui, i| ..);
//! ```
//!
//! With more than a text in them, here a picture above its name:
//! ```ignore
//! let look = TabsLook::DEFAULT.tab(style().flow(Flow::Column).gap(4.0));
//! let chosen = ui.tabs_of("rooms", app.room, app.rooms.len(), look, |ui, i, on| {
//!     ui.image(app.rooms[i].picture, style().w(64.0).h(40.0));
//!     ui.text(&app.rooms[i].name, style());
//! });
//! if let Some(i) = chosen { app.room = i }
//! ```
//!
//! `style().flow(Flow::Column)` as `style` stacks them, with Up and Down for keys. `gap` and `pad` of the style are inside of what
//! scrolls and cuts off, so with a `pad_t` the chosen one can stand out of the row: `ui.row(style().y(if on { -4.0 } else { 0.0 }), ..)`.
//!
//! Tabs only tell that one should close or move, the app does it.

use crate::*;

options! {
    /// How tabs work, after their labels.
    #[derive(Clone, Debug)]
    pub struct TabsLook {
        /// Something for each that never changes, for tabs whose labels do or that have the same one
        pub ids: Vec<u64> = Vec::new(),
        /// With a cross, also closed by Delete, see [`Ui::closed`]
        pub closable: bool = false,
        /// Can be dragged to another place, or moved with Ctrl, Shift and arrow keys, see [`Ui::reordered`]
        pub reorder: bool = false,
        /// Share all the width equally instead of being as wide as their labels
        pub fill: bool = false,
        /// What each is called, for tabs without a text in them
        pub names: Vec<String> = Vec::new(),
        /// No line, marker or color under the pointer, for tabs that show by themselves which one is chosen
        pub bare: bool = false,
        /// Of what slides to the chosen tab. Across the tabs it's 2 thick or as `h` says (`w` for stacked ones), with [`Len::Fill`]
        /// as big as the tab, behind it with `z(-1)`. `pad_x` (`pad_y`) is how far its ends stay away from those of the tab.
        pub marker: Style = Style::DEFAULT,
        /// Of each tab
        pub tab: Style = Style::DEFAULT,
        /// Of all of it, with the `label` for what they're about
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    /// What tabs remember.
    #[derive(Clone, Copy, Debug)]
    struct TabsPlace {
        known: bool = false,
        /// The one that was in view for being chosen
        shown: u64 = 0,
        /// Id of what's dragged, where on it the pointer is, and how long it is
        drag: u64 = 0,
        grab: f32 = 0.0,
        wide: f32 = 0.0,
    }
}

/// How far the ends of tabs that don't fit fade out
const TABS_FADE: f32 = 24.0;

impl Ui {
    /// Chooses one of `labels`. True when the user did. When there's no room for all they scroll, also with the wheel.
    pub fn tabs(&mut self, key: &str, current: &mut usize, labels: &[impl AsRef<str>], how: TabsLook) -> bool {
        let label = |i: usize| labels[i].as_ref();
        let marks = tab_marks(labels.len(), &label, &how.ids);
        self.tab_strip(key, current, Some(&label), &marks, how, &mut |ui, i, _| {
            ui.text(label(i), style().nowrap(true));
        })
    }

    /// `count` tabs with anything in them. `Some` with the one the user chose instead of `current`, so that the body can use
    /// and change the app too. It's called with the number of a tab and whether that's the chosen one. The text inside is its
    /// name, or the `label` of a picture. They need `ids` when they can move or close.
    pub fn tabs_of(
        &mut self,
        key: &str,
        current: usize,
        count: usize,
        how: TabsLook,
        mut body: impl FnMut(&mut Ui, usize, bool),
    ) -> Option<usize> {
        let mut now = current;
        let mark = |i: usize| how.ids.get(i).copied().unwrap_or_else(|| id_nth(0x18, 0x15, i as u64));
        let marks: Vec<u64> = (0..count).map(mark).collect();
        self.tab_strip(key, &mut now, None, &marks, how, &mut body).then_some(now)
    }

    /// Tabs known by `marks`, as high as controls when they have labels and as what's inside otherwise.
    fn tab_strip<'a>(
        &mut self,
        key: &str,
        current: &mut usize,
        label: Option<&dyn Fn(usize) -> &'a str>,
        marks: &[u64],
        mut how: TabsLook,
        body: &mut dyn FnMut(&mut Ui, usize, bool),
    ) -> bool {
        let mut style = std::mem::take(&mut how.style);
        let down = style.flow == Flow::Column;
        let flow = if down { Flow::Column } else { Flow::Row };
        style.flow = Flow::Default;
        if style.key.is_empty() {
            style.key = key.into();
        }
        // What's inside belongs to the row of tabs
        let pad = style.padding();
        let gap = style.gap;
        let name = if style.label.is_empty() { key.into() } else { std::mem::take(&mut style.label) };
        clear_padding(&mut style);
        style.gap = 0.0;
        let mut line = Style::DEFAULT;
        if !how.bare {
            line.borders =
                Some(if down { Edges { r: 1.0, ..Edges::DEFAULT } } else { Edges { b: 1.0, ..Edges::DEFAULT } });
            line.border_color = self.theme.line;
        }
        let tall = if matches!(style.h, Len::Fit) { Len::Fit } else { Len::Fill };
        self.start(self.dress(line, style));
        let strip = self.id();
        let area = self.area_id();
        let row = id_of(area ^ self.scope, b"tabs");
        let ids: Vec<u64> = marks.iter().map(|&m| id_of(row ^ id_nth(self.scope, 0x14, m), b"tab")).collect();
        let mut st = *self.state(TabsPlace::DEFAULT);
        let was = *current;
        tab_keys(self, strip, &ids, current, &how, down);

        let s = self.scroll_of(area);
        let size = along(s.size, down);
        self.start(Style {
            key: Str::from_static(AREA_KEY),
            flow,
            scroll_x: !down,
            scroll_y: down,
            w: Len::Fill,
            h: tall,
            fade_ends: TABS_FADE,
            ..Style::DEFAULT
        });
        if s.max.x > 0.0 && !down {
            wheel_sideways(self, area, s);
        }
        self.start(Style {
            key: Str::from_static("tabs"),
            label: name,
            role: Role::TabList,
            flow,
            gap,
            layout_motion: Motion::None,
            min_w: if how.fill && !down { size } else { UNSET },
            min_h: if how.fill && down { size } else { UNSET },
            pad_l: pad.l,
            pad_t: pad.t,
            pad_r: pad.r,
            pad_b: pad.b,
            ..Style::DEFAULT
        });
        let from = ids.iter().position(|&x| x == st.drag).unwrap_or(ids.len());
        if from == ids.len() {
            st.drag = 0;
        }
        let held = tab_held(self, &st, area, down);
        let mut to = from;
        let mut across = 0.0;
        if st.drag != 0 {
            to = tab_under(
                self,
                &ids,
                from,
                held,
                st.wide,
                TabRow { down, gap, start: if down { pad.t } else { pad.l } },
            );
            let r = self.kept_or_root(st.drag).laid;
            across = if down { r.w } else { r.h };
        }
        let room = if down { vec2(across, st.wide) } else { vec2(st.wide, across) };
        let room = Style { key: Str::from_static("room"), w: Len::Px(room.x), h: Len::Px(room.y), ..Style::DEFAULT };
        for (i, &id) in ids.iter().enumerate() {
            if st.drag != 0 && i == to && to < from {
                self.block(room.clone());
            }
            let lifted = st.drag == id;
            let one = OneTab {
                mark: marks[i],
                i,
                count: ids.len(),
                on: *current == i,
                way_in: *current == i || (i == 0 && *current >= ids.len()),
                lifted,
                put: if down { vec2(pad.l, held) } else { vec2(held, pad.t) },
                words: label.is_some(),
                down,
                strip,
            };
            let name = match label {
                Some(label) => label(i),
                None => how.names.get(i).map_or("", String::as_str),
            };
            let did = one_tab(self, name, one, &how, body);
            if did.chosen {
                *current = i;
                self.set_focus(id);
            }
            if did.lifted {
                let r = self.kept_or_root(id).shown;
                st.drag = id;
                st.grab = along(self.input.press_at, down) - along(vec2(r.x, r.y), down);
                st.wide = along(vec2(r.w, r.h), down);
            }
            if lifted && did.dropped {
                if to != i {
                    self.note(strip, RowNoteKind::Moved, i, to);
                }
                st.drag = 0;
            }
            if lifted && i == to || st.drag != 0 && i == to && to > from {
                self.block(room.clone());
            }
        }
        if *current < ids.len() && !how.bare {
            let mut r = self.rect_in(ids[*current], row);
            let held_now = st.drag == ids[*current];
            if held_now {
                if down {
                    r.y = held;
                } else {
                    r.x = held;
                }
            }
            if r.w > 0.0 {
                tab_marker(self, r, down, held_now, how.marker);
            }
        }
        self.shut();
        self.shut();
        if *current < ids.len() && st.shown != ids[*current] {
            let r = self.rect_in(ids[*current], row);
            if size > 0.0 && r.w > 0.0 {
                // Not by [`Ui::scroll_to`], that would scroll what's around the tabs too
                let start = along(vec2(r.x, r.y), down) - TABS_FADE;
                let mut x =
                    scroll_showing(along(s.to, down), size, start, along(vec2(r.w, r.h), down) + TABS_FADE * 2.0);
                if st.known {
                    x = x.clamp(0.0, along(s.max, down));
                }
                let to = if down { vec2(0.0, x) } else { vec2(x, 0.0) };
                if st.known {
                    self.set_scroll(area, to);
                } else {
                    self.jump_scroll(area, to);
                }
                st.shown = ids[*current];
                st.known = true;
            }
        }
        *self.state(TabsPlace::DEFAULT) = st;
        self.shut();
        if *current != was {
            self.declare_again();
        }
        *current != was
    }

    /// What's kept about `id`, or about the window when it's new.
    fn kept_or_root(&self, id: u64) -> &Kept {
        &self.kept[self.index.get(&id).map_or(0, |&k| k as usize)]
    }
}

/// What counts in the direction the tabs go.
fn along(v: Vec2, down: bool) -> f32 {
    if down { v.y } else { v.x }
}

/// Marks the tab at `r` in the row.
fn tab_marker(ui: &mut Ui, r: Rect, down: bool, held: bool, mut how: Style) {
    let t = &ui.theme;
    let pad = how.padding();
    let said = how.pad != 0.0 || is_set(if down { how.pad_y } else { how.pad_x });
    let thick = if down { how.w } else { how.h };
    let size = match thick {
        Len::Px(v) => v,
        Len::Fill if down => r.w,
        Len::Fill => r.h,
        _ => 2.0,
    };
    let fills = matches!(thick, Len::Fill);
    how.w = Len::Fit;
    how.h = Len::Fit;
    clear_padding(&mut how);
    let mut s = Style {
        key: Str::from_static("marker"),
        place: Place::Absolute,
        z: 2,
        radius: 1.0,
        bg: t.accent,
        ghost: true,
        layout_motion: if held { Motion::None } else { t.layout_motion },
        ..Style::DEFAULT
    };
    if down {
        let (near, far) = if said { (pad.t, pad.b) } else { (t.gap, t.gap) };
        s.top = r.y + near;
        s.h = Len::Px((r.h - near - far).max(4.0));
        s.w = Len::Px(size);
        if fills {
            s.left = r.x;
        } else {
            s.right = 0.0;
        }
    } else {
        let (near, far) = if said { (pad.l, pad.r) } else { (t.gap, t.gap) };
        s.left = r.x + near;
        s.w = Len::Px((r.w - near - far).max(4.0));
        s.h = Len::Px(size);
        if fills {
            s.top = r.y;
        } else {
            s.bottom = 0.0;
        }
    }
    ui.block(ui.dress(s, how));
}

impl Ui {
    /// The tab that should close. `current` becomes the one to show after the app has removed it.
    pub fn closed(&mut self, key: &str, current: &mut usize) -> Option<usize> {
        let note = self.take_note(self.id_inside(key), RowNoteKind::Closed)?;
        if note.a < *current || (note.a == *current && *current + 1 >= note.b && *current > 0) {
            *current -= 1;
        }
        Some(note.a)
    }
}

impl Moved {
    /// Where the item at `i` is after the move.
    pub fn follow(self, i: usize) -> usize {
        if i == self.from {
            self.to
        } else if i > self.from && i <= self.to {
            i - 1
        } else if i < self.from && i >= self.to {
            i + 1
        } else {
            i
        }
    }
}

/// One tab while it's declared.
#[derive(Clone, Copy, Debug)]
struct OneTab {
    mark: u64,
    i: usize,
    count: usize,
    on: bool,
    way_in: bool,
    lifted: bool,
    /// Where it is while it's lifted
    put: Vec2,
    /// Only a text, so as high as controls
    words: bool,
    down: bool,
    strip: u64,
}

/// How the tabs lie in their row.
#[derive(Clone, Copy, Debug)]
struct TabRow {
    down: bool,
    gap: f32,
    start: f32,
}

#[derive(Clone, Copy, Debug)]
struct TabDid {
    chosen: bool,
    lifted: bool,
    dropped: bool,
}

/// What each tab is known by: the app's id or its label, and its place too when another one has that already.
fn tab_marks<'a>(count: usize, label: &dyn Fn(usize) -> &'a str, own: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let mut mark = own.get(i).copied().unwrap_or_else(|| id_of(0x16, label(i).as_bytes()));
        if out.contains(&mark) {
            mark = id_nth(mark, 0x15, i as u64);
        }
        out.push(mark);
    }
    out
}

fn one_tab(ui: &mut Ui, label: &str, o: OneTab, how: &TabsLook, body: &mut dyn FnMut(&mut Ui, usize, bool)) -> TabDid {
    let t = &ui.theme;
    let scope = ui.scope;
    let h = t.height(ui.text_size(UNSET));
    let mut s = Style {
        key: Str::from_static("tab"),
        label: label.into(),
        role: Role::Tab,
        flow: Flow::Row,
        align: Align::Center,
        gap: t.gap * 0.75,
        justify: if o.down { Justify::Start } else { Justify::Center },
        w: if how.fill && !o.down { Len::Fill } else { Len::Fit },
        h: if how.fill && o.down { Len::Fill } else { Len::Fit },
        pad_x: t.gap * 1.5,
        weight: Weight::Medium,
        fg: if o.on { t.text } else { t.muted },
        hover: look().fg(t.text).bg(t.text.alpha(0.06)),
        press: look().bg(t.text.alpha(0.12)),
        bg: t.text.alpha(0.0),
        // Inside, what's around it cuts it off
        focus: look().border(2.0).border_color(t.ring),
        cursor: Cursor::Pointer,
        pressable: true,
        focusable: o.way_in,
        radius: t.radius * 0.5,
        layout_motion: t.layout_motion,
        enter: look().opacity(0.0),
        ..Style::DEFAULT
    };
    if how.closable {
        s.pad_r = t.gap * 0.75;
    }
    if o.words && !(how.fill && o.down) {
        s.h = Len::Px(h);
    } else {
        s.min_h = h;
    }
    if !o.words {
        s.pad_y = t.gap * 0.75;
    }
    if how.bare {
        s.hover = Look::DEFAULT;
        s.press = Look::DEFAULT;
    }
    ui.scope = id_nth(scope, 0x14, o.mark);
    s = ui.dress(s, how.tab.clone());
    // The strip finds it by these
    s.key = Str::from_static("tab");
    if o.lifted {
        lift_up(ui, &mut s);
        s.left = o.put.x;
        s.top = o.put.y;
        let was = ui.kept_or_root(id_of(ui.id() ^ ui.scope, b"tab")).laid;
        s.w = Len::Px(was.w);
        s.h = Len::Px(was.h);
    }
    ui.start(s);
    ui.describe(Meaning { selected: o.on, pos: short_count(o.i + 1), count: short_count(o.count), ..Meaning::DEFAULT });
    let mut chosen = !o.on && (ui.press_started() || ui.clicked());
    ui.press_at_once();
    body(ui, o.i, o.on);
    if how.closable {
        // Or the cross would be a part of its name
        let n = ui.here() as usize;
        if ui.nodes[n].style.label.is_empty() {
            ui.nodes[n].style.label = ui.text_inside(n).into();
        }
        if close_mark(ui) {
            ui.note(o.strip, RowNoteKind::Closed, o.i, o.count);
            ui.declare_again();
            chosen = false;
        }
    }
    let mut did = TabDid { chosen, lifted: false, dropped: false };
    if how.reorder {
        did.lifted = ui.drag_started();
        ui.drag();
        did.dropped = ui.drag_ended();
    }
    ui.shut();
    ui.scope = scope;
    did
}

/// The cross in a tab. True when it was pressed.
fn close_mark(ui: &mut Ui) -> bool {
    let (text, muted) = (ui.theme.text, ui.theme.muted);
    let side = (ui.text_size(UNSET) * 1.4).round();
    ui.start(Style {
        key: Str::from_static("x"),
        label: Str::from_static("×"),
        role: Role::Button,
        flow: Flow::Stack,
        align: Align::Center,
        justify: Justify::Center,
        w: Len::Px(side),
        h: Len::Px(side),
        radius: side * 0.5,
        pressable: true,
        keep_focus: true,
        cursor: Cursor::Pointer,
        bg: text.alpha(0.0),
        hover: look().bg(text.alpha(0.14)),
        press: look().bg(text.alpha(0.26)),
        ..Style::DEFAULT
    });
    let hit = ui.clicked();
    ui.press_at_once();
    ui.cross((side * 0.5).round(), muted);
    ui.shut();
    hit
}

/// Left and Right choose the one beside, Up and Down in stacked ones, Home and End the first and last. Only the chosen tab has the focus.
fn tab_keys(ui: &mut Ui, strip: u64, ids: &[u64], current: &mut usize, how: &TabsLook, down: bool) {
    if ids.is_empty() {
        return;
    }
    let (back, on) = if down { (Key::Up, Key::Down) } else { (Key::Left, Key::Right) };
    if *current >= ids.len() {
        // The first one lets the keyboard in, and these keys choose it
        let wants =
            |key, mods: Mods| mods.is_plain() && (key == back || key == on || matches!(key, Key::Home | Key::End));
        if ui.take_key_of(ids[0], wants).is_some() {
            *current = 0;
        }
        return;
    }
    let count = ids.len();
    let got = ui.take_key_of(ids[*current], |key, mods| {
        if mods.super_key || mods.alt {
            false
        } else if key == back || key == on {
            !mods.ctrl || (mods.shift && how.reorder)
        } else {
            !mods.ctrl && (matches!(key, Key::Home | Key::End) || (how.closable && key == Key::Delete))
        }
    });
    let Some((key, mods)) = got else { return };
    let now = *current;
    if key == Key::Delete {
        ui.note(strip, RowNoteKind::Closed, now, count);
        // The one that's shown after it
        if count > 1 {
            ui.set_focus(if now + 1 < count { ids[now + 1] } else { ids[now - 1] });
        }
        return;
    }
    let to = if key == back {
        now.saturating_sub(1)
    } else if key == on {
        (now + 1).min(count - 1)
    } else if key == Key::Home {
        0
    } else {
        count - 1
    };
    if to == now {
        return;
    }
    if mods.ctrl {
        ui.note(strip, RowNoteKind::Moved, now, to);
        return;
    }
    *current = to;
    ui.set_focus(ids[to]);
}

/// The wheel goes through tabs that don't fit, also when it's turned up and down.
fn wheel_sideways(ui: &mut Ui, area: u64, s: Scrolled) {
    let w = ui.wheel(WheelWays::DEFAULT);
    if w.delta.y == 0.0 {
        return;
    }
    let to = vec2((s.to.x + w.delta.y).clamp(0.0, s.max.x), 0.0);
    if w.phase == Phase::Notch {
        ui.set_scroll(area, to);
    } else {
        ui.jump_scroll(area, to);
    }
}

/// Where in the row the tab starts that's dragged. At an end of what's seen the others scroll.
fn tab_held(ui: &mut Ui, st: &TabsPlace, area: u64, down: bool) -> f32 {
    if st.drag == 0 {
        return 0.0;
    }
    let Some(&k) = ui.index.get(&area) else { return 0.0 };
    let kept = &mut ui.kept[k as usize];
    let r = kept.shown;
    let x = along(ui.input.pointer, down);
    let start = along(vec2(r.x, r.y), down);
    let end = start + along(vec2(r.w, r.h), down);
    let by = beyond_edge(x, start, end, end - start);
    let was = along(kept.scroll, down);
    let to = (was + by.clamp(-DRAG_EDGE, DRAG_EDGE) * DRAG_EDGE_SPEED * ui.dt).clamp(0.0, along(kept.scroll_max, down));
    if to != was {
        let there = if down { vec2(kept.scroll.x, to) } else { vec2(to, kept.scroll.y) };
        kept.scroll = there;
        kept.scroll_to = there;
        ui.awake = true;
    }
    x - start + to - st.grab
}

/// The place for the tab `from` that's dragged and starts at `x`: past the middle of those it goes by.
fn tab_under(ui: &Ui, ids: &[u64], from: usize, x: f32, wide: f32, row: TabRow) -> usize {
    let mut to = from;
    let mut at = row.start;
    for (i, id) in ids.iter().enumerate() {
        let w = if i == from {
            wide
        } else if let Some(&k) = ui.index.get(id) {
            let laid = ui.kept[k as usize].laid;
            along(vec2(laid.w, laid.h), row.down)
        } else {
            0.0
        };
        let half = at + w * 0.5;
        if i < from && x < half && i < to {
            to = i;
        }
        if i > from && x + wide > half {
            to = i;
        }
        at += w + row.gap;
    }
    to
}

// Pages

options! {
    /// How [`Ui::pages`] work.
    #[derive(Clone, Debug)]
    pub struct PagesLook {
        /// The same as the tabs have, for pages that belong to something that moves
        pub ids: Vec<u64> = Vec::new(),
        /// Pages that were shown once stay as they were, with their scrolling, text and focus. They go on being declared
        /// out of sight, so this is for a few pages that aren't long.
        pub keep: bool = false,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    struct PagePlace {
        since: u64 = 0,
    }
}

impl Ui {
    /// Shows page `current` of `count`. The body is called with the number of the page to declare.
    pub fn pages(
        &mut self,
        key: &str,
        current: usize,
        count: usize,
        how: PagesLook,
        mut body: impl FnMut(&mut Ui, usize),
    ) {
        self.pages_of(key, current, count, how, &mut body);
    }

    fn pages_of(
        &mut self,
        key: &str,
        current: usize,
        count: usize,
        how: PagesLook,
        body: &mut dyn FnMut(&mut Ui, usize),
    ) {
        let PagesLook { ids, keep, mut style } = how;
        if style.key.is_empty() {
            style.key = key.into();
        }
        let h = if matches!(style.h, Len::Fit) { Len::Fit } else { Len::Fill };
        let first = !self.index.contains_key(&self.id_inside(&style.key));
        self.start(self.dress(Style::DEFAULT, style));
        let around = self.scope;
        for i in 0..count {
            self.scope = id_nth(around, 0x17, ids.get(i).copied().unwrap_or(i as u64));
            let on = i == current;
            if !on && !(keep && self.index.contains_key(&self.id_inside("page"))) {
                continue;
            }
            let mut s = Style { key: Str::from_static("page"), role: Role::TabPanel, ..Style::DEFAULT };
            if on {
                s.h = h;
                if !first {
                    s.enter = look().opacity(0.0);
                }
            } else {
                // As big as it was, so nothing inside changes
                s.place = Place::Absolute;
                s.left = AWAY;
                s.right = -AWAY;
                s.top = 0.0;
                s.bottom = 0.0;
                s.disabled = true;
                s.opacity = 0.0;
            }
            self.start(s);
            let tick = self.motions.tick;
            let p = self.state(PagePlace::DEFAULT);
            if !on {
                p.since = 0;
            } else if p.since == 0 {
                p.since = tick;
            }
            if !on || p.since == tick {
                self.snap();
            }
            body(self, i);
            self.shut();
        }
        self.scope = around;
        self.shut();
    }
}

/// Out of every window
pub(crate) const AWAY: f32 = 100000.0;

#[cfg(test)]
mod tests;
