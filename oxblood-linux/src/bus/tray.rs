//! The icon next to the clock and its menu. The app only offers them, by the rules that KDE made (StatusNotifierItem
//! and dbusmenu): the desktop asks for the picture and the items, draws both and says what was pressed. Only in the
//! program when the app calls [`Desk::tray`]. GNOME needs an extension for it.

use super::desk::{Desk, Event, Heard, Part, owner_changed, owner_rule};
use super::message::{CALL, F_MEMBER, F_PATH, Message, Route};
use super::value::Writer;
use crate::wayland::program_name;
use oxblood_core::Answer;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM_PATH: &str = "/StatusNotifierItem";
const ITEM_INTERFACE: &str = "org.kde.StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";

/// Straight RGBA, 4 bytes for each pixel.
#[derive(Clone, Debug, Default)]
pub struct Icon {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub(super) struct Tray {
    pub key: String,
    /// The program's name. Desktops remember by it which icons the user wants to see.
    pub id: String,
    pub tip: String,
    /// Those of the menu, where an empty one is a line
    pub items: Vec<String>,
    pub icon: Icon,
    /// Counts the changes of the menu
    pub revision: u32,
}

impl Desk {
    /// Puts an icon next to the clock, or changes it. `items` are its menu, an empty one is a line and a `&` before a
    /// letter makes it the key for the item. A click counts as the first of them, so that should be what people want
    /// most, like opening the window. The answers are [`Answer::Item`] to `key`.
    pub fn tray(&mut self, key: &str, tip: &str, items: &[&str], icon: Icon) {
        if !self.is_open() {
            return;
        }
        let before = self.tray.as_ref().map(|part| part.memory.revision);
        let revision = before.unwrap_or(0) + 1;
        let memory = Tray {
            key: key.to_owned(),
            id: program_name(),
            tip: tip.to_owned(),
            items: items.iter().map(|&item| item.to_owned()).collect(),
            icon,
            revision,
        };
        self.tray = Some(Part { hear, memory });
        if before.is_none() {
            let mut w = Writer::new();
            w.text(&self.tray_name());
            w.uint(4);
            self.bus_call("RequestName", "su", &w);
            self.listen(&owner_rule(WATCHER));
            self.show_tray();
            return;
        }
        for member in ["NewIcon", "NewToolTip", "NewTitle"] {
            let what = Route { path: ITEM_PATH, interface: ITEM_INTERFACE, member, ..Route::EMPTY };
            self.signal(what, "", &Writer::new());
        }
        let mut w = Writer::new();
        w.uint(revision);
        // All of it
        w.int(0);
        let interface = "com.canonical.dbusmenu";
        self.signal(Route { path: MENU_PATH, interface, member: "LayoutUpdated", ..Route::EMPTY }, "ui", &w);
    }

    /// Takes the icon away. That also happens when the window closes.
    pub fn no_tray(&mut self) {
        if !self.is_open() || self.tray.take().is_none() {
            return;
        }
        self.stop_listening(&owner_rule(WATCHER));
        let mut w = Writer::new();
        w.text(&self.tray_name());
        self.bus_call("ReleaseName", "s", &w);
    }

    /// Different for every window of every program.
    fn tray_name(&self) -> String {
        format!("{ITEM_INTERFACE}-{}-{}", std::process::id(), self.number)
    }

    /// Tells the desktop's list of icons about this one.
    fn show_tray(&mut self) {
        let mut w = Writer::new();
        w.text(&self.tray_name());
        let what = Route {
            path: "/StatusNotifierWatcher",
            interface: WATCHER,
            member: "RegisterStatusNotifierItem",
            to: WATCHER,
            ..Route::EMPTY
        };
        self.call(what, "s", &w);
    }
}

fn hear(desk: &mut Desk, heard: Heard<'_>) -> bool {
    match heard {
        Heard::Strange(m) => {
            desk.refuse(m);
            true
        }
        Heard::Message(m) => {
            let Some(part) = desk.tray.take() else { return false };
            let mine = hear_tray(desk, &part.memory, m);
            desk.tray = Some(part);
            mine
        }
        Heard::Lost | Heard::Time => false,
    }
}

fn hear_tray(desk: &mut Desk, t: &Tray, m: &Message<'_>) -> bool {
    // The list starts, or starts again
    if owner_changed(m, WATCHER) == Some(true) {
        desk.show_tray();
    }
    let path = m.field(F_PATH);
    if m.kind != CALL || (path != ITEM_PATH && path != MENU_PATH) {
        return false;
    }
    let mut r = m.body.clone();
    let mut w = Writer::new();
    // Both have properties
    let menu = path == MENU_PATH;
    let property = |w: &mut Writer, name: &str| if menu { w.menu_property(name) } else { w.item_property(t, name) };
    let signature = match &*m.field(F_MEMBER) {
        "GetAll" => {
            let all = w.open(8);
            for name in if menu { MENU_NAMES } else { ITEM_NAMES } {
                w.align(8);
                w.text(name);
                property(&mut w, name);
            }
            w.close(all);
            "a{sv}"
        }
        "Get" => {
            r.text();
            if !property(&mut w, &r.text()) {
                return false;
            }
            "v"
        }
        // Where the pointer is doesn't matter to us
        "Activate" => {
            press_tray(desk, t, 1);
            ""
        }
        "SecondaryActivate" | "ContextMenu" | "Scroll" => "",
        // Comes right before the press it's for
        "ProvideXdgActivationToken" => {
            desk.tell(Event::Token { token: r.text().into_owned(), now: false });
            ""
        }
        "GetLayout" => {
            let (parent, depth) = (r.int(), r.int());
            w.uint(t.revision);
            w.menu_node(t, parent, depth != 0);
            "u(ia{sv}av)"
        }
        "GetGroupProperties" => {
            let mut ids = Vec::new();
            let end = r.open(4);
            while r.more(end) {
                ids.push(r.int());
            }
            // None means all
            if ids.is_empty() {
                ids.extend(0..=t.items.len() as i32);
            }
            let all = w.open(8);
            for id in ids {
                w.align(8);
                w.int(id);
                w.menu_looks(t, id);
            }
            w.close(all);
            "a(ia{sv})"
        }
        "Event" => {
            let id = r.int();
            if r.text() == "clicked" {
                press_tray(desk, t, id);
            }
            ""
        }
        "EventGroup" => {
            let end = r.open(8);
            while r.more(end) {
                r.align(8);
                let id = r.int();
                let clicked = r.text() == "clicked";
                r.skip("vu");
                if clicked {
                    press_tray(desk, t, id);
                }
            }
            w.none();
            "ai"
        }
        // It's never late
        "AboutToShow" => {
            w.flag(false);
            "b"
        }
        "AboutToShowGroup" => {
            w.none();
            w.none();
            "aiai"
        }
        _ => return false,
    };
    desk.answer(m, signature, &w);
    true
}

/// `id` is the number in the menu, see [`Writer::menu_node`].
fn press_tray(desk: &mut Desk, t: &Tray, id: i32) {
    if let Some(item) = t.pressed(id) {
        desk.tell_answer(&t.key, Answer::Item(item));
    }
}

impl Tray {
    /// The item with this number in the menu, where they count from 1. Any program can send one, so it can be anything.
    fn item(&self, id: i32) -> Option<&str> {
        self.items.get(usize::try_from(id).ok()?.checked_sub(1)?).map(String::as_str)
    }

    /// Which item has this number, when it can be pressed.
    pub fn pressed(&self, id: i32) -> Option<u32> {
        self.item(id).filter(|item| !item.is_empty()).map(|_| id as u32 - 1)
    }
}

const ITEM_NAMES: &[&str] =
    &["Category", "Id", "Title", "Status", "WindowId", "IconName", "IconPixmap", "ToolTip", "ItemIsMenu", "Menu"];
const MENU_NAMES: &[&str] = &["Version", "TextDirection", "Status", "IconThemePath"];

impl Writer {
    /// Writes a property as a `v`. False when there's none with this name.
    fn menu_property(&mut self, name: &str) -> bool {
        match name {
            "Version" => {
                self.kind("u");
                self.uint(3);
            }
            "TextDirection" => self.text_value("ltr"),
            "Status" => self.text_value("normal"),
            "IconThemePath" => {
                self.kind("as");
                self.none();
            }
            _ => return false,
        }
        true
    }

    /// The same for the icon.
    pub(super) fn item_property(&mut self, t: &Tray, name: &str) -> bool {
        match name {
            "Category" => self.text_value("ApplicationStatus"),
            "Id" => self.text_value(&t.id),
            "Title" => self.text_value(&t.tip),
            "Status" => self.text_value("Active"),
            "WindowId" => {
                self.kind("i");
                self.int(0);
            }
            "ItemIsMenu" => {
                self.kind("b");
                self.flag(false);
            }
            "Menu" => {
                self.kind("o");
                self.text(MENU_PATH);
            }
            // One that every theme has, when the app has no picture
            "IconName" => self.text_value(if t.icon.rgba.is_empty() { "application-x-executable" } else { "" }),
            "IconPixmap" => {
                self.kind("a(iiay)");
                let all = self.open(8);
                self.icon(&t.icon);
                self.close(all);
            }
            "ToolTip" => {
                self.kind("(sa(iiay)ss)");
                self.align(8);
                self.text("");
                let none = self.open(8);
                self.close(none);
                self.text(&t.tip);
                self.text("");
            }
            _ => return false,
        }
        true
    }

    fn text_value(&mut self, text: &str) {
        self.kind("s");
        self.text(text);
    }

    /// An empty list of texts or numbers.
    fn none(&mut self) {
        self.uint(0);
    }

    /// `(iiay)`, with the alpha first.
    fn icon(&mut self, icon: &Icon) {
        if icon.w == 0 || icon.rgba.len() as u64 != u64::from(icon.w) * u64::from(icon.h) * 4 {
            return;
        }
        self.align(8);
        self.uint(icon.w);
        self.uint(icon.h);
        let pixels = self.open(1);
        for &[r, g, b, a] in icon.rgba.as_chunks().0 {
            self.bytes.extend([a, r, g, b]);
        }
        self.close(pixels);
    }

    /// `(ia{sv}av)`: a number, how it looks and what's in it. 0 is the menu itself, and its items count from 1.
    pub(super) fn menu_node(&mut self, t: &Tray, id: i32, with_items: bool) {
        self.align(8);
        self.int(id);
        self.menu_looks(t, id);
        let inside = self.open(1);
        if id == 0 && with_items {
            for i in 0..t.items.len() as i32 {
                self.kind("(ia{sv}av)");
                self.menu_node(t, i + 1, false);
            }
        }
        self.close(inside);
    }

    /// `a{sv}`. What's left out is as usual.
    fn menu_looks(&mut self, t: &Tray, id: i32) {
        let all = self.open(8);
        if id == 0 {
            self.entry("children-display", "s");
            self.text("submenu");
        } else if let Some(item) = t.item(id) {
            if item.is_empty() {
                self.entry("type", "s");
                self.text("separator");
            } else {
                self.entry("label", "s");
                self.text(&menu_label(item));
            }
        }
        self.close(all);
    }
}

/// Windows marks the key of an item with `&`, and this with `_`. Twice it's the character itself.
pub(super) fn menu_label(item: &str) -> String {
    item.replace('_', "__").replace("&&", "\0").replace('&', "_").replace('\0', "&")
}
