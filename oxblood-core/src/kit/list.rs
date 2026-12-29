//! Lists of any length, which only declare the rows that can be seen:
//!
//! ```ignore
//! ui.list("files", app.files.len(), 28.0, Rows::DEFAULT.reorder(true), |ui, i| {
//!     if ui.pick(&mut app.picked, i, Pick::DEFAULT.many(true)) { .. }
//!     ui.text(&app.files[i].name, style());
//! });
//! if let Some(m) = ui.reordered("files") { m.apply(&mut app.files) }
//! if let Some(i) = ui.activated("files") { open(&app.files[i]) }
//! ```
//!
//! What happened is asked for by key, or by the row, because a call can't change a part of the app and also have a body
//! that uses the app.

use crate::*;

options! {
    /// How a list works, after its key, how many rows it has and how high they are.
    #[derive(Clone, Debug)]
    pub struct Rows {
        /// The number of row 0. When rows are added before the others make it less by as many, when some are dropped from
        /// the start make it more: then all others are known to be the same, and what's in view stays in view.
        pub first: i64 = 0,
        /// Rows are as high as what's in them, and the height given is only about how much that is
        pub vary: bool = false,
        /// Scrolled to the end, it stays there when rows are added
        pub stick_end: bool = false,
        /// Rows can be dragged to another place, or moved with Alt and arrow keys, see [`Ui::reordered`]
        pub reorder: bool = false,
        /// Every row. A column if this doesn't say something else, with what's in it in the middle when all are the same height.
        pub row: Style = Style::DEFAULT,
        /// The whole list
        pub style: Style = Style::DEFAULT,
    }
}

/// Something about a row until the one it's for takes it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowNote {
    pub(crate) list: u64,
    pub(crate) kind: RowNoteKind,
    pub(crate) a: usize,
    pub(crate) b: usize,
    pub(crate) frame: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowNoteKind {
    Show,
    Moved,
    Activated,
    Sorted,
    Closed,
}

/// What the keyboard does to the selection
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowKey {
    None,
    Go,
    Toggle,
    All,
}

/// A list while its rows are declared, for [`Ui::pick`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenList {
    pub(crate) node: u32,
    pub(crate) first: i64,
    pub(crate) count: usize,
    pub(crate) row: u32,
    /// Index in [`Ui::said`]
    pub(crate) said: u32,
    pub(crate) key: RowKey,
    pub(crate) mods: Mods,
    pub(crate) cursor: i64,
    pub(crate) picks: bool,
    pub(crate) single: bool,
    /// The focus should be seen on the row of the cursor
    pub(crate) lit: bool,
    /// Its text can be selected
    pub(crate) texts: bool,
}

impl OpenList {
    pub(crate) fn new(node: u32, first: i64, count: usize, cursor: i64, picks: bool, single: bool) -> Self {
        Self {
            node,
            first,
            count,
            row: NIL,
            said: 0,
            key: RowKey::None,
            mods: Mods::DEFAULT,
            cursor,
            picks,
            single,
            lit: false,
            texts: false,
        }
    }
}

defaults! {
    /// What kind of list, for what's made of one.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ListKind {
        /// Whose notes these are, 0 for the list itself
        pub(crate) told: u64 = 0,
        pub(crate) role: Role = Role::List,
        pub(crate) row_role: Role = Role::ListItem,
    }
}

impl Ui {
    /// `count` rows that are `h` high, see [`Rows`] for more. In the body the row is the open node.
    ///
    /// A list without a height is as high as its rows, but never higher than the window, so that it never declares all of
    /// many. Then it scrolls by itself, also in a page that scrolls. Give those that may get long an `h` in their style, or
    /// [`Len::Fill`] in something that has a height.
    pub fn list(&mut self, key: &str, count: usize, h: f32, how: Rows, mut body: impl FnMut(&mut Ui, usize)) {
        self.rows_of(key, count, h, ListKind::DEFAULT, how, &mut body);
    }

    pub(crate) fn rows_of(
        &mut self,
        key: &str,
        count: usize,
        h: f32,
        kind: ListKind,
        mut how: Rows,
        body: &mut dyn FnMut(&mut Ui, usize),
    ) {
        let mut style = std::mem::take(&mut how.style);
        if style.key.is_empty() {
            style.key = key.into();
        }
        let stick = how.stick_end || style.stick_end;
        let pad = style.padding();
        let gap = style.gap;
        style.scroll_y = true;
        let mut area = take_area_style(&mut style);
        let base = Style { role: kind.role, max_h: self.size.y, ..Style::DEFAULT };
        let w = self.start(self.dress(base, style));
        let told = if kind.told == 0 { self.id() } else { kind.told };
        let mut place = *self.state(ListPlace::DEFAULT);
        let st = &mut place;
        let area_id = self.area_id();
        let l = ListShape {
            area: area_id,
            inner: id_nth(area_id ^ self.scope, Role::None.hash(), 0),
            first: how.first,
            count: count as i64,
            h,
            gap,
            above: pad.t,
            below: pad.b,
            vary: how.vary,
            stick,
            scope: self.scope,
        };
        if let Some(note) = self.take_note(told, RowNoteKind::Show) {
            st.show = l.first + note.a as i64;
        }
        let mut open = OpenList::new(w, l.first, count, st.cursor, st.picks, st.single);
        list_keys(self, st, &l, Items::new(l.first, l.count), told, how.reorder, &mut open);
        open.texts = list_texts(self, TextList { node: w, told, first: l.first, count: l.count, picks: st.picks });
        settle_drag(self, st, &l, told);

        let mut v = list_window(self, st, &l);
        if list_bars(self, st, &l, &v, area.scroll_x) {
            v = list_window(self, st, &l);
        }
        let held = held_at(self, st, &l);
        if st.drag != NO_ROW {
            st.to = row_under(self, st, &l, &v, held.y);
        }

        clear_padding(&mut area);
        area.stick_end = stick;
        self.start(area);
        self.start(Style {
            h: Len::Px(v.all),
            gap,
            pad_t: v.y,
            pad_l: pad.l,
            pad_r: pad.r,
            layout_motion: Motion::None,
            ..Style::DEFAULT
        });
        let base = row_base_style(self, kind.row_role, &l, st, how.row.flow).under(how.row);
        self.rolls.lists.push(open);
        let c = RowsNow { l, v, told, pad, held, reorder: how.reorder };
        // The dragged one always, or it would be let go
        if st.drag != NO_ROW && (st.drag < v.from || st.drag >= v.to) {
            list_row(self, st, &c, &base, st.drag, body);
        }
        let mut first_node = NIL;
        let mut last_node = NIL;
        let mut top_node = NIL;
        for n in v.from..v.to {
            let node = list_row(self, st, &c, &base, n, body);
            if first_node == NIL {
                first_node = node;
            }
            last_node = node;
            if n == st.row {
                top_node = node;
            }
        }
        if l.vary && top_node != NIL {
            let ends = v.to > l.last();
            self.rolls.rows.push(RowsRead {
                first: top_node,
                at: st.y,
                last: last_node,
                need: if ends || v.flat { UNSET } else { v.at + v.room },
                end: if ends { v.all - l.below } else { UNSET },
            });
        }
        self.shut();
        self.shut();
        end_items(self, st, l.inner, l.scope, count, how.reorder);
        self.scroll_of(l.area);
        *self.state(ListPlace::DEFAULT) = place;
        self.shut();
    }
}

/// Notes a list whose text can be selected, and says whether it can.
pub(crate) fn list_texts(ui: &mut Ui, l: TextList) -> bool {
    if !ui.in_selectable() {
        return false;
    }
    ui.rolls.text_lists.push(l);
    true
}

impl Ui {
    /// How many rows the list, table or tiles at `n` have, when it's only the window that keeps them from being as high as all
    /// of those, in something that scrolls too. For the lint.
    pub fn list_without_height(&self, n: u32) -> Option<u32> {
        let node = &self.nodes[n as usize];
        let limit = node.style.max_h;
        if !matches!(node.style.role, Role::List | Role::Table)
            || limit != self.size.y
            || node.rect.h < limit - 0.5
            || node.last == NIL
        {
            return None;
        }
        let area = &self.nodes[node.last as usize];
        if area.style.key != *AREA_KEY || self.kept[area.kept as usize].scroll_max.y <= 0.0 {
            return None;
        }
        let mut at = node;
        loop {
            if matches!(at.style.h, Len::Px(_)) || at.style.place != Place::Inline || at.parent == NIL {
                return None;
            }
            at = &self.nodes[at.parent as usize];
            if at.style.scroll_y {
                break;
            }
        }
        self.said.iter().find(|s| s.node > n && s.meaning.count > 0).map(|s| s.meaning.count)
    }
}

/// Once the rows are declared and the list is the open node again.
pub(crate) fn end_items(ui: &mut Ui, st: &mut ListPlace, inner: u64, scope: u64, count: usize, reorder: bool) {
    if let Some(done) = ui.rolls.lists.pop() {
        st.picks = done.picks;
        st.cursor = done.cursor;
        st.single = done.single;
    }
    let w = ui.here() as usize;
    if st.picks || reorder {
        ui.nodes[w].style.focusable = true;
        let active = if st.cursor == NO_ROW { 0 } else { row_id_of(inner, scope, st.cursor) };
        ui.describe(Meaning { active, count: short_count(count), ..Meaning::DEFAULT });
    }
    // Until there's a row to show it on
    if st.cursor == NO_ROW {
        let style = &mut ui.nodes[w].style;
        style.focus = ui.theme.ring_look().under(style.focus);
    }
}

/// The padding goes inside of what scrolls.
pub(crate) fn clear_padding(s: &mut Style) {
    s.pad = 0.0;
    s.pad_x = UNSET;
    s.pad_y = UNSET;
    s.pad_l = UNSET;
    s.pad_t = UNSET;
    s.pad_r = UNSET;
    s.pad_b = UNSET;
}

/// The same for all rows of a list in this frame.
#[derive(Clone, Copy, Debug)]
struct RowsNow {
    l: ListShape,
    v: ListView,
    told: u64,
    pad: Edges,
    held: Vec2,
    reorder: bool,
}

fn row_base_style(ui: &Ui, role: Role, l: &ListShape, st: &ListPlace, flow: Flow) -> Style {
    let t = &ui.theme;
    let mut s = Style {
        key: Str::from_static("row"),
        role,
        h: if l.vary { Len::Fit } else { Len::Px(l.h) },
        justify: if l.vary { Justify::Start } else { Justify::Center },
        layout_motion: t.layout_motion,
        ..Style::DEFAULT
    };
    if flow == Flow::Row {
        s.justify = Justify::Start;
        s.align = Align::Center;
    }
    if st.picks {
        s.hover = look().bg(t.text.alpha(0.06));
    }
    s
}

pub(crate) fn short_count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl Theme {
    /// The background of something selected. Text can be read on it in every color the theme has for text.
    pub fn picked(self) -> Color {
        self.accent.alpha(if self.is_dark() { 0.24 } else { 0.09 })
    }
}

/// Declares row `n` and returns its node, or that of the gap it left when it's dragged.
fn list_row(
    ui: &mut Ui,
    st: &mut ListPlace,
    c: &RowsNow,
    base: &Style,
    n: i64,
    body: &mut dyn FnMut(&mut Ui, usize),
) -> u32 {
    let l = &c.l;
    let mut style = base.clone();
    let mut place = NIL;
    if n == st.drag {
        if n >= c.v.from && n < c.v.to {
            place = ui.start(crate::style().h(st.lift.y));
            ui.shut();
        }
        lift_up(ui, &mut style);
        style.left = c.pad.l;
        style.right = c.pad.r;
        style.top = c.held.y;
        style.h = Len::Px(st.lift.y);
    } else if st.drag != NO_ROW {
        // The others make room
        let by = st.lift.y + l.gap;
        if n > st.drag && n <= st.to {
            style.y = -by;
        } else if n < st.drag && n >= st.to {
            style.y = by;
        }
    }
    let now = ItemNow { n, i: (n - l.first) as usize, count: l.count as usize, told: c.told, reorder: c.reorder };
    let (node, dropped) = list_item(ui, st, now, style, body);
    if dropped {
        drop_row(ui, st, c);
    }
    if place != NIL { place } else { node }
}

/// A row or tile by number and index.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ItemNow {
    pub(crate) n: i64,
    pub(crate) i: usize,
    pub(crate) count: usize,
    pub(crate) told: u64,
    pub(crate) reorder: bool,
}

/// Declares a row or tile with what can happen to it. Says its node, and whether it was let go after dragging.
pub(crate) fn list_item(
    ui: &mut Ui,
    st: &mut ListPlace,
    c: ItemNow,
    style: Style,
    body: &mut dyn FnMut(&mut Ui, usize),
) -> (u32, bool) {
    let around = ui.scope;
    ui.scope = id_nth(around, 0x11, row_bits(c.n));
    let node = ui.start(style);
    land(ui, st, c.n);
    let said = ui.said.len() as u32;
    let meaning = Meaning { pos: short_count(c.i + 1), count: short_count(c.count), ..Meaning::DEFAULT };
    ui.said.push(Said { node, meaning });
    let at = ui.rolls.lists.len() - 1;
    let list = &mut ui.rolls.lists[at];
    list.row = node;
    list.said = said;
    if list.texts {
        ui.rolls.text_rows.push(TextRow { node, list: list.node, row: c.n });
    }
    body(ui, c.i);
    let s = ui.signals();
    if s.double_clicked && ui.rolls.lists[at].picks {
        ui.note(c.told, RowNoteKind::Activated, c.i, 0);
        ui.declare_again();
    }
    if ui.rolls.lists[at].lit && ui.rolls.lists[at].cursor == c.n {
        let style = &mut ui.nodes[node as usize].style;
        style.border = 2.0;
        style.border_color = ui.theme.ring;
    }
    let dropped = c.reorder && take_item(ui, st, c.n);
    ui.shut();
    ui.scope = around;
    (node, dropped)
}

/// What's dragged is out of the flow, over the others.
pub(crate) fn lift_up(ui: &Ui, style: &mut Style) {
    style.place = Place::Absolute;
    style.z = 1;
    style.layout_motion = Motion::None;
    lifted_look(&ui.theme, style);
    style.hover = Look::DEFAULT;
    style.cursor = Cursor::Grabbing;
}

fn lifted_look(t: &Theme, style: &mut Style) {
    style.shadow = Shadow { color: BLACK.alpha(0.35), y: 4.0, blur: 16.0, ..Shadow::DEFAULT };
    if style.bg.a == 0.0 {
        style.bg = t.raised;
    }
    if style.radius == 0.0 {
        style.radius = t.radius * 0.5;
    }
}

// Bars

/// The bars of a list. True when one was moved, so the rows have to be found again.
pub(crate) fn list_bars(ui: &mut Ui, st: &mut ListPlace, l: &ListShape, v: &ListView, x: bool) -> bool {
    let s = ui.scroll_now(l.area);
    let mut moved = false;
    let both = x && s.max.x > 0.0;
    if s.max.y > 0.0 && l.count > 0 {
        // In rows rather than points, so it stands still while heights are learned
        let count = l.count as f64;
        let room = f64::from(v.room);
        let all = count * f64::from(l.step(st));
        let hidden = (all - room).max(0.001);
        let part = if v.at >= s.max.y {
            1.0
        } else if v.at <= 0.0 {
            0.0
        } else {
            v.passed / (count - v.shown).max(0.001)
        };
        let b = BarView { at: part * hidden, room, all: hidden + room };
        match scroll_bar(ui, false, b, s.size.y, both, l.area) {
            BarMove::To(at) => {
                list_jump(ui, st, l, v, at / hidden);
                moved = true;
            }
            BarMove::By(by) => ui.set_scroll(l.area, vec2(s.to.x, (s.to.y + by).clamp(0.0, s.max.y))),
            BarMove::Stay => {}
        }
    }
    if both {
        bar_across(ui, l.area, s, s.max.y > 0.0);
    }
    moved
}

// Notes, between a list and what asks about it

impl Ui {
    /// Leaves a note for whoever asks, now or in the next pass.
    pub(crate) fn note(&mut self, list: u64, kind: RowNoteKind, a: usize, b: usize) {
        let frame = self.frame;
        self.rolls.notes.retain(|n| frame - n.frame <= 2 && !(n.list == list && n.kind == kind));
        self.rolls.notes.push(RowNote { list, kind, a, b, frame });
    }

    pub(crate) fn take_note(&mut self, list: u64, kind: RowNoteKind) -> Option<RowNote> {
        let frame = self.frame;
        let i = self.rolls.notes.iter().position(|n| n.list == list && n.kind == kind && frame - n.frame <= 2)?;
        Some(self.rolls.notes.remove(i))
    }

    /// Brings a row of a list, table or grid of tiles into view, by its index. Call it beside the list, in the same node.
    pub fn show_row(&mut self, key: &str, i: usize) {
        self.note(self.id_inside(key), RowNoteKind::Show, i, 0);
        self.declare_again();
    }

    /// A row, tile or tab was dragged somewhere else. The app moves it, see [`Moved::apply`].
    pub fn reordered(&mut self, key: &str) -> Option<Moved> {
        let n = self.take_note(self.id_inside(key), RowNoteKind::Moved)?;
        self.declare_again();
        Some(Moved { from: n.a, to: n.b })
    }

    /// A row was pressed twice, or Enter was pressed on it. Its rows have to use [`Ui::pick`].
    pub fn activated(&mut self, key: &str) -> Option<usize> {
        let n = self.take_note(self.id_inside(key), RowNoteKind::Activated)?;
        self.declare_again();
        Some(n.a)
    }
}

// Selecting

options! {
    /// How rows are selected.
    #[derive(Clone, Copy, Debug)]
    pub struct Pick {
        /// More than one, with Ctrl and Shift
        pub many: bool = false,
    }
}

/// What the user wants selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickAct {
    None,
    Only(usize),
    Toggle(usize),
    Extend(usize, bool),
    All,
}

impl Ui {
    /// Lets row `i` be selected, in the body of a list or table. True when the user changed the selection.
    pub fn pick(&mut self, picked: &mut Picked, i: usize, how: Pick) -> bool {
        let before = picked.has(i);
        let act = pick_act(self, i, before, how.many);
        match act {
            PickAct::Only(n) => picked.only(n),
            PickAct::Toggle(n) if how.many => picked.toggle(n),
            PickAct::Toggle(n) => picked.only(n),
            PickAct::Extend(n, keep) => {
                // The row Shift selects from may be gone
                if let Some(list) = self.rolls.lists.last() {
                    picked.anchor = picked.anchor.min(list.count - 1);
                }
                picked.extend(n, keep);
            }
            PickAct::All => {
                if let Some(list) = self.rolls.lists.last() {
                    picked.all(list.count);
                }
            }
            PickAct::None => {}
        }
        mark_picked(self, picked.has(i));
        self.used(act != PickAct::None)
    }

    /// The same for one row that's always selected: `ui.pick_one(&mut app.current, i)`.
    pub fn pick_one(&mut self, current: &mut usize, i: usize) -> bool {
        let was = *current;
        if let PickAct::Only(n) | PickAct::Toggle(n) = pick_act(self, i, was == i, false) {
            *current = n;
        }
        mark_picked(self, *current == i);
        self.used(*current != was)
    }
}

/// What pressing row `i`, or a key, does.
fn pick_act(ui: &mut Ui, i: usize, has: bool, many: bool) -> PickAct {
    let Some(list) = ui.rolls.lists.last_mut() else { return PickAct::None };
    let o = *list;
    list.picks = true;
    let row = &mut ui.nodes[o.row as usize];
    row.asks |= ASK_PRESS;
    let s = ui.input.signals.get(&row.id).copied().unwrap_or_default();
    let mods = ui.input.mods;
    if s.press_started || (s.right_clicked && !has) {
        list.cursor = o.first + i as i64;
        list.single = has && !mods.shift && !mods.ctrl && s.press_started;
        if many && mods.shift {
            return PickAct::Extend(i, mods.ctrl);
        }
        if many && mods.ctrl {
            return PickAct::Toggle(i);
        }
        // One of several stays selected with them until the button is up: they may be dragged together
        return if has { PickAct::None } else { PickAct::Only(i) };
    }
    if s.clicked && has && many && o.single {
        return PickAct::Only(i);
    }
    if o.key == RowKey::None {
        return PickAct::None;
    }
    // The row the key is about may not be declared, so the first one asked does it
    list.key = RowKey::None;
    let to = (o.cursor - o.first) as usize;
    match o.key {
        RowKey::All if many => PickAct::All,
        RowKey::Toggle if many && o.mods.ctrl => PickAct::Toggle(to),
        RowKey::Go if many && o.mods.shift => PickAct::Extend(to, o.mods.ctrl),
        RowKey::Go if many && o.mods.ctrl => PickAct::None,
        RowKey::Toggle | RowKey::Go => PickAct::Only(to),
        RowKey::All | RowKey::None => PickAct::None,
    }
}

fn mark_picked(ui: &mut Ui, on: bool) {
    if !on {
        return;
    }
    let Some(&o) = ui.rolls.lists.last() else { return };
    let bg = ui.theme.picked();
    let style = &mut ui.nodes[o.row as usize].style;
    style.bg = bg;
    style.hover.bg = bg;
    ui.said[o.said as usize].meaning.selected = true;
}

// Keys

impl Ui {
    /// Takes the first key that `wants` something from it, when the open node has the focus.
    pub(crate) fn take_key(&mut self, wants: impl FnMut(Key, Mods) -> bool) -> Option<(Key, Mods)> {
        self.take_key_of(self.id(), wants)
    }

    /// The same for the node `id`, which may come later.
    pub(crate) fn take_key_of(&mut self, id: u64, mut wants: impl FnMut(Key, Mods) -> bool) -> Option<(Key, Mods)> {
        if self.focus != id {
            return None;
        }
        let (i, got) = self.input.keys.iter().enumerate().find_map(|(i, e)| match *e {
            Event::KeyDown { key, mods, .. } if wants(key, mods) => Some((i, (key, mods))),
            _ => None,
        })?;
        self.input.keys.remove(i);
        self.used(true);
        Some(got)
    }
}

fn is_list_key(key: Key, mods: Mods, picks: bool, reorder: bool, beside: bool) -> bool {
    if mods.super_key {
        return false;
    }
    if matches!(key, Key::Left | Key::Right) {
        return beside && (picks || reorder) && (reorder || !mods.alt);
    }
    if mods.alt {
        return reorder && matches!(key, Key::Up | Key::Down);
    }
    match key {
        Key::Escape => reorder,
        Key::A => picks && mods.ctrl,
        Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown => picks || reorder,
        Key::Enter | Key::Space => picks,
        _ => false,
    }
}

/// What the cursor moves through: rows, or tiles with several in a row.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Items {
    pub(crate) first: i64,
    pub(crate) count: i64,
    pub(crate) cols: i64,
}

impl Items {
    pub(crate) fn new(first: i64, count: i64) -> Self {
        Self { first, count, cols: 1 }
    }
}

/// Moves the cursor, and tells [`Ui::pick`] what to do about it.
pub(crate) fn list_keys(
    ui: &mut Ui,
    st: &mut ListPlace,
    l: &ListShape,
    a: Items,
    told: u64,
    reorder: bool,
    open: &mut OpenList,
) {
    if ui.rolls.lists.len() > 1000 {
        ui.rolls.lists.clear();
    }
    let last = a.first + a.count - 1;
    if st.cursor != NO_ROW {
        st.cursor = if a.count > 0 { clamp_row(st.cursor, a.first, last) } else { NO_ROW };
    }
    open.cursor = st.cursor;
    // What's dragged may be gone, or not be for dragging any more
    if st.drag != NO_ROW && (!reorder || st.drag < a.first || st.drag > last || is_disabled(ui, ui.here())) {
        st.drag = NO_ROW;
    }
    let dragging = st.drag != NO_ROW;
    let picks = st.picks;
    let got =
        ui.take_key(|key, mods| is_list_key(key, mods, picks, reorder, a.cols > 1) && (key != Key::Escape || dragging));
    if picks || reorder {
        ui.input.read_focus = true;
        open.lit = ui.focus == ui.id() && ui.focus_shown;
    }
    let Some((key, mods)) = got else { return };
    if key == Key::Escape {
        // It goes back by itself
        st.drag = NO_ROW;
        return;
    }
    if a.count == 0 {
        return;
    }
    let here =
        if st.cursor == NO_ROW { clamp_row(a.first + (st.row - l.first) * a.cols, a.first, last) } else { st.cursor };
    open.mods = mods;
    if key == Key::Enter {
        ui.note(told, RowNoteKind::Activated, (here - a.first) as usize, 0);
        return;
    }
    if key == Key::A {
        open.key = RowKey::All;
        return;
    }
    let page = ((ui.scroll_now(l.area).size.y / l.step(st).max(1.0)) as i64 - 1).max(1) * a.cols;
    // The first key only shows where the cursor is
    let one = i64::from(st.cursor != NO_ROW);
    let mut to = match key {
        Key::Up => here - one * a.cols,
        Key::Down => here + one * a.cols,
        Key::Left => here - one,
        Key::Right => here + one,
        Key::PageUp => here - page,
        Key::PageDown => here + page,
        Key::Home => a.first,
        Key::End => last,
        _ => here,
    };
    // Up and down don't leave the column
    if a.cols > 1 && matches!(key, Key::Up | Key::Down) && (to < a.first || to > last) {
        to = here;
    }
    to = clamp_row(to, a.first, last);
    if mods.alt && to != here {
        ui.note(told, RowNoteKind::Moved, (here - a.first) as usize, (to - a.first) as usize);
        st.landing = to;
        st.passing = here;
        st.landing_from = Vec2::DEFAULT;
        if a.cols == 1 {
            st.landing_from.y = if to > here { -l.step(st) } else { l.step(st) };
        }
        st.passing_from = st.landing_from.scale(-1.0);
        st.landed = 0;
    } else {
        open.key = if key == Key::Space { RowKey::Toggle } else { RowKey::Go };
    }
    st.cursor = to;
    st.show = l.first + (to - a.first) / a.cols;
    open.cursor = to;
}

// Dragging rows

/// How near to an edge the pointer scrolls while dragging, and points per second for each point nearer
pub(crate) const DRAG_EDGE: f32 = 32.0;
pub(crate) const DRAG_EDGE_SPEED: f32 = 20.0;

/// Before the rows are found: scrolls while something is dragged to an edge, and ends what moving it left behind.
pub(crate) fn settle_drag(ui: &mut Ui, st: &mut ListPlace, l: &ListShape, told: u64) {
    if st.landing != NO_ROW {
        let tick = ui.motions.tick;
        if st.landed == 0 {
            st.landed = tick;
            // The app didn't take the note, so nothing has moved
            let frame = ui.frame;
            if ui.rolls.notes.iter().any(|n| n.list == told && n.kind == RowNoteKind::Moved && frame - n.frame <= 2) {
                st.landing = NO_ROW;
            }
        } else if st.landed != tick {
            st.landing = NO_ROW;
        }
        if st.landing == NO_ROW {
            st.passing = NO_ROW;
        }
    }
    if st.drag == NO_ROW {
        return;
    }
    // Not [`SCROLL_END`], the pointer is somewhere in view
    let Some(&k) = ui.index.get(&l.area) else { return };
    let kept = &mut ui.kept[k as usize];
    let r = kept.shown;
    let by = beyond_edge(ui.input.pointer.y, r.y, r.bottom(), r.h);
    let max = kept.scroll_max.y;
    let to = (kept.scroll.y + by.clamp(-DRAG_EDGE, DRAG_EDGE) * DRAG_EDGE_SPEED * ui.dt).clamp(0.0, max);
    if by == 0.0 || (by < 0.0 && kept.scroll.y <= 0.0) || (by > 0.0 && kept.scroll.y >= max) {
        return;
    }
    kept.scroll.y = to;
    kept.scroll_to.y = to;
    ui.awake = true;
}

/// How far the pointer at `at` is into the edges where dragging scrolls something `size` long, less than 0 at the start.
pub(crate) fn beyond_edge(at: f32, start: f32, end: f32, size: f32) -> f32 {
    let edge = DRAG_EDGE.min(size * 0.25);
    if at < start + edge {
        at - start - edge
    } else if at > end - edge {
        at - end + edge
    } else {
        0.0
    }
}

/// Where the top left of what's dragged is in the content.
pub(crate) fn held_at(ui: &Ui, st: &ListPlace, l: &ListShape) -> Vec2 {
    if st.drag == NO_ROW {
        return Vec2::DEFAULT;
    }
    let Some(&k) = ui.index.get(&l.area) else { return Vec2::DEFAULT };
    let kept = &ui.kept[k as usize];
    ui.input.pointer.sub(vec2(kept.shown.x, kept.shown.y)).add(kept.scroll).sub(st.grab)
}

/// The place for a row that's dragged with its top at `y`.
fn row_under(ui: &Ui, st: &ListPlace, l: &ListShape, v: &ListView, y: f32) -> i64 {
    let mut to = clamp_row(st.drag, v.from, v.to - 1);
    let mut at = v.y;
    for n in v.from..v.to {
        let s = row_step(ui, l, st, n);
        // Its edge has to pass the other's middle
        let half = at + (s - l.gap) * 0.5;
        if n < st.drag && y < half && n < to {
            to = n;
        }
        if n > st.drag && y + st.lift.y > half && n > to {
            to = n;
        }
        at += s;
    }
    to
}

/// Lets the open row or tile `n` be dragged. True when it was let go after that.
fn take_item(ui: &mut Ui, st: &mut ListPlace, n: i64) -> bool {
    let starts = ui.drag_started();
    ui.drag();
    let ends = ui.drag_ended();
    if starts {
        let kept = &ui.kept[ui.nodes[ui.here() as usize].kept as usize];
        st.drag = n;
        st.to = n;
        st.lift = vec2(kept.laid.w, kept.laid.h);
        st.grab = ui.input.press_at.sub(vec2(kept.shown.x, kept.shown.y));
        if let Some(list) = ui.rolls.lists.last_mut() {
            list.cursor = n;
        }
    }
    ends && st.drag == n
}

/// Tells the app where a row went, and has it come from where it was let go.
fn drop_row(ui: &mut Ui, st: &mut ListPlace, c: &RowsNow) {
    let from = st.drag;
    st.drag = NO_ROW;
    // Back in the flow it goes home by itself
    if st.to == from {
        return;
    }
    let mut slot = walk_to_row(ui, &c.l, st, RowAt { n: st.row, y: st.y }, st.to).y;
    if st.to > from {
        slot += row_step(ui, &c.l, st, st.to) - st.lift.y - c.l.gap;
    }
    let_land(ui, st, c.told, c.l.first, from, vec2(0.0, c.held.y - slot));
}

pub(crate) fn let_land(ui: &mut Ui, st: &mut ListPlace, told: u64, first: i64, from: i64, off: Vec2) {
    st.landing = st.to;
    st.landing_from = off;
    st.passing = NO_ROW;
    st.landed = 0;
    ui.note(told, RowNoteKind::Moved, (from - first) as usize, (st.to - first) as usize);
    if let Some(list) = ui.rolls.lists.last_mut() {
        list.cursor = st.to;
    }
}

/// In the frame after something moved: rows have other content now, so they are where they belong at once, and only the
/// one that moved comes from where it was let go.
fn land(ui: &mut Ui, st: &ListPlace, n: i64) {
    if st.landing == NO_ROW {
        return;
    }
    ui.snap();
    // The looks are those of other content too. What was dragged starts out lifted.
    let node = ui.here() as usize;
    let style = &mut ui.nodes[node].style;
    style.motion = Motion::None;
    let off = if n == st.landing {
        lifted_look(&ui.theme, style);
        st.landing_from
    } else if n == st.passing {
        st.passing_from
    } else {
        return;
    };
    ui.drive_node_with(Grip::MoveX, off.x, 0.0);
    ui.drive_node_with(Grip::MoveY, off.y, 0.0);
}

#[cfg(test)]
mod much_tests;
#[cfg(test)]
mod tests;
