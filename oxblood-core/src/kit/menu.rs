//! Menus: next to a button, at the pointer, and in a bar.
//! ```ignore
//! ui.menu_bar { ui =>
//!     ui.bar_menu("Edit") { ui =>
//!         if ui.menu_item("Copy", keys: "Ctrl+C") { copy(mut app) }
//!         let _ = ui.menu_check("Show grid", mut app.grid)
//!         ui.menu_line()
//!         ui.submenu("Export") { ui => if ui.menu_item("PNG") { export(mut app) } }
//!     }
//! }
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
    pub(crate) name: String,
    pub(crate) has_sub: bool,
}

/// A menu whose items are being declared.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MenuSpot {
    /// Index in [`Floats::menus`], or [`NIL`] when it's closed and only listens for keys
    pub(crate) level: u32,
    /// The node the keys belong to
    pub(crate) owner: u64,
    /// Something was chosen
    pub(crate) done: bool,
}

impl MenuSpot {
    pub(crate) fn new(level: u32, owner: u64) -> Self {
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
        pub(crate) letters: Str = Str::EMPTY,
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

impl Ui {
    /// A menu next to the open node or `anchor`, for when the app keeps whether it's open. `.Some` when it should close, which
    /// is `.Called` after something in it was chosen.
    /// Mostly [`Ui::menu_button`], [`Ui::context_menu`] or [`Ui::menu_bar`] is simpler.
    pub fn menu(&mut self, open: bool, how: Popover, body: impl FnOnce(&mut Ui)) -> Option<Closed> {
        todo!()
    }

    /// A button that opens a menu.
    pub fn menu_button(&mut self, label: &str, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// A menu for the open node, at the pointer after a right click in it, or next to what has the focus with the menu key
    /// or Shift+F10.
    pub fn context_menu(&mut self, how: Popover, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// Whether the menu that's being declared can be seen. Its body also runs for the keys of its items.
    pub fn menu_is_open(&self) -> bool {
        todo!()
    }

    /// Something to choose. True when it was chosen or its keys were pressed, and the menu closes.
    pub fn menu_item(&mut self, label: &str, how: MenuItem) -> bool {
        todo!()
    }

    /// An item that switches something on and off. True when it changed.
    pub fn menu_check(&mut self, label: &str, on: &mut bool, how: MenuItem) -> bool {
        todo!()
    }

    /// A line between items.
    pub fn menu_line(&mut self) {
        todo!()
    }

    /// A heading over some items.
    pub fn menu_title(&mut self, text: &str) {
        todo!()
    }

    /// An item that opens another menu beside it.
    pub fn submenu(&mut self, label: &str, how: MenuItem, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// Runs the body of a closed menu for the keys of its items. What else is in there goes into a box nobody can see.
    pub(crate) fn listen_for_keys(&mut self, owner: u64, body: impl FnOnce(&mut Ui)) {
        todo!()
    }
}

pub(crate) fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    todo!()
}

/// The first letter or digit of `label` that isn't in `taken`, or its length when there's none.
pub(crate) fn free_letter(label: &str, taken: &str) -> usize {
    todo!()
}

impl Ui {
    /// A small picture in a menu, in the color of the text.
    pub(crate) fn menu_mark(&mut self, svg: &str, size: f32) {
        todo!()
    }
}

pub(crate) const TICK_ICON: &str = "M4.6 12.9L6 11.5l3.5 3.5L18 6.5l1.4 1.4-9.9 9.9z";

pub(crate) const DASH_ICON: &str = "M6 11h12v2H6z";

pub(crate) const RIGHT_ICON: &str = "M9.4 5.6L15.8 12l-6.4 6.4L8 17l5-5-5-5z";

pub(crate) const DOWN_ICON: &str = "M5.6 9.4L7 8l5 5 5-5 1.4 1.4L12 15.8z";

impl Ui {
    /// A row of menus, see [`Ui::bar_menu`]. Alt or F10 goes there and back, Alt with an underlined letter opens a menu.
    pub fn menu_bar(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// A menu in a bar.
    pub fn bar_menu(&mut self, label: &str, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }
}
