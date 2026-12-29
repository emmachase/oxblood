//! Menus: next to a button, at the pointer, and in a bar.
//! ```ignore
//! ui.menu_bar(style(), |ui| {
//!     ui.bar_menu("Edit", style(), |ui| {
//!         if ui.menu_item("Copy", MenuItem::DEFAULT.keys("Ctrl+C")) { copy(app) }
//!         ui.menu_check("Show grid", &mut app.grid, MenuItem::DEFAULT);
//!         ui.menu_line();
//!         ui.submenu("Export", MenuItem::DEFAULT, |ui| {
//!             if ui.menu_item("PNG", MenuItem::DEFAULT) { export(app) }
//!         });
//!     });
//! });
//! ```
//! The keys of an item work while its menu is closed too: those in a bar everywhere, others while the focus is in the
//! node the menu belongs to. For that the body runs then as well, so nothing but menu things should be in it, and
//! what's expensive to find out should wait for [`Ui::menu_is_open`].

use crate::*;

/// What a menu remembers while it's open.
#[derive(Clone, Debug)]
pub(crate) struct MenuLevel {
    pub(crate) id: u64,
    pub(crate) seen: u64,
    /// The item whose submenu is open, and that submenu
    pub(crate) sub: u64,
    pub(crate) sub_menu: u64,
    /// It was opened with a key, so the first item in it gets the focus
    pub(crate) sub_by_keyboard: bool,
    /// An item with a submenu under the pointer, and when that opens
    pub(crate) next: u64,
    pub(crate) next_at: f64,
    /// Where the pointer was when it was last looked at. Only when it moves it counts, not when something moves below it.
    pub(crate) at: Vec2,
    /// Until then the pointer may be on its way to the submenu
    pub(crate) aims_until: f64,
    /// Room for icons and checkmarks
    pub(crate) has_marks: bool,
    /// From this pass, like what follows
    pub(crate) items: Vec<MenuEntry>,
    /// The one under the pointer
    pub(crate) over: u64,
    pub(crate) marks: bool,
}

impl MenuLevel {
    pub(crate) fn new(id: u64, seen: u64, at: Vec2) -> Self {
        Self {
            id,
            seen,
            sub: 0,
            sub_menu: 0,
            sub_by_keyboard: false,
            next: 0,
            next_at: 0.0,
            at,
            aims_until: 0.0,
            has_marks: false,
            items: Vec::new(),
            over: 0,
            marks: false,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct MenuEntry {
    pub(crate) id: u64,
    pub(crate) name: Str,
    pub(crate) has_sub: bool,
}

impl Names for Vec<MenuEntry> {
    fn count(&self) -> usize {
        self.len()
    }

    fn name(&self, i: usize) -> &str {
        &self[i].name
    }
}

/// A menu whose items are being declared.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MenuSpot {
    /// Index in [`Floats::menus`], or `None` when it's closed and only listens for keys
    pub(crate) level: Option<usize>,
    /// The node the keys belong to
    pub(crate) owner: u64,
    /// Something was chosen
    pub(crate) done: bool,
}

impl MenuSpot {
    pub(crate) fn new(level: Option<usize>, owner: u64) -> Self {
        Self { level, owner, done: false }
    }
}

defaults! {
    /// What a menu bar remembers, and what it collects while it's declared.
    #[derive(Clone, Debug)]
    pub(crate) struct Bar {
        pub(crate) id: u64 = 0,
        pub(crate) seen: u64 = 0,
        pub(crate) at: Vec2 = Vec2::DEFAULT,
        /// What had the focus before Alt or F10 took it, 0 when nothing did
        pub(crate) back: Option<u64> = None,
        pub(crate) items: Vec<u64> = Vec::new(),
        /// The letters that are taken with Alt
        pub(crate) letters: String = String::new(),
        pub(crate) chosen: bool = false,
    }
}

/// Seconds the pointer has to stay on an item before its submenu opens
pub(crate) const SUBMENU_WAIT: f64 = 0.12;

/// How long the pointer may take from one place to the next on its way to a submenu, across other items
pub(crate) const SUBMENU_AIM: f64 = 0.3;

options! {
    #[derive(Clone, Debug)]
    pub struct MenuItem {
        /// An SVG path, see [`Ui::icon`]
        pub icon: Str = Str::EMPTY,
        /// `"Ctrl+S"`, see [`Ui::shortcut`]
        pub keys: Str = Str::EMPTY,
        pub checked: Checked = Checked::None,
        pub disabled: bool = false,
        pub tone: Tone = Tone::Plain,
        pub style: Style = Style::DEFAULT,
    }
}

/// What became of an open menu in this pass: Escape or Left went back from it, a press was somewhere else, or something
/// in it was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuEnd {
    Stays,
    Back,
    Outside,
    Chosen,
}

/// A menu that [`Ui::start_menu`] opened, for [`Ui::end_menu`].
#[derive(Clone, Copy)]
struct OpenMenu {
    level: usize,
    id: u64,
    /// The first one, not a submenu
    root: bool,
    appears: bool,
    by_keyboard: bool,
}

impl Ui {
    /// A menu next to the open node or `anchor`, for when the app keeps whether it's open. `Some` when it should close, which
    /// is [`Closed::Called`] after something in it was chosen.
    /// Mostly [`Ui::menu_button`], [`Ui::context_menu`] or [`Ui::menu_bar`] is simpler.
    pub fn menu(&mut self, open: bool, mut how: Popover, body: impl FnOnce(&mut Ui)) -> Option<Closed> {
        if !open {
            let owner = self.id();
            if self.focus_within() {
                self.listen_for_keys(owner, body);
            }
            return None;
        }
        let by_keyboard = self.input.by_keyboard;
        how.style.modal = true;
        let menu = self.start_menu(how, true, by_keyboard);
        body(self);
        match self.end_menu(menu) {
            MenuEnd::Stays => None,
            MenuEnd::Back => Some(Closed::Escape),
            MenuEnd::Outside => Some(Closed::Outside),
            MenuEnd::Chosen => Some(Closed::Called),
        }
    }

    /// A button that opens a menu.
    pub fn menu_button(&mut self, label: &str, style: Style, body: impl FnOnce(&mut Ui)) {
        let (id, open) = self.start_menu_button(label, style);
        if open {
            let by_keyboard = self.floats.opened.by_keyboard;
            let style = Style { label: label.into(), modal: true, ..Style::DEFAULT };
            let menu = self.start_menu(Popover { style, ..Popover::DEFAULT }, true, by_keyboard);
            body(self);
            if self.end_menu(menu) != MenuEnd::Stays {
                self.close_for(id);
            }
        } else if self.focus_within() {
            self.listen_for_keys(id, body);
        }
        self.shut();
    }

    /// The button, which stays open, with its id and whether its menu is there.
    fn start_menu_button(&mut self, label: &str, style: Style) -> (u64, bool) {
        let t = self.theme;
        let c = t.colors(style.tone);
        let base = Style {
            flow: Flow::Row,
            align: Align::Center,
            justify: Justify::Center,
            gap: 6.0,
            pad_x: 12.0,
            h: Len::Px(t.height(self.text_size(style.size))),
            role: Role::Button,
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
        let id = self.id();
        if self.clicked() || (self.focused() && self.shortcut("Alt+Down")) {
            let by_keyboard = self.input.by_keyboard;
            self.open_for(id, Opened { by_keyboard, ..Opened::DEFAULT });
        }
        let open = self.is_open_for(id);
        self.describe_open(open);
        if !label.is_empty() {
            self.text(label, Style { nowrap: true, ..Style::DEFAULT });
        }
        self.menu_mark(DOWN_ICON, 12.0);
        (id, open)
    }

    fn describe_open(&mut self, open: bool) {
        let expanded = if open { Expanded::Open } else { Expanded::Closed };
        self.describe(Meaning { expanded, ..Meaning::DEFAULT });
    }

    /// A menu for the open node, at the pointer after a right click in it, or next to what has the focus with the menu key
    /// or Shift+F10.
    pub fn context_menu(&mut self, mut how: Popover, body: impl FnOnce(&mut Ui)) {
        let owner = self.id();
        if !self.context_menu_opens(owner) {
            if self.focus_within() {
                self.listen_for_keys(owner, body);
            }
            return;
        }
        let Opened { at, by_keyboard, .. } = self.floats.opened;
        how.style.left = at.x;
        how.style.top = at.y;
        how.style.modal = true;
        let menu = self.start_menu(how, true, by_keyboard);
        body(self);
        if self.end_menu(menu) != MenuEnd::Stays {
            self.close_for(owner);
        }
    }

    /// Whether the menu of the open node is there, after what opens it.
    fn context_menu_opens(&mut self, owner: u64) -> bool {
        if self.right_clicked() {
            let at = self.pointer();
            self.open_for(owner, Opened { at, ..Opened::DEFAULT });
        }
        if self.is_open_for(owner) {
            return true;
        }
        let shift_f10 = Shortcut { key: Key::F10, mods: Mods { shift: true, ..Mods::DEFAULT } };
        if !self.focus_within() || !(self.plain_key(Key::Menu) || self.shortcut_of(shift_f10)) {
            return false;
        }
        let r = self.rect_of(self.focus).unwrap_or(Rect::DEFAULT);
        self.open_for(owner, Opened { at: vec2(r.x + 8.0, r.bottom()), by_keyboard: true, ..Opened::DEFAULT });
        true
    }

    /// Whether the menu that's being declared can be seen. Its body also runs for the keys of its items.
    pub fn menu_is_open(&self) -> bool {
        self.floats.in_menus.last().is_some_and(|spot| spot.level.is_some())
    }

    /// What's being declared is in a menu that only listens for keys.
    fn in_closed_menu(&self) -> bool {
        self.floats.in_menus.last().is_some_and(|spot| spot.level.is_none())
    }

    /// Something to choose. True when it was chosen or its keys were pressed, and the menu closes.
    pub fn menu_item(&mut self, label: &str, how: MenuItem) -> bool {
        let disabled = how.disabled || how.style.disabled;
        let keys = if how.keys.is_empty() { None } else { Shortcut::parse(&how.keys) };
        assert!(how.keys.is_empty() || keys.is_some(), "not a shortcut: {}", how.keys);
        // The node keys belong to while a menu is declared
        let owner = self.floats.in_menus.last().map(|spot| spot.owner);
        let fired = match (keys, owner) {
            (Some(keys), Some(owner)) if !disabled => self.shortcut_on(owner, keys),
            _ => false,
        };
        if self.in_closed_menu() {
            return fired;
        }
        self.start_item(label, how, false);
        let clicked = self.clicked();
        self.shut();
        if !(fired || clicked) {
            return false;
        }
        self.menu_done();
        true
    }

    /// An item that switches something on and off. True when it changed.
    pub fn menu_check(&mut self, label: &str, on: &mut bool, mut how: MenuItem) -> bool {
        how.checked = if *on { Checked::On } else { Checked::Off };
        if !self.menu_item(label, how) {
            return false;
        }
        *on = !*on;
        true
    }

    /// A line between items.
    pub fn menu_line(&mut self) {
        if self.in_closed_menu() {
            return;
        }
        let bg = self.theme.line;
        self.col(Style { role: Role::Separator, pad_y: 4.0, ..Style::DEFAULT }, |ui| {
            ui.block(Style { h: Len::Px(1.0), bg, ..Style::DEFAULT });
        });
    }

    /// A heading over some items.
    pub fn menu_title(&mut self, text: &str) {
        if self.in_closed_menu() {
            return;
        }
        let t = self.theme;
        let style = Style {
            fg: t.muted,
            size: t.size - 2.0,
            weight: Weight::Semibold,
            pad_x: 8.0,
            pad_t: 6.0,
            pad_b: 2.0,
            nowrap: true,
            ..Style::DEFAULT
        };
        self.text(text, style);
    }

    /// An item that opens another menu beside it.
    pub fn submenu(&mut self, label: &str, how: MenuItem, body: impl FnOnce(&mut Ui)) {
        let disabled = how.disabled || how.style.disabled;
        let Some(level) = self.floats.in_menus.last().and_then(|spot| spot.level) else {
            // Whoever listens for the keys around it does so for these too
            if !disabled {
                body(self);
            }
            return;
        };
        let menu = self.start_submenu(level, label, how, disabled);
        if let Some(menu) = menu {
            body(self);
            self.end_submenu(level, menu);
        }
        self.shut();
    }

    /// The item, which stays open, and the menu beside it if that's there.
    fn start_submenu(&mut self, level: usize, label: &str, how: MenuItem, disabled: bool) -> Option<OpenMenu> {
        self.start_item(label, how, true);
        let id = self.id();
        if self.clicked() {
            self.floats.menus[level].sub = id;
            self.floats.menus[level].sub_by_keyboard = self.input.by_keyboard;
        }
        let open = self.floats.menus[level].sub == id && !disabled;
        self.describe_open(open);
        if !open {
            return None;
        }
        let by_keyboard = self.floats.menus[level].sub_by_keyboard;
        // So that the first items stand next to each other
        let style = Style { label: label.into(), top: -5.0, offset: 2.0, ..Style::DEFAULT };
        Some(self.start_menu(Popover { place: Place::RightOf, style, ..Popover::DEFAULT }, false, by_keyboard))
    }

    fn end_submenu(&mut self, level: usize, menu: OpenMenu) {
        let end = self.end_menu(menu);
        self.floats.menus[level].sub_menu = menu.id;
        match end {
            MenuEnd::Stays => {}
            MenuEnd::Back => {
                self.floats.menus[level].sub = 0;
                self.set_focus(self.id());
                self.declare_again();
            }
            MenuEnd::Outside | MenuEnd::Chosen => self.menu_done(),
        }
    }

    /// Closes the menu that's being declared after this pass.
    fn menu_done(&mut self) {
        if let Some(spot) = self.floats.in_menus.last_mut() {
            spot.done = true;
        }
    }

    /// Runs the body of a closed menu for the keys of its items. What else is in there goes into a box nobody can see.
    pub(crate) fn listen_for_keys(&mut self, owner: u64, body: impl FnOnce(&mut Ui)) {
        self.start(Style {
            key: Str::from_static("keys"),
            place: Place::Absolute,
            left: 0.0,
            top: 0.0,
            w: Len::Px(0.0),
            h: Len::Px(0.0),
            clip: true,
            opacity: 0.0,
            ghost: true,
            disabled: true,
            ..Style::DEFAULT
        });
        self.floats.in_menus.push(MenuSpot::new(None, owner));
        body(self);
        self.floats.in_menus.pop();
        self.shut();
    }

    /// Starts the row of an item and declares what's in it. The highlight is the focus: the pointer moves it as well, so
    /// there's never one for the pointer and another one for the keyboard.
    fn start_item(&mut self, label: &str, how: MenuItem, has_sub: bool) {
        let t = self.theme;
        let MenuItem { icon, keys, checked, disabled, tone, style } = how;
        let size = self.text_size(style.size);
        let level = self.floats.in_menus.last().and_then(|spot| spot.level);
        let name = Str::from(label);
        let base = Style {
            role: Role::MenuItem,
            label: name.clone(),
            flow: Flow::Row,
            align: Align::Center,
            gap: 8.0,
            pad_x: 8.0,
            h: Len::Px(t.height(size) - 4.0),
            radius: (t.radius - 3.0).max(0.0),
            fg: t.of(tone),
            disabled,
            pressable: true,
            focusable: true,
            motion: Motion::None,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        let off = s.disabled;
        let n = self.start(s) as usize;
        let id = self.id();
        let mut lit = self.focused();
        let mut has_marks = false;
        if let Some(level) = level {
            let hovered = self.hovered();
            let menu = &mut self.floats.menus[level];
            lit |= menu.sub == id;
            if hovered {
                menu.over = id;
            }
            if !off {
                menu.items.push(MenuEntry { id, name, has_sub });
            }
            menu.marks |= !icon.is_empty() || checked != Checked::None;
            has_marks = menu.has_marks;
        }
        if lit && !off {
            self.nodes[n].style.bg = t.hover;
        }
        if checked != Checked::None {
            self.describe(Meaning { checked, ..Meaning::DEFAULT });
        }
        if has_marks {
            self.row(Style { w: Len::Px(16.0), h: Len::Px(16.0), ..Style::DEFAULT }, |ui| match checked {
                Checked::On => ui.menu_mark(TICK_ICON, 16.0),
                Checked::Mixed => ui.menu_mark(DASH_ICON, 16.0),
                _ if !icon.is_empty() => ui.menu_mark(&icon, 16.0),
                _ => {}
            });
        }
        self.text(label, Style { nowrap: true, lines: 1, w: Len::Fill, ..Style::DEFAULT });
        if !keys.is_empty() {
            self.text(&keys, Style { fg: t.muted, size: size - 1.0, nowrap: true, pad_l: 16.0, ..Style::DEFAULT });
        }
        if has_sub {
            self.menu_mark(RIGHT_ICON, 12.0);
        }
    }

    /// Opens the menu itself. What's declared until [`Ui::end_menu`] is in it.
    fn start_menu(&mut self, how: Popover, root: bool, by_keyboard: bool) -> OpenMenu {
        let Popover { place, align, anchor, arrow, style } = how;
        let base = Style {
            key: Str::from_static("menu"),
            role: Role::Menu,
            place,
            anchor,
            self_align: Some(align),
            min_w: 140.0,
            max_w: 420.0,
            pad: 4.0,
            scroll_y: true,
            focusable: true,
            arrows: Arrows::Y,
            ..self.panel_style()
        };
        let appears = self.start_float(self.dress(base, style), arrow);
        let id = self.id();
        let level = self.menu_level(id);
        self.floats.in_menus.push(MenuSpot::new(Some(level), id));
        if appears {
            self.floats.typed.text.clear();
            if root || by_keyboard {
                self.set_focus(id);
            }
        }
        OpenMenu { level, id, root, appears, by_keyboard }
    }

    /// Closes the node of a menu, and moves the focus and submenus by pointer and keyboard.
    fn end_menu(&mut self, menu: OpenMenu) -> MenuEnd {
        let OpenMenu { level, id, root, appears, by_keyboard } = menu;
        let mut done = self.take_close();
        if let Some(spot) = self.floats.in_menus.pop() {
            done |= spot.done;
        }
        // Opened by a key, the first item is ready to be chosen
        if appears
            && by_keyboard
            && let Some(first) = self.floats.menus[level].items.first()
        {
            self.set_focus(first.id);
        }
        let menu = &mut self.floats.menus[level];
        if menu.marks != menu.has_marks {
            menu.has_marks = menu.marks;
            self.declare_again();
        }
        self.menu_pointer(level);
        let back = self.menu_keys(level, id, root);
        // Submenus are in the first menu, so a press in one isn't outside of it
        self.wants_input(if root { ASK_ESCAPE | ASK_OUTSIDE } else { ASK_ESCAPE });
        let Signals { escaped, outside, .. } = self.signals();
        self.used(escaped || outside);
        self.shut();
        if done {
            MenuEnd::Chosen
        } else if back || escaped {
            MenuEnd::Back
        } else if outside {
            MenuEnd::Outside
        } else {
            MenuEnd::Stays
        }
    }

    /// The memory of an open menu, new when it wasn't open in the last pass.
    fn menu_level(&mut self, id: u64) -> usize {
        let at = self.pointer();
        let frame = self.frame;
        let menus = &mut self.floats.menus;
        let found = menus.iter().position(|m| m.id == id);
        // Those of menus that are closed can be used again
        let i = found.or_else(|| menus.iter().position(|m| m.seen + 1 < frame)).unwrap_or(menus.len());
        if i == menus.len() {
            menus.push(MenuLevel::new(id, frame, at));
        }
        let menu = &mut menus[i];
        if menu.id != id || menu.seen + 1 < frame {
            *menu = MenuLevel::new(id, frame, at);
        }
        menu.seen = frame;
        menu.items.clear();
        menu.over = 0;
        menu.marks = false;
        i
    }

    /// The item under the pointer gets the focus and, after a moment, opens its submenu. Another submenu closes, unless the
    /// pointer is on its way there: then it may cross other items.
    fn menu_pointer(&mut self, level: usize) {
        let at = self.pointer();
        let now = self.now;
        let menu = &mut self.floats.menus[level];
        let was = std::mem::replace(&mut menu.at, at);
        let moved = at != was;
        let MenuLevel { over, sub, sub_menu, .. } = *menu;
        if over == 0 {
            menu.next = 0;
            return;
        }
        if over == sub {
            // On its item or already inside
            menu.next = 0;
            menu.aims_until = 0.0;
            let inside = self.input.signals.get(&sub_menu).is_some_and(|s| s.hovered);
            if moved && !inside {
                self.set_focus(over);
            }
            return;
        }
        let mut waited = false;
        if sub != 0 {
            if moved && self.goes_to(was, at, sub_menu) {
                self.floats.menus[level].aims_until = now + SUBMENU_AIM;
            }
            let until = self.floats.menus[level].aims_until;
            if now < until {
                self.wake_in(until - now);
                return;
            }
            waited = until > 0.0;
            self.floats.menus[level].aims_until = 0.0;
        }
        if moved || waited {
            let has_sub = self.floats.menus[level].items.iter().find(|e| e.id == over).map(|e| e.has_sub);
            if has_sub.is_some() {
                self.set_focus(over);
            }
            if sub != 0 {
                self.floats.menus[level].sub = 0;
                self.declare_again();
            }
            let menu = &mut self.floats.menus[level];
            if has_sub != Some(true) {
                menu.next = 0;
            } else if menu.next != over {
                menu.next = over;
                menu.next_at = now + SUBMENU_WAIT;
            }
        }
        let menu = &mut self.floats.menus[level];
        if menu.next == over {
            let left = menu.next_at - now;
            if left > 0.0 {
                self.wake_in(left);
            } else {
                menu.next = 0;
                menu.sub = over;
                menu.sub_by_keyboard = false;
                self.declare_again();
            }
        }
    }

    /// Going from `was` to `at` leads to the near side of the node `to`.
    fn goes_to(&mut self, was: Vec2, at: Vec2, to: u64) -> bool {
        let Some(r) = self.rect_of(to) else { return false };
        let side = if r.center().x > was.x { r.x } else { r.right() };
        in_triangle(at, was, vec2(side, r.y - 8.0), vec2(side, r.bottom() + 8.0))
    }

    /// Arrows, Home, End and typing in the open node, a menu. True when Left goes back to the menu around it.
    fn menu_keys(&mut self, level: usize, id: u64, root: bool) -> bool {
        self.input.read_focus = true;
        let focus = self.focus;
        let items = &self.floats.menus[level].items;
        let count = items.len();
        let found = items.iter().position(|e| e.id == focus);
        // Keys belong to the innermost menu with the focus
        if found.is_none() && focus != id {
            return false;
        }
        let opens = found.is_some_and(|i| items[i].has_sub);
        let at = found.unwrap_or(count);
        let last = count.max(1) - 1;
        let mut to = count;
        if self.plain_key(Key::Down) {
            to = if at + 1 >= count { 0 } else { at + 1 };
        }
        if self.plain_key(Key::Up) {
            to = if at == 0 || at == count { last } else { at - 1 };
        }
        if self.plain_key(Key::Home) {
            to = 0;
        }
        if self.plain_key(Key::End) {
            to = last;
        }
        if self.take_typed(id) {
            let hit = find_typed(&self.floats.menus[level].items, at, &self.floats.typed.text);
            if hit < count {
                to = hit;
            }
        }
        if to < count {
            self.set_focus(self.floats.menus[level].items[to].id);
            let menu = &mut self.floats.menus[level];
            // Whatever the pointer was about to do
            menu.next = 0;
            if menu.sub != 0 {
                menu.sub = 0;
                self.declare_again();
            }
        }
        if opens && self.plain_key(Key::Right) {
            let menu = &mut self.floats.menus[level];
            menu.sub = focus;
            menu.sub_by_keyboard = true;
            // It may be open already, because the pointer is there
            let sub_menu = menu.sub_menu;
            if sub_menu != 0 {
                self.focus_first_in(sub_menu);
            }
            self.declare_again();
        }
        !root && self.plain_key(Key::Left)
    }

    /// Gives the focus to the first item of an open menu.
    fn focus_first_in(&mut self, menu: u64) {
        if let Some(menu) = self.floats.menus.iter().find(|m| m.id == menu)
            && menu.seen == self.frame
            && let Some(first) = menu.items.first()
        {
            self.set_focus(first.id);
        }
    }
}

pub(crate) fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let x = turn_of(a, b, p);
    let y = turn_of(b, c, p);
    let z = turn_of(c, a, p);
    (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
}

/// Which side of the line from `a` to `b` a point is on.
fn turn_of(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

/// The first letter or digit of `label` that isn't in `taken`, or its length when there's none.
pub(crate) fn free_letter(label: &str, taken: &str) -> usize {
    // Other bytes may be a part of a letter
    label
        .bytes()
        .position(|c| c.is_ascii_alphanumeric() && !taken.bytes().any(|t| t.eq_ignore_ascii_case(&c)))
        .unwrap_or(label.len())
}

impl Ui {
    /// A small picture in a menu, in the color of the text.
    pub(crate) fn menu_mark(&mut self, svg: &str, size: f32) {
        self.icon(svg, Style { w: Len::Px(size), h: Len::Px(size), ..Style::DEFAULT });
    }
}

pub(crate) const TICK_ICON: &str = "M4.6 12.9L6 11.5l3.5 3.5L18 6.5l1.4 1.4-9.9 9.9z";

pub(crate) const DASH_ICON: &str = "M6 11h12v2H6z";

pub(crate) const RIGHT_ICON: &str = "M9.4 5.6L15.8 12l-6.4 6.4L8 17l5-5-5-5z";

pub(crate) const DOWN_ICON: &str = "M5.6 9.4L7 8l5 5 5-5 1.4 1.4L12 15.8z";

impl Ui {
    /// A row of menus, see [`Ui::bar_menu`]. Alt or F10 goes there and back, Alt with an underlined letter opens a menu.
    pub fn menu_bar(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        self.start_menu_bar(style);
        body(self);
        self.floats.bar.at = self.pointer();
        self.bar_keys();
        self.shut();
    }

    fn start_menu_bar(&mut self, style: Style) {
        let base = Style {
            key: Str::from_static("menubar"),
            role: Role::Menu,
            label: Str::from_static("Menu"),
            flow: Flow::Row,
            align: Align::Center,
            arrows: Arrows::X,
            ..Style::DEFAULT
        };
        self.start(self.dress(base, style));
        let id = self.id();
        let at = self.pointer();
        let bar = &mut self.floats.bar;
        if bar.id != id || bar.seen + 1 < self.frame {
            *bar = Bar { id, at, ..Bar::DEFAULT };
        }
        bar.seen = self.frame;
        bar.items.clear();
        bar.letters.clear();
        bar.chosen = false;
    }

    fn bar_keys(&mut self) {
        let count = self.floats.bar.items.len();
        if count == 0 {
            return;
        }
        let owner = self.floats.opened.owner;
        if let Some(open) = self.floats.bar.items.iter().position(|&i| i == owner) {
            // Submenus and items with one take these first
            let mut to = open;
            if self.plain_key(Key::Right) {
                to = (open + 1) % count;
            }
            if self.plain_key(Key::Left) {
                to = (open + count - 1) % count;
            }
            if to != open {
                let next = self.floats.bar.items[to];
                let bar = self.id();
                self.open_for(next, Opened { by_keyboard: true, bar, ..Opened::DEFAULT });
            }
            return;
        }
        let inside = self.focus_within();
        let mut leaves = self.floats.bar.chosen;
        if inside && self.plain_key(Key::Escape) {
            leaves = true;
        }
        if self.used(self.input.alt_tapped) || self.plain_key(Key::F10) {
            if inside {
                leaves = true;
            } else {
                self.floats.bar.back = Some(self.focus);
                self.set_focus(self.floats.bar.items[0]);
            }
        }
        if !leaves {
            return;
        }
        if let Some(back) = self.floats.bar.back.take()
            && inside
        {
            self.set_focus(back);
        }
    }

    /// A menu in a bar.
    pub fn bar_menu(&mut self, label: &str, style: Style, body: impl FnOnce(&mut Ui)) {
        let Some((id, open)) = self.start_bar_menu(label, style) else { return };
        if open {
            let by_keyboard = self.floats.opened.by_keyboard;
            // Not modal, so the pointer can go on to the next menu
            let style = Style { label: label.into(), ..Style::DEFAULT };
            let menu = self.start_menu(Popover { style, ..Popover::DEFAULT }, true, by_keyboard);
            body(self);
            let end = self.end_menu(menu);
            if end != MenuEnd::Stays {
                self.close_for(id);
            }
            // Escape goes back to the bar
            if matches!(end, MenuEnd::Outside | MenuEnd::Chosen) {
                self.floats.bar.chosen = true;
            }
        } else {
            self.listen_for_keys(self.floats.bar.id, body);
        }
        self.shut();
    }

    /// The entry in the bar, which stays open, with its id and whether its menu is there. `None` for one that's disabled.
    fn start_bar_menu(&mut self, label: &str, style: Style) -> Option<(u64, bool)> {
        let t = self.theme;
        let c = t.colors(Tone::Quiet);
        let base = Style {
            role: Role::MenuItem,
            label: label.into(),
            flow: Flow::Row,
            align: Align::Center,
            pad_x: 10.0,
            h: Len::Px(t.height(self.text_size(style.size)) - 4.0),
            radius: (t.radius - 3.0).max(0.0),
            bg: c.bg,
            fg: c.fg,
            hover: Look { bg: c.hover, ..Look::DEFAULT },
            focus: t.ring_look(),
            pressable: true,
            focusable: true,
            keep_focus: true,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        let off = s.disabled;
        let n = self.start(s) as usize;
        let id = self.id();
        let one_line = Style { nowrap: true, ..Style::DEFAULT };
        if off {
            self.text(label, one_line);
            self.shut();
            return None;
        }
        self.floats.bar.items.push(id);
        let bar = self.floats.bar.id;
        let at = free_letter(label, &self.floats.bar.letters);
        let letter = label.get(at..at + 1);
        if let Some(letter) = letter {
            self.floats.bar.letters.push_str(letter);
        }

        // Like the system's, it opens when the button goes down
        let pressed = self.press_started();
        let clicked = self.clicked() && self.input.by_keyboard;
        let down = self.focused() && self.plain_key(Key::Down);
        let called = letter.and_then(Shortcut::parse).is_some_and(|Shortcut { key, .. }| {
            self.shortcut_on(bar, Shortcut { key, mods: Mods { alt: true, ..Mods::DEFAULT } })
        });
        if pressed || clicked || down || called {
            self.open_for(id, Opened { by_keyboard: !pressed, bar, ..Opened::DEFAULT });
        }
        let other = self.floats.opened;
        let beside = other.bar == bar && other.owner != id && other.owner != 0 && other.seen + 1 >= self.frame;
        if self.hovered() && beside && self.pointer() != self.floats.bar.at {
            self.open_for(id, Opened { bar, ..Opened::DEFAULT });
        }

        let open = self.is_open_for(id);
        self.describe_open(open);
        if open {
            self.nodes[n].style.bg = c.press;
        }
        let shown = self.mods().alt || (self.focus_shown && self.input.focus_path.contains(&bar));
        if let Some(letter) = letter
            && shown
        {
            self.rich(one_line, |p| {
                p.text(&label[..at], Span::DEFAULT);
                p.text(letter, Span { underline: true, ..Span::DEFAULT });
                p.text(&label[at + 1..], Span::DEFAULT);
            });
        } else {
            self.text(label, one_line);
        }
        Some((id, open))
    }
}

#[cfg(test)]
mod tests;
