//! Dialogs for files and folders, which the desktop's portal shows. Only in the program when the app calls
//! [`Desk::ask_file`].

use super::desk::{Desk, Heard, Part, owner_changed, owner_rule};
use super::message::{ERROR, F_ERROR, F_PATH, Message, Route};
use super::settings::{PORTAL, PORTAL_AT};
use super::value::{OpenList, Reader, Writer};
use crate::sys::{FOREVER, seconds};
use crate::wayland::file_paths;
use oxblood_core::{Answer, FileKind, Question};
use std::io::Write;

/// How long the portal may take to say that it opens a dialog, in seconds. It may have to start first.
const PORTAL_STARTS: f64 = 30.0;

/// The dialog that's open.
pub(super) struct FileAsk {
    key: String,
    /// The number of the call, 0 once it's answered
    serial: u32,
    /// The object that says what became of the dialog
    handle: String,
}

const RESPONSES: &str = "type='signal',sender='org.freedesktop.portal.Desktop',\
    interface='org.freedesktop.portal.Request',member='Response'";

impl Desk {
    /// Answers later with an [`oxblood_core::Event::Answer`] with this key. `parent` is the window the dialog is for,
    /// as the compositor names it for others, or empty. A window has one dialog at a time, a second is cancelled at
    /// once. False when there's no bus, and then no answer comes. Menus aren't for this.
    pub fn ask_file(&mut self, key: &str, question: &Question, parent: &str) -> bool {
        if !self.is_open() {
            return false;
        }
        if self.files.is_some() {
            self.tell_answer(key, Answer::Cancelled);
            return true;
        }
        self.listen(RESPONSES);
        self.listen(&owner_rule(PORTAL));
        let w = file_call(question, parent, &format!("oxblood{}", self.next_count()));
        let member = if matches!(question, Question::SaveFile { .. }) { "SaveFile" } else { "OpenFile" };
        let what = Route { interface: "org.freedesktop.portal.FileChooser", member, ..PORTAL_AT };
        let serial = self.call(what, "ssa{sv}", &w);
        self.files = Some(Part { hear, memory: FileAsk { key: key.to_owned(), serial, handle: String::new() } });
        self.due = seconds() + PORTAL_STARTS;
        true
    }
}

/// What the portal is asked: the window, the title and the rest by name.
pub(super) fn file_call(question: &Question, parent: &str, token: &str) -> Writer {
    let mut w = Writer::new();
    w.text(parent);
    match question {
        Question::OpenFile { title, kinds, many, folder } => {
            let options = w.file_options(title, folder, kinds, token);
            w.option("multiple", *many);
            w.close(options);
        }
        Question::SaveFile { title, kinds, name, folder } => {
            let options = w.file_options(title, folder, kinds, token);
            if !name.is_empty() {
                w.entry("current_name", "s");
                w.text(name);
            }
            w.close(options);
        }
        Question::PickFolder { title, folder } => {
            let options = w.file_options(title, folder, &[], token);
            w.option("directory", true);
            w.close(options);
        }
        Question::Menu { .. } => {}
    }
    w
}

impl Writer {
    fn option(&mut self, name: &str, on: bool) {
        self.entry(name, "b");
        self.flag(on);
    }

    /// The title and what all of them have among their options.
    fn file_options(&mut self, title: &str, folder: &str, kinds: &[FileKind], token: &str) -> OpenList {
        self.text(title);
        let options = self.open(8);
        self.entry("handle_token", "s");
        self.text(token);
        self.option("modal", true);
        if folder.starts_with('/') {
            // Bytes with a zero, since names of files don't have to be text
            self.entry("current_folder", "ay");
            let path = self.open(1);
            self.bytes.extend_from_slice(folder.as_bytes());
            self.byte(0);
            self.close(path);
        }
        if !kinds.is_empty() {
            self.entry("filters", "a(sa(us))");
            let all = self.open(8);
            for k in kinds {
                self.file_kind(k);
            }
            self.close(all);
        }
        options
    }

    /// `(sa(us))`: the name and patterns, whose 0 says that they are patterns.
    fn file_kind(&mut self, kind: &FileKind) {
        self.align(8);
        self.text(&kind.name);
        let patterns = self.open(8);
        for ending in &kind.endings {
            self.align(8);
            self.uint(0);
            self.text(&pattern_of(ending));
        }
        if kind.endings.is_empty() {
            self.align(8);
            self.uint(0);
            self.text("*");
        }
        self.close(patterns);
    }
}

/// `*.[pP][nN][gG]`, since nobody else ignores the case.
fn pattern_of(ending: &str) -> String {
    let mut out = String::from("*.");
    for c in ending.chars() {
        if c.is_ascii_alphabetic() {
            out.extend(['[', c.to_ascii_lowercase(), c.to_ascii_uppercase(), ']']);
        } else {
            out.push(c);
        }
    }
    out
}

fn hear(desk: &mut Desk, heard: Heard<'_>) -> bool {
    let Some(part) = &desk.files else { return false };
    match heard {
        Heard::Time if part.memory.serial == 0 => false,
        Heard::Lost | Heard::Time => {
            no_dialog(desk, "the desktop doesn't answer");
            true
        }
        Heard::Message(m) => hear_files(desk, m),
        Heard::Strange(_) => false,
    }
}

fn hear_files(desk: &mut Desk, m: &Message<'_>) -> bool {
    let Some(Part { memory: ask, .. }) = &mut desk.files else { return false };
    if ask.serial != 0 && m.reply_to == ask.serial {
        let said = m.body.clone().text();
        if m.kind == ERROR {
            no_dialog(desk, &format!("{said} ({})", m.field(F_ERROR)));
        } else {
            ask.serial = 0;
            ask.handle = said.into_owned();
            // From now on it takes as long as the user does
            desk.due = FOREVER;
        }
        return true;
    }
    let ends = !ask.handle.is_empty() && m.is_signal("Response") && m.field(F_PATH) == ask.handle;
    // It's gone, and its dialog with it. That it comes is what the first call does.
    if owner_changed(m, PORTAL) == Some(false) {
        no_dialog(desk, "the desktop's portal ended");
        return false;
    }
    if !ends {
        return false;
    }
    if let Some(ask) = end_file(desk) {
        let paths = chosen_files(&m.body);
        desk.tell_answer(&ask.key, if paths.is_empty() { Answer::Cancelled } else { Answer::Paths(paths) });
    }
    true
}

/// `ua{sv}`: 0 when something was chosen, and `uris` in the rest. Those of files that aren't on this computer are left
/// out.
pub(super) fn chosen_files(body: &Reader<'_>) -> Vec<String> {
    let mut r = body.clone();
    if r.uint() != 0 {
        return Vec::new();
    }
    let end = r.open(8);
    while r.more(end) {
        r.align(8);
        if r.text() != "uris" {
            r.holds("");
        } else if r.holds("as") {
            return file_paths(&r.texts().join("\n"));
        }
    }
    Vec::new()
}

fn no_dialog(desk: &mut Desk, why: &str) {
    if let Some(ask) = end_file(desk) {
        // Nobody may be there to read it
        _ = writeln!(std::io::stderr(), "No dialog for \"{}\": {why}", ask.key);
        desk.tell_answer(&ask.key, Answer::Cancelled);
    }
}

/// Before the answer, so the app can ask the next thing as soon as it has it.
fn end_file(desk: &mut Desk) -> Option<FileAsk> {
    desk.due = FOREVER;
    desk.stop_listening(RESPONSES);
    desk.stop_listening(&owner_rule(PORTAL));
    desk.files.take().map(|part| part.memory)
}
