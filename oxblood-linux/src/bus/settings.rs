//! The desktop's theme and whether things may move, from the portal that every desktop has for its settings.

use super::desk::{Desk, Event, Heard, Part};
use super::message::{ERROR, Message, Route};
use super::value::Writer;
use crate::sys::{seconds, sleep_on};

pub(super) const PORTAL: &str = "org.freedesktop.portal.Desktop";
/// What all calls to it start with
pub(super) const PORTAL_AT: Route<'static> =
    Route { path: "/org/freedesktop/portal/desktop", to: PORTAL, ..Route::EMPTY };

/// The settings we want, in the order they are asked for. GNOME has its own switch for animations, which its portal had
/// no setting for until 2025.
const WANTED: [(&str, &str); 3] = [
    ("org.freedesktop.appearance", "color-scheme"),
    ("org.freedesktop.appearance", "reduced-motion"),
    ("org.gnome.desktop.interface", "enable-animations"),
];

pub(super) struct Settings {
    /// The number of the first call
    first: u32,
    /// Whether that's answered
    answered: bool,
    /// What reduces motion: a bit for each of [`WANTED`]
    reduced: u32,
}

impl Desk {
    pub(super) fn ask_settings(&mut self) {
        let mut first = 0;
        for (space, name) in WANTED {
            self.listen(&format!(
                "type='signal',sender='{PORTAL}',member='SettingChanged',arg0='{space}',arg1='{name}'"
            ));
            let mut w = Writer::new();
            w.text(space);
            w.text(name);
            // Newer ones have ReadOne too, but all have this
            let what = Route { interface: "org.freedesktop.portal.Settings", member: "Read", ..PORTAL_AT };
            let serial = self.call(what, "ss", &w);
            if first == 0 {
                first = serial;
            }
        }
        self.settings = Some(Part { hear, memory: Settings { first, answered: false, reduced: 0 } });
    }

    /// Waits a moment for the theme, so that the first frame has it.
    pub fn settle(&mut self, secs: f64) {
        let end = seconds() + secs;
        loop {
            self.turn();
            let Some(entry) = self.wait_entry() else { return };
            let left = end - seconds();
            if self.settings.as_ref().is_some_and(|s| s.memory.answered) || left <= 0.0 {
                return;
            }
            sleep_on(&mut [entry], left);
        }
    }
}

fn hear(desk: &mut Desk, heard: Heard<'_>) -> bool {
    let Heard::Message(m) = heard else { return false };
    let Some(part) = &mut desk.settings else { return false };
    let (mine, event) = hear_settings(&mut part.memory, m);
    if let Some(event) = event {
        desk.tell(Event::Of(event));
    }
    mine
}

/// Whether it was a setting, and what the app is told of it.
fn hear_settings(settings: &mut Settings, m: &Message<'_>) -> (bool, Option<oxblood_core::Event>) {
    let mut body = m.body.clone();
    let which = if m.is_signal("SettingChanged") {
        let (space, name) = (body.text(), body.text());
        WANTED.iter().position(|&one| one == (&*space, &*name))
    } else {
        // Between the calls are those to listen
        let later = m.reply_to.wrapping_sub(settings.first);
        if later > 4 || later % 2 != 0 {
            return (false, None);
        }
        if later == 0 {
            settings.answered = true;
        }
        Some(later as usize / 2)
    };
    // An error has a text, which isn't any of these
    let mut kind = body.kind();
    if kind == "v" {
        kind = body.kind();
    }
    let is_number = kind == "u" || kind == "b";
    let v = body.uint();
    if m.kind == ERROR || !is_number || body.broken {
        return (true, None);
    }
    let event = match which {
        // 0 is no wish, which means light everywhere, 1 dark and 2 light
        Some(0) => Some(oxblood_core::Event::Dark(v == 1)),
        Some(which) => {
            let before = settings.reduced;
            let now = if which == 1 { v == 1 } else { v == 0 };
            let bit = 1 << which;
            settings.reduced = if now { before | bit } else { before & !bit };
            ((settings.reduced != 0) != (before != 0)).then_some(oxblood_core::Event::ReducedMotion(now))
        }
        None => None,
    };
    (true, event)
}
