//! Choosing one of many: a combo box, one with a field to search in, and suggestions for a text field.
//!
//! The list never has the focus, that stays on the box or in the field, and keys move what's marked in the list. Only
//! rows that can be seen are declared, so lists may be long.
//! ```ignore
//! ui.combo("Language", &mut app.language, &["Deutsch", "English"], ComboOptions::DEFAULT);
//! ```

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct ComboOptions {
        /// Seen while nothing is chosen, that is when the choice is past the end
        pub hint: Str = Str::EMPTY,
        /// How many rows are seen at most, the rest scrolls
        pub rows: usize = 10,
        /// What stands there when nothing fits the search
        pub none: Str = Str::from_static("Nothing found"),
        pub style: Style = Style::DEFAULT,
    }
}

/// When suggestions open by themselves. Down opens them in any case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuggestOpens {
    /// Once something is typed
    Typed,
    /// Also when the field is pressed, for a few things worth knowing about before typing
    Pressed,
}

options! {
    /// How [`Ui::suggest`] works. What stands in an empty field is the field's own `hint`.
    #[derive(Clone, Debug)]
    pub struct SuggestOptions {
        pub opens: SuggestOpens = SuggestOpens::Typed,
        /// How many rows are seen at most, the rest scrolls
        pub rows: usize = 10,
    }
}

defaults! {
    /// What the open list remembers.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ComboOpen {
        /// The marked row
        pub(crate) at: usize = 0,
        /// The marked row has to be brought into view
        pub(crate) show: bool = false,
        pub(crate) pointer: Vec2 = Vec2::DEFAULT,
        /// Scrolling over the closed box that wasn't enough for a step
        pub(crate) wheel: f32 = 0.0,
    }
}

defaults! {
    /// What suggestions remember about the field that has the focus.
    #[derive(Clone, Debug)]
    pub(crate) struct Suggesting {
        pub(crate) field: u64 = 0,
        pub(crate) seen: u64 = 0,
        /// The text they were last made for, or that was taken from them
        pub(crate) known: String = String::new(),
        pub(crate) open: bool = false,
        /// It was opened without typing, so it has everything, whatever the field says
        pub(crate) all: bool = false,
        /// Something is marked. Until then Enter is for the field.
        pub(crate) marked: bool = false,
    }
}

/// The rows of a list: all items, or some of them in another order.
#[derive(Clone, Debug)]
pub(crate) struct ListRows {
    pub(crate) count: usize,
    pub(crate) some: Option<Vec<u32>>,
}

impl ListRows {
    pub(crate) fn new(count: usize) -> Self {
        Self { count, some: None }
    }

    pub(crate) fn item(&self, row: usize) -> usize {
        self.some.as_ref().map_or(row, |some| some[row] as usize)
    }

    /// The row of an item, or `count`.
    #[cfg(test)]
    pub(crate) fn row_of(&self, item: usize) -> usize {
        match &self.some {
            Some(some) => some.iter().position(|&i| i as usize == item).unwrap_or(self.count),
            None => item.min(self.count),
        }
    }
}

impl Ui {
    /// A box that opens a list. Closed, arrows, Home, End, the wheel and typing choose at once. Alt+Down, F4, Enter or a
    /// press opens it. Then they only mark a row, Enter takes it and Escape leaves everything as it was.
    /// `true` when the choice changed.
    pub fn combo(&mut self, label: &str, chosen: &mut usize, items: &[impl AsRef<str>], how: ComboOptions) -> bool {
        self.combo_of(label, chosen, &items, how)
    }

    fn combo_of(&mut self, label: &str, chosen: &mut usize, items: &dyn Names, how: ComboOptions) -> bool {
        let ComboOptions { hint, rows, none, style } = how;
        let was = *chosen;
        let count = items.count();
        let id = self.start_combo(label, was, items, &hint, style);
        let list = ListRows::new(count);
        // What opened it is still there in this pass and would close it again
        let new = self.closed_combo(id, chosen, items, rows);
        if new {
            self.floats.combo.at = if *chosen < count { *chosen } else { 0 };
        }
        let open = self.is_open_for(id);
        let mut marked = 0;
        if open {
            self.list_keys(id, &list, rows, true);
            if self.take_typed(id) {
                let row = find_typed(items, self.floats.combo.at, &self.floats.typed.text);
                self.mark_row(row, &list);
            }
            let takes = !new && self.takes_marked(id);
            self.start_list(id, label);
            let (hit, active) = self.list_rows(items, &list, *chosen, "", rows, &none);
            if self.dismissed() {
                self.close_for(id);
            }
            self.shut();
            marked = active;
            if let Some(hit) = hit {
                *chosen = hit;
            }
            if takes && self.floats.combo.at < count {
                *chosen = self.floats.combo.at;
            }
            if hit.is_some() || takes {
                self.close_for(id);
            }
        }
        self.end_combo(*chosen, items, open, marked);
        *chosen != was
    }

    /// A combo box whose list has a field on top. The app declares the field and keeps its text, and the list has what fits:
    /// ```ignore
    /// ui.combo_search("Country", &mut app.country, &COUNTRIES, &mut app.query, ComboOptions::DEFAULT, |ui, query| {
    ///     ui.search_field("Search", query, FieldOptions::DEFAULT);
    /// });
    /// ```
    pub fn combo_search(
        &mut self,
        label: &str,
        chosen: &mut usize,
        items: &[impl AsRef<str>],
        query: &mut String,
        how: ComboOptions,
        mut field: impl FnMut(&mut Ui, &mut String),
    ) -> bool {
        self.combo_search_of(label, chosen, &items, query, how, &mut field)
    }

    fn combo_search_of(
        &mut self,
        label: &str,
        chosen: &mut usize,
        items: &dyn Names,
        query: &mut String,
        how: ComboOptions,
        field: &mut dyn FnMut(&mut Ui, &mut String),
    ) -> bool {
        let ComboOptions { hint, rows, none, style } = how;
        let was = *chosen;
        let count = items.count();
        let id = self.start_combo(label, was, items, &hint, style);
        let new = self.closed_combo(id, chosen, items, rows);
        if new {
            query.clear();
            self.floats.combo.at = if *chosen < count { *chosen } else { 0 };
        }
        let open = self.is_open_for(id);
        if open {
            if self.start_list(id, label) {
                self.set_focus(self.id());
            }
            let before = query.clone();
            self.col(Style { pad: 4.0, ..Style::DEFAULT }, |ui| field(ui, query));
            let list = rows_for(items, query);
            // The best one is marked while typing
            if *query != before {
                self.mark_row(0, &list);
            }
            self.list_keys(self.id(), &list, rows, false);
            let takes = !new && self.plain_key(Key::Enter);
            let (hit, _) = self.list_rows(items, &list, *chosen, query, rows, &none);
            if self.dismissed() {
                self.close_for(id);
            }
            if !new && (self.plain_key(Key::F4) || self.shortcut("Alt+Up") || self.plain_key(Key::Tab)) {
                self.close_for(id);
            }
            self.shut();
            if let Some(hit) = hit {
                *chosen = hit;
            }
            if takes && self.floats.combo.at < list.count {
                *chosen = list.item(self.floats.combo.at);
            }
            if hit.is_some() || takes {
                self.close_for(id);
            }
        }
        self.end_combo(*chosen, items, open, 0);
        *chosen != was
    }

    /// Suggests how a text could go on, in a list below the text field with the id `field`, which keeps the focus.
    /// Declare it after the field. `true` when one was taken, and then `text` is that one.
    /// ```ignore
    /// ui.text_field("City", &mut app.city, FieldOptions::DEFAULT);
    /// if ui.suggest(ui.field_id("City"), &mut app.city, &CITIES, SuggestOptions::DEFAULT) { .. }
    /// ```
    /// It opens while typing with what fits the text, and is gone when nothing does. With Down, or a press of the field and
    /// [`SuggestOpens::Pressed`], it has all items until the text changes. The Tab key never opens it.
    ///
    /// Nothing is marked at first, so Enter is the field's. Down, Up and the pointer mark a suggestion, then Enter takes it.
    /// Escape closes the list until it's asked for again.
    pub fn suggest(&mut self, field: u64, text: &mut String, items: &[impl AsRef<str>], how: SuggestOptions) -> bool {
        self.suggest_of(field, text, &items, how)
    }

    fn suggest_of(&mut self, field: u64, text: &mut String, items: &dyn Names, how: SuggestOptions) -> bool {
        self.input.read_focus = true;
        if field == 0 || self.focus != field {
            return false;
        }
        if self.floats.suggest.field != field || self.floats.suggest.seen + 1 < self.frame {
            self.floats.suggest = Suggesting { field, known: text.clone(), ..Suggesting::DEFAULT };
        }
        let opens_pressed = how.opens == SuggestOpens::Pressed;
        let suggest = &mut self.floats.suggest;
        suggest.seen = self.frame;
        if suggest.known != *text {
            suggest.known.clone_from(text);
            // An empty field has everything again when that's worth knowing about
            suggest.open = !text.is_empty() || opens_pressed;
            suggest.all = false;
            self.start_unmarked();
        }
        let mut wanted = if self.floats.suggest.all { "" } else { text.as_str() };
        let mut list = if self.floats.suggest.open { rows_for(items, wanted) } else { ListRows::new(0) };
        let mut new = false;
        // Closed, or not there because it has nothing to add
        if !adds_something(items, &list, text) {
            // The field asks for presses itself
            let pressed = opens_pressed && self.input.signals.get(&field).is_some_and(|s| s.press_started);
            new = self.used(pressed)
                || self.shortcut_on(field, Shortcut::new(Key::Down))
                || self.shortcut_on(field, ALT_DOWN);
            if !new {
                return false;
            }
            self.floats.suggest.open = true;
            self.floats.suggest.all = true;
            self.start_unmarked();
            wanted = "";
            list = rows_for(items, wanted);
            if !adds_something(items, &list, text) {
                return false;
            }
        }

        // Down may have only opened it
        if !new {
            if !self.floats.suggest.marked {
                if self.shortcut_on(field, Shortcut::new(Key::Down)) {
                    self.floats.suggest.marked = true;
                }
                if self.shortcut_on(field, Shortcut::new(Key::Up)) {
                    self.mark_row(list.count - 1, &list);
                    self.floats.suggest.marked = true;
                }
            } else if self.floats.combo.at == 0 && self.shortcut_on(field, Shortcut::new(Key::Up)) {
                // Back to what was typed
                self.floats.suggest.marked = false;
            } else {
                self.list_keys(field, &list, how.rows, false);
            }
        }
        let mut taken = None;
        if self.floats.suggest.marked
            && self.shortcut_on(field, Shortcut::new(Key::Enter))
            && self.floats.combo.at < list.count
        {
            taken = Some(list.item(self.floats.combo.at));
        }
        self.start_list(field, "Suggestions");
        let list_id = self.id();
        let none = if self.floats.suggest.marked { items.count() } else { items.count() + 1 };
        let (hit, active) = self.list_rows(items, &list, none, wanted, how.rows, "");
        // The pointer marks too
        if active != 0 {
            self.floats.suggest.marked = true;
        }
        self.wants_input(ASK_ESCAPE);
        let escaped = self.signals().escaped;
        if self.used(escaped) {
            self.floats.suggest.open = false;
        }
        self.shut();
        self.tell_list_of(field, list_id, active);
        let Some(taken) = hit.or(taken) else { return false };
        items.name(taken).clone_into(text);
        self.floats.suggest.known.clone_from(text);
        self.floats.suggest.open = false;
        self.declare_again();
        true
    }

    /// Other suggestions: none is marked yet, also not by a pointer that rests where they appear.
    fn start_unmarked(&mut self) {
        self.floats.suggest.marked = false;
        self.floats.combo.at = 0;
        self.floats.combo.pointer = self.pointer();
    }
}

/// Whether there's anything in a list that isn't in the field already.
fn adds_something(items: &dyn Names, list: &ListRows, text: &str) -> bool {
    list.count > 1 || (list.count == 1 && items.name(list.item(0)) != text)
}

pub(crate) const ALT_DOWN: Shortcut = Shortcut { key: Key::Down, mods: Mods { alt: true, ..Mods::DEFAULT } };

pub(crate) const ALT_UP: Shortcut = Shortcut { key: Key::Up, mods: Mods { alt: true, ..Mods::DEFAULT } };

// The box

impl Ui {
    /// Starts the box and gives its id. It's as wide as its longest item, so it stays the same when the choice changes.
    fn start_combo(&mut self, label: &str, chosen: usize, items: &dyn Names, hint: &str, style: Style) -> u64 {
        let t = self.theme;
        let c = t.colors(style.tone);
        let size = self.text_size(style.size);
        let base = Style {
            flow: Flow::Row,
            align: Align::Center,
            gap: 8.0,
            pad_l: 12.0,
            pad_r: 8.0,
            h: Len::Px(t.height(size)),
            min_w: 80.0,
            role: Role::Combo,
            label: label.into(),
            bg: c.bg,
            fg: c.fg,
            border: 1.0,
            border_color: c.line,
            radius: t.radius,
            hover: Look { bg: c.hover, ..Look::DEFAULT },
            press: Look { bg: c.press, ..Look::DEFAULT },
            focus: t.ring_look(),
            pressable: true,
            focusable: true,
            ..Style::DEFAULT
        };
        self.start(self.dress(base, style));
        self.col(Style { w: Len::Fill, ..Style::DEFAULT }, |ui| {
            let one_line = Style { lines: 1, nowrap: true, ..Style::DEFAULT };
            if chosen < items.count() {
                ui.text(items.name(chosen), one_line);
            } else {
                ui.text(hint, Style { fg: t.muted, ..one_line });
            }
            let mut longest = hint;
            let mut most = rough_width(hint);
            for i in 0..items.count() {
                let item = items.name(i);
                // It's never wider than it has bytes
                if item.len() <= most {
                    continue;
                }
                let w = rough_width(item);
                if w > most {
                    most = w;
                    longest = item;
                }
            }
            ui.make_room_for(longest);
        });
        self.menu_mark(DOWN_ICON, (size * 0.9).round());
        let id = self.id();
        // Without the focus it would take what's marked
        if is_disabled(self, self.here()) {
            self.close_for(id);
        }
        id
    }

    /// As wide as `text`, and nothing else: it isn't seen, and isn't told to anyone either.
    fn make_room_for(&mut self, text: &str) {
        let n = self.start(Style {
            h: Len::Px(0.0),
            opacity: 0.0,
            nowrap: true,
            clip: true,
            lines: 1,
            ghost: true,
            ..Style::DEFAULT
        }) as usize;
        self.nodes[n].text_from = self.text_pool.len() as u32;
        self.text_pool.push_str(text);
        self.nodes[n].text_to = self.text_pool.len() as u32;
        self.shut();
    }

    fn end_combo(&mut self, chosen: usize, items: &dyn Names, open: bool, active: u64) {
        let value = if chosen < items.count() { items.name(chosen).into() } else { Str::EMPTY };
        let expanded = if open { Expanded::Open } else { Expanded::Closed };
        self.describe(Meaning { value, expanded, active, ..Meaning::DEFAULT });
        self.shut();
    }

    /// Input for the open node, a closed box. True when it opens now.
    fn closed_combo(&mut self, id: u64, chosen: &mut usize, items: &dyn Names, rows: usize) -> bool {
        if self.is_open_for(id) {
            return false;
        }
        // Like the system's, it opens when the button goes down
        let mut opens = self.press_started();
        let typing = self.is_typing(id);
        if self.clicked() && self.input.by_keyboard && !typing {
            opens = true;
        }
        let count = items.count();
        if !self.focused() || count == 0 {
            if opens {
                self.open_list(id);
            }
            return opens;
        }
        if self.shortcut_of(ALT_DOWN) || self.shortcut_of(ALT_UP) || self.plain_key(Key::F4) {
            opens = true;
        }
        if opens {
            self.open_list(id);
            return true;
        }
        let last = count - 1;
        // Past the end stands for nothing, and any key goes to the first or last
        let at = *chosen;
        let next = if at > last { 0 } else { at + 1 };
        let before = if at > last { last } else { at.saturating_sub(1) };
        let mut to = at;
        if self.plain_key(Key::Down) {
            to = next;
        }
        if self.plain_key(Key::Up) {
            to = before;
        }
        if self.plain_key(Key::PageDown) {
            to = if at > last { 0 } else { at + rows.min(count) };
        }
        if self.plain_key(Key::PageUp) {
            to = if at > last { 0 } else { at.saturating_sub(rows) };
        }
        if self.plain_key(Key::Home) {
            to = 0;
        }
        if self.plain_key(Key::End) {
            to = last;
        }
        if self.take_typed(id) {
            let hit = find_typed(items, at, &self.floats.typed.text);
            if hit <= last {
                to = hit;
            }
        }
        match self.wheel_steps() {
            1 => to = next,
            -1 => to = before,
            _ => {}
        }
        if to != at {
            *chosen = to.min(last);
        }
        false
    }

    fn open_list(&mut self, id: u64) {
        self.open_for(id, Opened::DEFAULT);
        self.floats.typed.text.clear();
        self.floats.combo.pointer = self.pointer();
        self.floats.combo.show = false;
    }

    /// Whether the wheel wants to go down (1) or up (-1) over the open node.
    fn wheel_steps(&mut self) -> i32 {
        let w = self.wheel(WheelWays::DEFAULT);
        if w.delta.y == 0.0 {
            return 0;
        }
        if w.phase == Phase::Notch {
            return if w.delta.y > 0.0 { 1 } else { -1 };
        }
        // Fingers have to go some way for a step
        let sum = self.floats.combo.wheel + w.delta.y;
        self.floats.combo.wheel = if sum.abs() >= 30.0 { 0.0 } else { sum };
        if sum >= 30.0 {
            1
        } else if sum <= -30.0 {
            -1
        } else {
            0
        }
    }

    /// Enter, Space, Tab and what opened it take the marked row.
    fn takes_marked(&mut self, id: u64) -> bool {
        // Space that belongs to what's being typed doesn't
        let typed = self.is_typing(id) && self.input.mods.is_plain() && self.floats.typed.at == self.now;
        (self.clicked() && self.input.by_keyboard && !typed)
            || self.shortcut_of(ALT_UP)
            || self.shortcut_of(ALT_DOWN)
            || self.plain_key(Key::F4)
            || !self.focused()
    }
}

// The list

impl Ui {
    /// Starts the panel of a list next to `anchor`. Says whether it's new.
    fn start_list(&mut self, anchor: u64, label: &str) -> bool {
        let base = Style {
            key: Str::from_static("list"),
            role: Role::Group,
            label: label.into(),
            place: Place::Below,
            anchor,
            self_align: Some(Align::Stretch),
            pad: 4.0,
            keep_focus: true,
            ..self.panel_style()
        };
        self.start_float(self.dress(base, Style::DEFAULT), false)
    }

    /// Keys that move the marked row, on `node`. Home and End belong to the text when there's a field.
    fn list_keys(&mut self, node: u64, list: &ListRows, rows: usize, ends: bool) {
        if list.count == 0 {
            return;
        }
        let at = self.floats.combo.at;
        let mut to = at;
        if self.shortcut_on(node, Shortcut::new(Key::Down)) {
            to = at + 1;
        }
        if self.shortcut_on(node, Shortcut::new(Key::Up)) {
            to = at.saturating_sub(1);
        }
        if self.shortcut_on(node, Shortcut::new(Key::PageDown)) {
            to = at + rows.min(list.count);
        }
        if self.shortcut_on(node, Shortcut::new(Key::PageUp)) {
            to = at.saturating_sub(rows);
        }
        if ends {
            if self.shortcut_on(node, Shortcut::new(Key::Home)) {
                to = 0;
            }
            if self.shortcut_on(node, Shortcut::new(Key::End)) {
                to = list.count - 1;
            }
        }
        if to != at {
            self.mark_row(to.min(list.count - 1), list);
        }
    }

    /// Marks a row and brings it into view.
    fn mark_row(&mut self, row: usize, list: &ListRows) {
        if row >= list.count {
            return;
        }
        self.floats.combo.at = row;
        self.floats.combo.show = true;
    }

    /// Declares the rows that can be seen. Gives the item that was pressed, and the id of the marked row, 0 without one.
    /// `chosen` has a tick, and with one more than there are items there's no marked row either.
    fn list_rows(
        &mut self,
        items: &dyn Names,
        list: &ListRows,
        chosen: usize,
        find: &str,
        rows: usize,
        none: &str,
    ) -> (Option<usize>, u64) {
        let t = self.theme;
        let mut hit = None;
        let mut active = 0;
        if list.count == 0 {
            self.text(none, Style { fg: t.muted, pad_x: 8.0, pad_y: 6.0, ..Style::DEFAULT });
            return (hit, active);
        }
        let row = t.height(self.text_size(UNSET)) - 4.0;
        let all = row * list.count as f32;
        let most = row * rows.max(1) as f32;
        self.start(Style {
            key: Str::from_static("rows"),
            role: Role::List,
            max_h: most,
            scroll_y: true,
            ..Style::DEFAULT
        });
        let k = self.nodes[self.here() as usize].kept as usize;
        let mut room = self.laid().h;
        if room <= 0.0 {
            room = all.min(most);
        }
        let end = (all - room).max(0.0);
        let at = self.floats.combo.at.min(list.count - 1);
        self.floats.combo.at = at;
        if self.appears() {
            // Opens with the choice in the middle
            let to = (row * at as f32 - (room - row) * 0.5).clamp(0.0, end);
            self.kept[k].scroll.y = to;
            self.kept[k].scroll_to.y = to;
        } else if self.floats.combo.show {
            let kept = &mut self.kept[k];
            let mut to = kept.scroll_to.y;
            let top = row * at as f32;
            if top < to {
                to = top;
            } else if top + row > to + room {
                to = top + row - room;
            }
            kept.scroll_to.y = to.clamp(0.0, end);
            if kept.scroll_to.y != kept.scroll.y {
                self.awake = true;
            }
        }
        self.floats.combo.show = false;

        let from = self.kept[k].scroll.y.min(end);
        let first = (from / row).floor() as usize;
        let last = (((from + room) / row).ceil() as usize + 1).min(list.count);
        if first > 0 {
            self.block(Style { key: Str::from_static("above"), h: Len::Px(row * first as f32), ..Style::DEFAULT });
        }
        let pointer = self.pointer();
        let moved = pointer != self.floats.combo.pointer;
        self.floats.combo.pointer = pointer;
        let mut marks = chosen <= items.count();
        let ticks = chosen < items.count();
        for r in first..last {
            let item = list.item(r);
            let name = items.name(item);
            let scope = self.scope;
            self.scope = id_nth(scope, 0x11, item as u64);
            let n = self.start(Style {
                key: Str::from_static("row"),
                label: name.into(),
                role: Role::ListItem,
                flow: Flow::Row,
                align: Align::Center,
                gap: 8.0,
                pad_x: 8.0,
                h: Len::Px(row),
                radius: (t.radius - 3.0).max(0.0),
                pressable: true,
                motion: Motion::None,
                ..Style::DEFAULT
            }) as usize;
            self.scope = scope;
            if self.hovered() && moved && (!marks || self.floats.combo.at != r) {
                self.floats.combo.at = r;
                marks = true;
                self.declare_again();
            }
            if marks && self.floats.combo.at == r {
                self.nodes[n].style.bg = t.hover;
                active = self.id();
            }
            if self.clicked() {
                hit = Some(item);
            }
            self.describe(Meaning {
                selected: item == chosen,
                pos: r as u32 + 1,
                count: list.count as u32,
                ..Meaning::DEFAULT
            });
            self.found_text(name, find);
            if item == chosen {
                self.menu_mark(TICK_ICON, 14.0);
            } else if ticks {
                self.block(Style { w: Len::Px(14.0), ..Style::DEFAULT });
            }
            self.shut();
        }
        if last < list.count {
            self.block(Style {
                key: Str::from_static("below"),
                h: Len::Px(row * (list.count - last) as f32),
                ..Style::DEFAULT
            });
        }
        self.shut();
        (hit, active)
    }

    /// A row's text with the part that was searched for in bold.
    fn found_text(&mut self, text: &str, find: &str) {
        let one_line = Style { w: Len::Fill, lines: 1, nowrap: true, ..Style::DEFAULT };
        let at = if find.is_empty() { None } else { find_fold_from(text, find, 0) };
        let Some(at) = at else {
            self.text(text, one_line);
            return;
        };
        let end = at + find.len();
        // It may end within what people see as one character
        if caret_near(text, at) != at || caret_near(text, end) != end {
            self.text(text, one_line);
            return;
        }
        self.rich(one_line, |p| {
            if at > 0 {
                p.text(&text[..at], Span::DEFAULT);
            }
            p.text(&text[at..end], Span { weight: Weight::Bold, ..Span::DEFAULT });
            if end < text.len() {
                p.text(&text[end..], Span::DEFAULT);
            }
        });
    }

    /// Says on a field that a list belongs to it, and which row is marked.
    fn tell_list_of(&mut self, field: u64, list: u64, active: u64) {
        let n = self.find_node(field);
        if n == NIL {
            return;
        }
        let i = self.said_of(n);
        let meaning = &mut self.said[i].meaning;
        meaning.expanded = Expanded::Open;
        meaning.controls = list;
        meaning.active = active;
    }
}

/// In letters, where those of Chinese, Japanese and Korean count as two.
fn rough_width(text: &str) -> usize {
    text.chars().map(|c| if c >= '\u{1100}' { 2 } else { 1 }).sum()
}

/// Where `find` is in `text` from the byte `from` on, with small and capital letters from A to Z being the same.
fn find_fold_from(text: &str, find: &str, from: usize) -> Option<usize> {
    let rest = &text.as_bytes()[from..];
    rest.windows(find.len()).position(|w| w.eq_ignore_ascii_case(find.as_bytes())).map(|at| from + at)
}

/// Items with `query` in them: first those that start with it, then where a word does, then the others.
pub(crate) fn rows_for(items: &dyn Names, query: &str) -> ListRows {
    let wanted = query.trim();
    if wanted.is_empty() {
        return ListRows::new(items.count());
    }
    let mut found = Vec::new();
    let mut words = Vec::new();
    let mut others = Vec::new();
    for i in 0..items.count() {
        match fit_of(items.name(i), wanted) {
            0 => found.push(i as u32),
            1 => words.push(i as u32),
            2 => others.push(i as u32),
            _ => {}
        }
    }
    found.append(&mut words);
    found.append(&mut others);
    ListRows { count: found.len(), some: Some(found) }
}

/// 0 when `text` starts with `query`, 1 when a word in it does, 2 when it's somewhere else in it, 3 when it isn't.
pub(crate) fn fit_of(text: &str, query: &str) -> u32 {
    let mut best = 3;
    let mut from = 0;
    while from < text.len() {
        let Some(at) = find_fold_from(text, query, from) else { return best };
        if at == 0 {
            return 0;
        }
        let c = text.as_bytes()[at - 1];
        // Between two letters it isn't a word's start. Bytes from 0x80 on are parts of letters, mostly.
        if !(c.is_ascii_alphanumeric() || c >= 0x80) {
            return 1;
        }
        best = 2;
        from = next_grapheme(text, at);
    }
    best
}

impl Ui {
    /// Where in [`Ui::said`] the meaning of a node is that counts, to add to it. Makes one if there's none.
    pub(crate) fn said_of(&mut self, n: u32) -> usize {
        if let Some(i) = self.said.iter().rposition(|s| s.node == n) {
            return i;
        }
        self.said.push(Said { node: n, meaning: Meaning::DEFAULT });
        self.said.len() - 1
    }
}

#[cfg(test)]
mod tests;
