//! Showing a file where it lies. Only in the program when the app calls [`Desk::reveal`].

use super::desk::{Desk, Heard, Part};
use super::message::{ERROR, Route};
use super::value::Writer;
use crate::wayland::open_url;
use std::fmt::Write;

/// Of several at once only the last one gets another chance.
pub(super) struct Reveal {
    serial: u32,
    folder: String,
}

impl Desk {
    /// Opens the file manager with this file selected, or the folder it's in when no file manager can do that.
    pub fn reveal(&mut self, path: &str) {
        let Some(slash) = path.rfind('/') else { return };
        let folder = if slash == 0 { "/" } else { &path[..slash] };
        if !self.is_open() {
            open_url(folder);
            return;
        }
        let mut w = Writer::new();
        w.texts(&[file_address(path)]);
        w.text("");
        let name = "org.freedesktop.FileManager1";
        let what = Route {
            path: "/org/freedesktop/FileManager1",
            interface: name,
            member: "ShowItems",
            to: name,
            ..Route::EMPTY
        };
        let serial = self.call(what, "ass", &w);
        self.reveal = Some(Part { hear, memory: Reveal { serial, folder: folder.to_owned() } });
    }
}

/// `file:///home/me/a%20b.txt`
pub(super) fn file_address(path: &str) -> String {
    let mut out = String::from("file://");
    for c in path.bytes() {
        if c.is_ascii_alphanumeric() || b"-._~/:@!$&'()*+,;=".contains(&c) {
            out.push(c.into());
        } else {
            _ = write!(out, "%{c:02X}");
        }
    }
    out
}

fn hear(desk: &mut Desk, heard: Heard<'_>) -> bool {
    let Heard::Message(m) = heard else { return false };
    let Some(Part { memory, .. }) = desk.reveal.take_if(|part| part.memory.serial == m.reply_to) else { return false };
    if m.kind == ERROR {
        open_url(&memory.folder);
    }
    true
}
