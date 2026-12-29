//! Selecting plain text with the pointer, in one text or through many, and copying it.
//!
//! `selectable` on a text lets it be selected by itself. On a container all text in it is one selection, from its start to
//! its end as declared. Text on something that's pressed, and in fields, has no part in it. There's one selection in a
//! window at a time. It goes away with a press anywhere else, except in menus and on what has `keep_focus`.
//!
//! ```ignore
//! ui.col(style().selectable(true), |ui| for p in &app.report { ui.text(p, style()) });
//! ```
//!
//! A list, table or grid of tiles always is a selection of its own, also in a selectable container. It's told by the
//! numbers of rows ([`Rows::first`] plus index), so it stays when rows leave the view, are added at the end or dropped from
//! the start. Rows that aren't declared have no text to copy, so the app gives it, see [`Ui::copy_rows`].

use crate::*;

defaults! {
    /// A place in a selectable text.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct PickSpot {
        /// Of a list, otherwise 0
        pub(crate) row: i64 = 0,
        /// The text, or 0 for the start or the end of all that's in the row
        pub(crate) id: u64 = 0,
        /// In bytes of the text. Without a text 0 is the start and [`ROW_END`] the end.
        pub(crate) at: usize = 0,
        /// What the text was, to notice when it's another one
        pub(crate) len: usize = 0,
        pub(crate) hash: u64 = 0,
    }
}

pub(crate) const ROW_END: usize = usize::MAX;

defaults! {
    /// The text of a list's row up to an end of the selection and after it, as it was when the row was last declared, and
    /// whether that end is at the start or the end of the row.
    #[derive(Clone, Debug)]
    pub(crate) struct SpotText {
        pub(crate) head: String = String::new(),
        pub(crate) tail: String = String::new(),
        pub(crate) at_start: bool = true,
        pub(crate) at_end: bool = true,
    }
}

defaults! {
    /// What's selected.
    #[derive(Clone, Debug)]
    pub(crate) struct TextPick {
        /// The text, container or list, 0 for none
        pub(crate) scope: u64 = 0,
        /// What a list is asked by, 0 for others, its rows, and whether the app gives their text
        pub(crate) list: u64 = 0,
        pub(crate) first: i64 = 0,
        pub(crate) count: i64 = 0,
        pub(crate) given: bool = false,
        /// Everything between these two. The first stays where it is while the pointer or Shift moves the other.
        pub(crate) anchor: PickSpot = PickSpot::DEFAULT,
        pub(crate) caret: PickSpot = PickSpot::DEFAULT,
        /// The caret comes first
        pub(crate) turned: bool = false,
        /// What was pressed: a place, a word or a line, up to byte `pivot_to` of the same text. The anchor is one of its ends.
        pub(crate) pivot: PickSpot = PickSpot::DEFAULT,
        pub(crate) pivot_to: usize = 0,
        pub(crate) clicks: u32 = 1,
        /// For so many frames the selection follows what moves under the pointer
        pub(crate) follows: u32 = 0,
        /// Every declared text that's selected, by node, for painting
        pub(crate) chosen: Vec<ChosenText> = Vec::new(),
        /// For the ends when their rows aren't declared any more
        pub(crate) anchor_text: SpotText = SpotText::DEFAULT,
        pub(crate) caret_text: SpotText = SpotText::DEFAULT,
        /// All of it when it's in one row
        pub(crate) in_row: String = String::new(),
        /// The frame in which it should be copied, 0 for no
        pub(crate) copy_at: u64 = 0,
    }
}

/// A part of a text. `past` when the selection goes on below it, which is seen as a selected line break.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChosenText {
    pub(crate) id: u64,
    pub(crate) node: u32,
    pub(crate) part: EditRange,
    pub(crate) past: bool,
}

impl ChosenText {
    pub(crate) fn new(id: u64, node: u32, part: EditRange) -> Self {
        Self { id, node, part, past: false }
    }
}

/// A text that can be selected, in the order they're declared.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PickText {
    pub(crate) node: u32,
    pub(crate) row: i64,
}

/// A list whose text can be selected, and its declared rows. Kept in [`Rolls`] until the next tree.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextList {
    pub(crate) node: u32,
    pub(crate) told: u64,
    pub(crate) first: i64,
    pub(crate) count: i64,
    pub(crate) picks: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TextRow {
    pub(crate) node: u32,
    pub(crate) list: u32,
    pub(crate) row: i64,
}

// What belongs together

/// Pressing it does something else, so its text can't be selected with what's around.
fn blocks_text(n: &Node) -> bool {
    n.style.pressable || (n.asks & (ASK_KEYS | ASK_ALL_KEYS)) != 0
}

impl Ui {
    /// The node that says that the text in the open one can be selected, for lists.
    pub(crate) fn in_selectable(&self) -> bool {
        for &n in self.open.iter().rev() {
            let node = &self.nodes[n as usize];
            if node.style.selectable {
                return true;
            }
            if blocks_text(node) || node.style.starts_layer() {
                return false;
            }
        }
        false
    }
}

fn text_list_at(ui: &Ui, n: u32) -> Option<TextList> {
    ui.rolls.text_lists.iter().find(|l| l.node == n).copied()
}

/// The text, container or list whose selection node `n` belongs to, or [`NIL`].
pub(crate) fn text_scope(ui: &Ui, n: u32) -> u32 {
    let mut found = NIL;
    for (at, node) in ui.outward(n) {
        if text_list_at(ui, at).is_some() {
            return at;
        }
        if node.style.selectable {
            found = at;
        }
        if blocks_text(node) || node.style.starts_layer() {
            break;
        }
    }
    found
}

fn has_text(n: &Node) -> bool {
    n.text_to > n.text_from
}

/// All texts of a selection that are declared.
fn texts_in(ui: &Ui, scope: u32) -> Vec<PickText> {
    if has_text(&ui.nodes[scope as usize]) {
        return vec![PickText { node: scope, row: 0 }];
    }
    let mut out = Vec::new();
    let end = ui.end_of(scope);
    let mut rows = ui.rolls.text_rows.iter().peekable();
    let mut row = 0;
    let mut i = scope + 1;
    while i < end {
        let node = &ui.nodes[i as usize];
        let own = blocks_text(node) || node.style.starts_layer() || text_list_at(ui, i).is_some();
        if own || ui.is_gone(i as usize) {
            i = ui.end_of(i);
            continue;
        }
        while rows.next_if(|r| r.node < i).is_some() {}
        if let Some(r) = rows.peek().filter(|r| r.node == i) {
            row = r.row;
        }
        if has_text(node) {
            out.push(PickText { node: i, row });
        }
        i += 1;
    }
    out
}

fn row_is_declared(ui: &Ui, scope: u32, row: i64) -> bool {
    ui.rolls.text_rows.iter().any(|r| r.list == scope && r.row == row)
}

/// Both are on the same height, so a line break between them would be wrong.
fn are_beside(ui: &Ui, a: u32, b: u32) -> bool {
    let p = ui.kept_at(a).laid;
    let q = ui.kept_at(b).laid;
    p.bottom().min(q.bottom()) - p.y.max(q.y) > p.h.min(q.h) * 0.5
}

fn in_cell(ui: &Ui, n: u32) -> bool {
    ui.outward(n)
        .map(|(_, node)| node.style.role)
        .find(|role| matches!(role, Role::Row | Role::Table | Role::Cell))
        .is_some_and(|role| role == Role::Cell)
}

// Places

fn same_spot(a: PickSpot, b: PickSpot) -> bool {
    a.row == b.row && a.id == b.id && a.at == b.at
}

/// Whether `a` comes before `b`. Two in the same row are only told apart while it's declared.
fn comes_before(ui: &Ui, a: PickSpot, b: PickSpot) -> bool {
    if a.row != b.row {
        return a.row < b.row;
    }
    if a.id == b.id {
        return a.at < b.at;
    }
    if a.id == 0 {
        return a.at == 0;
    }
    if b.id == 0 {
        return b.at != 0;
    }
    ui.find_node(a.id) < ui.find_node(b.id)
}

#[derive(Clone, Copy)]
enum PickEnd {
    Anchor,
    Caret,
    Pivot,
}

const PICK_ENDS: [PickEnd; 3] = [PickEnd::Anchor, PickEnd::Caret, PickEnd::Pivot];

impl TextPick {
    /// From the first to the last.
    fn ends(&self) -> (PickSpot, PickSpot) {
        if self.turned { (self.caret, self.anchor) } else { (self.anchor, self.caret) }
    }

    fn end_mut(&mut self, which: PickEnd) -> &mut PickSpot {
        match which {
            PickEnd::Anchor => &mut self.anchor,
            PickEnd::Caret => &mut self.caret,
            PickEnd::Pivot => &mut self.pivot,
        }
    }

    fn is_empty(&self) -> bool {
        self.scope == 0 || same_spot(self.anchor, self.caret)
    }
}

fn spot_in(ui: &Ui, t: PickText, at: usize) -> PickSpot {
    let text = ui.text_of(t.node as usize);
    PickSpot { row: t.row, id: ui.nodes[t.node as usize].id, at, len: text.len(), hash: hash_text(text.as_bytes(), 0) }
}

/// Which bytes of `t` are between two places, if it's there at all.
fn part_between(ui: &Ui, t: PickText, from: PickSpot, to: PickSpot) -> Option<EditRange> {
    if t.row < from.row || t.row > to.row {
        return None;
    }
    let node = &ui.nodes[t.node as usize];
    let len = (node.text_to - node.text_from) as usize;
    let mut part = EditRange { from: 0, to: len };
    if t.row == from.row {
        let n = ui.find_node(from.id);
        if (from.id == 0 && from.at != 0) || (from.id != 0 && t.node < n) {
            return None;
        }
        if t.node == n {
            part.from = from.at.min(len);
        }
    }
    if t.row == to.row {
        let n = ui.find_node(to.id);
        if (to.id == 0 && to.at == 0) || (to.id != 0 && t.node > n) {
            return None;
        }
        if t.node == n {
            part.to = to.at.min(len);
        }
    }
    Some(part)
}

/// The text between two places in one row, or in what isn't a list. Texts beside each other get a space between them,
/// cells of a table a tab, and those below each other a line break.
fn joined_text(ui: &Ui, texts: &[PickText], from: PickSpot, to: PickSpot, row: i64) -> String {
    let mut out = String::new();
    let mut last = NIL;
    for &t in texts.iter().filter(|t| t.row == row) {
        let Some(part) = part_between(ui, t, from, to) else { continue };
        if last != NIL {
            if !are_beside(ui, last, t.node) {
                out.push('\n');
            } else if in_cell(ui, t.node) {
                out.push('\t');
            } else if !out.ends_with(' ') {
                out.push(' ');
            }
        }
        out.push_str(&ui.text_of(t.node as usize)[part.from..part.to]);
        last = t.node;
    }
    out
}

impl Ui {
    /// The text the user has selected. Of a list it's only what's declared, use [`Ui::copy_selected`] to copy all of it.
    pub fn selected_text(&self) -> String {
        let pick = &self.input.pick;
        let scope = self.find_node(pick.scope);
        if scope == NIL || pick.is_empty() {
            return String::new();
        }
        let (from, to) = pick.ends();
        let texts = texts_in(self, scope);
        if pick.list == 0 {
            return joined_text(self, &texts, from, to, 0);
        }
        let mut out = String::new();
        let rows = self.rolls.text_rows.iter().filter(|r| r.list == scope && (from.row..=to.row).contains(&r.row));
        for (i, r) in rows.enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&joined_text(self, &texts, from, to, r.row));
        }
        out
    }

    /// Whether the user has selected text.
    pub fn has_selected_text(&self) -> bool {
        !self.input.pick.is_empty()
    }

    /// Which bytes of a node's text are selected, for painting. Empty for none. `to` is one more than there are when the
    /// selection goes on below.
    pub fn selected_in(&self, n: u32) -> EditRange {
        let chosen = &self.input.pick.chosen;
        match chosen.get(chosen.partition_point(|c| c.node < n)) {
            Some(c) if c.node == n && c.id == self.nodes[n as usize].id => {
                EditRange { from: c.part.from, to: c.part.to + usize::from(c.past) }
            }
            _ => EditRange::DEFAULT,
        }
    }
}

// The pointer

/// The text nearest to a point of the window: first by height, then to the side.
fn nearest_text(ui: &Ui, scope: u32, at: Vec2) -> Option<PickText> {
    let mut best = None;
    let mut best_y = f32::INFINITY;
    let mut best_x = f32::INFINITY;
    for t in texts_in(ui, scope) {
        let kept = ui.kept_at(t.node);
        if para_of(ui, t.node) == NIL || kept.visible.is_empty() {
            continue;
        }
        let p = ui.point_from(t.node, at);
        let y = (p.y - p.y.max(0.0).min(kept.shown.h)).abs();
        let x = (p.x - p.x.max(0.0).min(kept.shown.w)).abs();
        if y < best_y || (y == best_y && x < best_x) {
            best = Some(t);
            best_y = y;
            best_x = x;
        }
    }
    best
}

/// The place, word or line at a point, by how often it was pressed.
fn unit_under(ui: &Ui, n: u32, at: Vec2, clicks: u32) -> EditRange {
    let p = in_text(ui, n, at);
    let lines = &ui.texts.paras[para_of(ui, n) as usize];
    let mut e = Editor { multiline: true, ..Editor::DEFAULT };
    e.press(&lines.text, lines, lines.line_at(p.y), p.x, clicks, false);
    e.selection()
}

/// The left button went down on `hit`. False when there's no text to select.
pub(crate) fn press_selectable(ui: &mut Ui, hit: u32, at: Vec2, clicks: u32, mods: Mods) -> bool {
    let scope = text_scope(ui, hit);
    if scope == NIL {
        return false;
    }
    if para_of(ui, hit) == NIL {
        // Beside a text it starts there too, unless something in between wants the press
        let other = target_of(ui, hit, ASK_PRESS);
        if other != NIL && other != scope && is_inside(ui, other, scope) {
            return false;
        }
    }
    let Some(t) = nearest_text(ui, scope, at) else { return false };
    let id = ui.nodes[scope as usize].id;
    if mods.shift && ui.input.pick.scope == id {
        let pick = &mut ui.input.pick;
        pick.pivot = pick.anchor;
        pick.pivot_to = pick.anchor.at;
        pick.clicks = 1;
        ui.input.select_held = true;
        return drag_selection(ui, at);
    }
    let unit = unit_under(ui, t.node, at, clicks);
    let from = spot_in(ui, t, unit.from);
    ui.input.pick = TextPick {
        scope: id,
        list: text_list_at(ui, scope).map_or(0, |l| l.told),
        anchor: from,
        caret: PickSpot { at: unit.to, ..from },
        pivot: from,
        pivot_to: unit.to,
        clicks,
        ..TextPick::DEFAULT
    };
    ui.input.select_held = true;
    true
}

/// `true` when the pointer is selecting, so it doesn't drag anything else.
pub(crate) fn drag_selection(ui: &mut Ui, to: Vec2) -> bool {
    if !ui.input.select_held {
        return false;
    }
    let scope = ui.find_node(ui.input.pick.scope);
    if scope == NIL {
        return false;
    }
    // Not further than what can be seen
    let r = ui.kept_at(scope).visible;
    let at = vec2(to.x.max(r.x).min(r.right()), to.y.max(r.y).min(r.bottom()));
    let Some(t) = nearest_text(ui, scope, at) else { return true };
    let unit = unit_under(ui, t.node, at, ui.input.pick.clicks);
    let pivot = ui.input.pick.pivot;
    let pivot_end = PickSpot { at: ui.input.pick.pivot_to, ..pivot };
    let from = spot_in(ui, t, unit.from);
    let turned = comes_before(ui, from, pivot);
    let (anchor, caret) = if turned {
        (pivot_end, from)
    } else {
        let end = PickSpot { at: unit.to, ..from };
        (pivot, if comes_before(ui, end, pivot_end) { pivot_end } else { end })
    };
    let pick = &mut ui.input.pick;
    pick.anchor = anchor;
    pick.caret = caret;
    pick.turned = turned;
    true
}

/// Before the app declares: while the pointer selects and is outside of what the text scrolls in, that scrolls on.
pub(crate) fn scroll_selecting(ui: &mut Ui) {
    if !ui.input.select_held {
        return;
    }
    let scope = ui.find_node(ui.input.pick.scope);
    if scope == NIL {
        return;
    }
    let mut at =
        if ui.input.pick.list != 0 { ui.nodes[scope as usize].last } else { ui.find_node(ui.input.pick.caret.id) };
    let to = ui.input.pointer;
    let mut moved = false;
    while at != NIL && !moved {
        let node = &ui.nodes[at as usize];
        let (kept, parent, layer) = (node.kept, node.parent, node.style.starts_layer());
        if node.style.scroll_x || node.style.scroll_y {
            moved = scroll_past_edge(ui, kept, to);
        }
        if layer {
            break;
        }
        at = parent;
    }
    // Where things are now is only known once they were painted there, so there's one more frame
    if moved {
        ui.input.pick.follows = 2;
        ui.awake = true;
    } else {
        ui.input.pick.follows = ui.input.pick.follows.saturating_sub(1);
    }
}

// Between frames

/// After layout: finds what's selected in the new tree. A selection ends with what it's in, and when a text at one of its
/// ends becomes another one, but not when that only gets longer.
pub(crate) fn settle_selection(ui: &mut Ui) {
    if ui.input.pick.scope == 0 {
        return;
    }
    let scope = ui.find_node(ui.input.pick.scope);
    if scope == NIL || !settle_ends(ui, scope) {
        ui.input.pick = TextPick::DEFAULT;
        ui.input.select_held = false;
        return;
    }
    if ui.input.pick.follows > 0 {
        drag_selection(ui, ui.input.pointer);
    }
    let texts = texts_in(ui, scope);
    let mut chosen = std::mem::take(&mut ui.input.pick.chosen);
    chosen.clear();
    if !ui.input.pick.is_empty() {
        choose_texts(ui, &texts, &mut chosen);
    }
    ui.input.pick.chosen = chosen;
    if ui.input.pick.list != 0 {
        note_ends(ui, scope, &texts);
    }
    if ui.input.pick.copy_at != 0 && !ui.input.pick.given {
        ui.input.pick.copy_at = 0;
        let text = ui.selected_text();
        if !text.is_empty() {
            ui.requests.push(Request::Copy(text));
        }
    }
}

/// Keeps the ends inside of the rows there are. False when nothing is left of it.
fn settle_ends(ui: &mut Ui, scope: u32) -> bool {
    if ui.input.pick.list != 0 {
        let Some(l) = text_list_at(ui, scope) else { return false };
        let last = l.first + l.count - 1;
        let pick = &mut ui.input.pick;
        pick.first = l.first;
        pick.count = l.count;
        pick.given = ui.rolls.row_texts.contains(&l.told);
        let (from, to) = pick.ends();
        if l.count <= 0 || to.row < l.first || from.row > last {
            return false;
        }
        for which in PICK_ENDS {
            let spot = pick.end_mut(which);
            if (l.first..=last).contains(&spot.row) {
                continue;
            }
            *spot = if spot.row < l.first {
                PickSpot { row: l.first, ..PickSpot::DEFAULT }
            } else {
                PickSpot { row: last, at: ROW_END, ..PickSpot::DEFAULT }
            };
            match which {
                PickEnd::Anchor => pick.anchor_text = SpotText::DEFAULT,
                PickEnd::Caret => pick.caret_text = SpotText::DEFAULT,
                PickEnd::Pivot => pick.pivot_to = pick.pivot.at,
            }
        }
    }
    for which in PICK_ENDS {
        let s = *ui.input.pick.end_mut(which);
        if s.id == 0 || (ui.input.pick.list != 0 && !row_is_declared(ui, scope, s.row)) {
            continue;
        }
        let n = ui.find_node(s.id);
        if n == NIL {
            return false;
        }
        let text = ui.text_of(n as usize);
        // Also false when it got shorter
        if !text.is_char_boundary(s.len) || hash_text(&text.as_bytes()[..s.len], 0) != s.hash {
            return false;
        }
        if text.len() > s.len {
            let now = PickSpot { len: text.len(), hash: hash_text(text.as_bytes(), 0), ..s };
            *ui.input.pick.end_mut(which) = now;
        }
    }
    true
}

fn choose_texts(ui: &Ui, texts: &[PickText], chosen: &mut Vec<ChosenText>) {
    let (from, to) = ui.input.pick.ends();
    for &t in texts {
        let Some(part) = part_between(ui, t, from, to) else { continue };
        // The one before ends with a line break if this one isn't beside it
        if let Some(before) = chosen.last_mut()
            && !are_beside(ui, before.node, t.node)
        {
            before.past = true;
        }
        chosen.push(ChosenText::new(ui.nodes[t.node as usize].id, t.node, part));
    }
    // More rows follow that aren't declared
    if let (Some(end), Some(t)) = (chosen.last_mut(), texts.last())
        && t.node == end.node
        && to.row > t.row
    {
        end.past = true;
    }
}

/// Remembers the text around both ends as long as their rows are there.
fn note_ends(ui: &mut Ui, scope: u32, texts: &[PickText]) {
    let TextPick { anchor, caret, pivot, pivot_to, .. } = ui.input.pick;
    if row_is_declared(ui, scope, anchor.row) {
        // As it would be with the selection to either side
        ui.input.pick.anchor_text = around_spots(ui, texts, pivot, PickSpot { at: pivot_to, ..pivot });
        if caret.row == anchor.row {
            let (from, to) = ui.input.pick.ends();
            ui.input.pick.in_row = joined_text(ui, texts, from, to, anchor.row);
        }
    }
    if row_is_declared(ui, scope, caret.row) {
        ui.input.pick.caret_text = around_spots(ui, texts, caret, caret);
    }
}

/// The tail from `a` on, and the head up to `b`, both in one row.
fn around_spots(ui: &Ui, texts: &[PickText], a: PickSpot, b: PickSpot) -> SpotText {
    let start = PickSpot { row: a.row, ..PickSpot::DEFAULT };
    let end = PickSpot { row: a.row, at: ROW_END, ..PickSpot::DEFAULT };
    SpotText {
        head: joined_text(ui, texts, start, b, a.row),
        tail: joined_text(ui, texts, a, end, a.row),
        at_start: joined_text(ui, texts, start, a, a.row).is_empty(),
        at_end: joined_text(ui, texts, b, end, a.row).is_empty(),
    }
}

// Copying

pub(crate) const WITH_COMMAND: Mods = Mods { ctrl: true, ..Mods::DEFAULT };

/// Ctrl+C and Ctrl+A for selected plain text, when no field has the keyboard.
pub(crate) fn copies_selection(ui: &mut Ui, key: Key, mods: Mods) -> bool {
    let scope = ui.find_node(ui.input.pick.scope);
    if scope == NIL || !mods.fit(WITH_COMMAND) {
        return false;
    }
    match key {
        Key::A => {
            let mut first = 0;
            let mut last = 0;
            if let Some(l) = text_list_at(ui, scope) {
                // Then it's more likely about rows
                if l.picks && ui.input.pick.is_empty() {
                    return false;
                }
                first = l.first;
                last = l.first + l.count - 1;
            }
            let pick = &mut ui.input.pick;
            pick.anchor = PickSpot { row: first, ..PickSpot::DEFAULT };
            pick.caret = PickSpot { row: last, at: ROW_END, ..PickSpot::DEFAULT };
            pick.turned = false;
            pick.pivot = pick.anchor;
            pick.pivot_to = 0;
            pick.anchor_text = SpotText::DEFAULT;
            pick.caret_text = SpotText::DEFAULT;
            true
        }
        Key::C | Key::Insert => ui.copy_selected(),
        _ => false,
    }
}

impl Ui {
    /// Puts the text the user has selected on the clipboard, as Ctrl+C does. For a button with `keep_focus` or an item of a
    /// menu. False when nothing is selected.
    pub fn copy_selected(&mut self) -> bool {
        if self.input.pick.is_empty() {
            return false;
        }
        // Once all is declared
        self.input.pick.copy_at = self.frame.max(1);
        self.declare_again();
        true
    }

    /// Gives the text of a list's rows when they're copied, by index. Call it beside a list, table or tiles whose text can be
    /// selected, in the same node. Without it only rows that are declared can be copied, and the lint says so.
    /// ```ignore
    /// let how = Rows { style: style().h(Len::Fill).selectable(true), ..Rows::DEFAULT };
    /// ui.list("log", app.lines.len(), 20.0, how, |ui, i| ui.text(&app.lines[i], style()));
    /// ui.copy_rows("log", |i| app.lines[i].clone());
    /// ```
    /// It's only asked for rows that are selected as a whole, when they are copied. There's a line break between rows, and of
    /// the first and the last row what's selected is copied as it was seen.
    pub fn copy_rows(&mut self, key: &str, mut text: impl FnMut(usize) -> String) {
        self.copy_rows_by(key, &mut text);
    }

    fn copy_rows_by(&mut self, key: &str, text: &mut dyn FnMut(usize) -> String) {
        let told = self.id_inside(key);
        self.rolls.row_texts.push(told);
        let pick = &mut self.input.pick;
        if pick.list != told || pick.copy_at == 0 {
            return;
        }
        let late = self.frame > pick.copy_at + 5;
        pick.copy_at = 0;
        if late || pick.is_empty() {
            return;
        }
        // Rows may just have been dropped or added
        let now = self.rolls.text_lists.iter().rfind(|l| l.told == told);
        let (first, count) = now.map_or((pick.first, pick.count), |l| (l.first, l.count));
        let (from, to) = pick.ends();
        let (start, end) =
            if pick.turned { (&pick.caret_text, &pick.anchor_text) } else { (&pick.anchor_text, &pick.caret_text) };
        let low = from.row.max(first);
        let high = to.row.min(first + count - 1);
        let mut out = String::new();
        for n in low..=high {
            if n > low {
                out.push('\n');
            }
            let whole = (n != from.row || start.at_start) && (n != to.row || end.at_end);
            if whole {
                out.push_str(&text((n - first) as usize));
            } else if from.row == to.row {
                out.push_str(&pick.in_row);
            } else if n == from.row {
                out.push_str(&start.tail);
            } else {
                out.push_str(&end.head);
            }
        }
        if !out.is_empty() {
            self.requests.push(Request::Copy(out));
        }
    }

    /// How many rows the list, table or tiles at `n` have, when their text can be selected but the app doesn't give that of rows
    /// that aren't declared. For the lint.
    pub fn list_without_text(&self, n: u32) -> Option<u32> {
        let l = text_list_at(self, n)?;
        let declared = self.rolls.text_rows.iter().filter(|r| r.list == n).count();
        let given = l.count <= declared as i64 || self.rolls.row_texts.contains(&l.told);
        (!given).then(|| short_count(l.count as usize))
    }
}

#[cfg(test)]
mod tests;
