//! Notifications, from the desktop's own service, or its portal for an app in a sandbox. Only in the program when the
//! app calls [`Desk::notify`].

use super::desk::{Desk, Event, Heard, Part};
use super::message::{F_INTERFACE, F_MEMBER, F_SIGNATURE, Message, RETURN, Route, SIGNAL};
use super::settings::{PORTAL, PORTAL_AT};
use super::value::{Reader, Writer};
use crate::wayland::program_name;
use oxblood_core::Answer;

const NOTES_NAME: &str = "org.freedesktop.Notifications";
const NOTES_PORTAL: &str = "org.freedesktop.portal.Notification";

/// One that was sent.
pub(super) struct Note {
    key: String,
    title: String,
    text: String,
    actions: Vec<String>,
    /// The number of the call, 0 once it's answered
    serial: u32,
    /// Its number, or our name for it with the portal
    id: String,
    /// What brings the window to the front, which comes before what was pressed
    token: String,
}

/// As many are remembered. Older ones can't be pressed anymore.
const MOST_NOTES: usize = 20;

impl Desk {
    /// A message in the corner of the screen. A click on it brings the window to the front. With `actions` it has
    /// buttons, and the one that's pressed is an [`Answer::Item`] to `key`. The click is the first of them then.
    pub fn notify(&mut self, key: &str, title: &str, text: &str, actions: &[&str]) {
        if !self.is_open() {
            return;
        }
        if self.notes.is_none() {
            for (from, interface) in [(NOTES_NAME, NOTES_NAME), (PORTAL, NOTES_PORTAL)] {
                self.listen(&format!("type='signal',sender='{from}',interface='{interface}'"));
            }
        }
        let what = Route {
            path: "/org/freedesktop/Notifications",
            interface: NOTES_NAME,
            member: "Notify",
            to: NOTES_NAME,
            ..Route::EMPTY
        };
        let serial = self.call(what, "susssasa{sv}i", &note_call(&program_name(), title, text, actions));
        let notes = &mut self.notes.get_or_insert_with(|| Part { hear, memory: Vec::new() }).memory;
        notes.push(Note {
            key: key.to_owned(),
            title: title.to_owned(),
            text: text.to_owned(),
            actions: actions.iter().map(|&a| a.to_owned()).collect(),
            serial,
            id: String::new(),
            token: String::new(),
        });
        if notes.len() > MOST_NOTES {
            notes.remove(0);
        }
    }
}

pub(super) fn note_call(app: &str, title: &str, text: &str, actions: &[&str]) -> Writer {
    let mut w = Writer::new();
    w.text(app);
    // It replaces none, and has no icon but the app's
    w.uint(0);
    w.text("");
    w.text(title);
    // It's a bit of HTML
    w.text(&text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"));
    let names = w.open(4);
    w.text("default");
    w.text("");
    for (i, action) in actions.iter().enumerate() {
        w.text(&i.to_string());
        w.text(action);
    }
    w.close(names);
    let hints = w.open(8);
    w.entry("desktop-entry", "s");
    w.text(app);
    w.close(hints);
    // It stays as long as the user likes notifications to
    w.int(-1);
    w
}

/// `sa{sv}`, the same for the portal.
fn portal_note(id: &str, note: &Note) -> Writer {
    let mut w = Writer::new();
    w.text(id);
    let all = w.open(8);
    w.entry("title", "s");
    w.text(&note.title);
    w.entry("body", "s");
    w.text(&note.text);
    w.entry("default-action", "s");
    w.text("default");
    if !note.actions.is_empty() {
        w.entry("buttons", "aa{sv}");
        let buttons = w.open(4);
        for (i, action) in note.actions.iter().enumerate() {
            let button = w.open(8);
            w.entry("label", "s");
            w.text(action);
            w.entry("action", "s");
            w.text(&i.to_string());
            w.close(button);
        }
        w.close(buttons);
    }
    w.close(all);
    w
}

fn hear(desk: &mut Desk, heard: Heard<'_>) -> bool {
    let Heard::Message(m) = heard else { return false };
    let Some(mut part) = desk.notes.take() else { return false };
    let mine =
        if m.kind == SIGNAL { hear_press(desk, &mut part.memory, m) } else { hear_answer(desk, &mut part.memory, m) };
    desk.notes = Some(part);
    mine
}

/// What became of a call.
fn hear_answer(desk: &mut Desk, notes: &mut Vec<Note>, m: &Message<'_>) -> bool {
    if m.reply_to == 0 {
        return false;
    }
    let Some(i) = notes.iter().position(|n| n.serial == m.reply_to) else { return false };
    let note = &mut notes[i];
    if m.kind == RETURN {
        note.serial = 0;
        // The portal has no number, and it's known by the name we gave it
        if m.field(F_SIGNATURE) == "u" {
            note.id = m.body.clone().uint().to_string();
        }
    } else if note.id.is_empty() {
        let id = format!("oxblood{}", desk.next_count());
        let what = Route { interface: NOTES_PORTAL, member: "AddNotification", ..PORTAL_AT };
        note.serial = desk.call(what, "sa{sv}", &portal_note(&id, note));
        note.id = id;
    } else {
        notes.remove(i);
    }
    true
}

fn hear_press(desk: &mut Desk, notes: &mut [Note], m: &Message<'_>) -> bool {
    let interface = m.field(F_INTERFACE);
    let portal = interface == NOTES_PORTAL;
    if !portal && interface != NOTES_NAME {
        return false;
    }
    let mut r = m.body.clone();
    let id = if portal { r.text() } else { r.uint().to_string().into() };
    let Some(note) = notes.iter_mut().find(|n| n.id == id) else { return false };
    match &*m.field(F_MEMBER) {
        "ActivationToken" => note.token = r.text().into_owned(),
        "ActionInvoked" => {
            let action = r.text();
            if portal {
                note.token = portal_token(&mut r);
            }
            // The app hears what was pressed when its window is on its way already
            let now = action == "default";
            if now || !note.token.is_empty() {
                desk.tell(Event::Token { token: note.token.clone(), now });
            }
            if !note.actions.is_empty() {
                let item = (0..note.actions.len()).find(|k| action == k.to_string()).unwrap_or(0);
                desk.tell_answer(&note.key, Answer::Item(item as u32));
            }
        }
        // Some close it before they say what was pressed
        _ => {}
    }
    true
}

/// Behind the action comes an `av` with its value, and from newer portals an `a{sv}` with the token.
fn portal_token(r: &mut Reader<'_>) -> String {
    let end = r.open(1);
    while r.more(end) {
        if !r.holds("a{sv}") {
            continue;
        }
        let entries = r.open(8);
        while r.more(entries) {
            r.align(8);
            if r.text() == "activation-token" && r.holds("s") {
                return r.text().into_owned();
            }
        }
    }
    String::new()
}
