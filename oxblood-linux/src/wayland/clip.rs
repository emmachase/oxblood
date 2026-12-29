//! The clipboard and files dropped on the window. Both hand over data through pipes, which are read and written while
//! the window waits, so a slow program on the other side never stops this one.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::ptr;
use std::rc::Rc;

use oxblood_core::{Event, Vec2, vec2};

use super::wire::{Id, Incoming, NULL, Object, c_text};
use super::{Failed, PollFd, Window};
use crate::bus::percent_decode;
use crate::sys;

const TEXT: &str = "text/plain;charset=utf-8";
const FILES: &str = "text/uri-list";

/// What another program has for us.
struct Offer {
    at: Object,
    /// The best kind of text it has, or empty
    text: String,
    files: bool,
}

/// A pipe that's being read.
struct Arriving {
    file: File,
    bytes: Vec<u8>,
    /// The offer of a drop and where that was, none for the clipboard
    drop: Option<(Id, Vec2)>,
}

/// A pipe that wants our copied text.
struct Outgoing {
    file: File,
    text: Rc<str>,
    sent: usize,
}

pub(super) struct Clip {
    pub(super) manager: Object,
    pub(super) device: Object,
    /// Of the last press or key, which copying has to name
    pub(super) serial: u32,
    offers: Vec<Offer>,
    /// The offers on the clipboard and over the window, null for none
    selection: Id,
    dragged: Id,
    drag_pos: Vec2,
    /// What we copied
    source: Object,
    copied: Rc<str>,
    reading: Vec<Arriving>,
    writing: Vec<Outgoing>,
}

impl Default for Clip {
    fn default() -> Self {
        Self {
            manager: Object::NONE,
            device: Object::NONE,
            serial: 0,
            offers: Vec::new(),
            selection: ptr::null_mut(),
            dragged: ptr::null_mut(),
            drag_pos: Vec2::DEFAULT,
            source: Object::NONE,
            copied: "".into(),
            reading: Vec::new(),
            writing: Vec::new(),
        }
    }
}

impl Clip {
    /// The pipes to wait for, after which [`Window::move_pipes`] gets the same entries back.
    pub(super) fn add_fds(&self, fds: &mut Vec<PollFd>) {
        fds.extend(self.reading.iter().map(|r| PollFd { fd: r.file.as_raw_fd(), events: 1, revents: 0 }));
        fds.extend(self.writing.iter().map(|o| PollFd { fd: o.file.as_raw_fd(), events: 4, revents: 0 }));
    }

    fn offer(&self, id: Id) -> Option<&Offer> {
        self.offers.iter().find(|o| o.at.id() == id)
    }

    fn files(&self, id: Id) -> Option<&Offer> {
        self.offer(id).filter(|o| o.files)
    }
}

impl Window {
    pub(super) fn put_on_clipboard(&mut self, text: String) -> Result<(), Failed> {
        let clip = &mut self.clip;
        if clip.device.is_none() {
            return Ok(());
        }
        self.wire.end(&mut clip.source, 1);
        clip.copied = text.into();
        let version = self.wire.version_of(&clip.manager);
        clip.source = self.wire.make(&clip.manager, 0, "wl_data_source", version, args![NULL])?;
        for kind in [TEXT, "text/plain", "UTF8_STRING"] {
            self.wire.say(&clip.source, 0, &[], kind);
        }
        self.wire.send(&clip.device, 1, args![&clip.source, clip.serial]);
        Ok(())
    }

    /// Asks for the clipboard's text, which comes as [`Event::Paste`]. Nothing comes when there's no text.
    pub(super) fn paste(&mut self) {
        if let Some(offer) = self.clip.offer(self.clip.selection).filter(|o| !o.text.is_empty())
            && let Some(file) = self.receive(&offer.at, &offer.text)
        {
            self.clip.reading.push(Arriving { file, bytes: Vec::new(), drop: None });
        }
    }

    /// Has an offer written into a pipe.
    fn receive(&self, offer: &Object, kind: &str) -> Option<File> {
        let (from, to) = sys::pipe().ok()?;
        self.wire.send(offer, 1, args![c_text(kind).as_c_str(), to.as_fd()]);
        Some(from.into())
    }

    /// Whether the event was for one of the clipboard's objects.
    pub(super) fn clip_event(&mut self, e: &mut Incoming) -> bool {
        if e.from == self.clip.device.id() {
            self.device_event(e);
            return true;
        }
        if e.from == self.clip.source.id() {
            match (e.op, e.file.take()) {
                (1, Some(file)) => self.hand_over(file),
                // Something else was copied
                (2, _) => self.wire.end(&mut self.clip.source, 1),
                _ => {}
            }
            return true;
        }
        let Some(o) = self.clip.offers.iter_mut().find(|o| o.at.id() == e.from) else { return false };
        if e.op == 0 {
            let kind = e.text();
            if kind == TEXT || (o.text.is_empty() && (kind == "UTF8_STRING" || kind == "text/plain")) {
                o.text = kind;
            } else if kind == FILES {
                o.files = true;
            }
        }
        true
    }

    fn hand_over(&mut self, file: OwnedFd) {
        self.clip.writing.push(Outgoing { file: file.into(), text: self.clip.copied.clone(), sent: 0 });
    }

    fn device_event(&mut self, e: &mut Incoming) {
        let clip = &mut self.clip;
        match e.op {
            0 => clip.offers.push(Offer { at: e.made(0), text: String::new(), files: false }),
            1 => {
                clip.dragged = e.id(4);
                clip.drag_pos = vec2(e.fixed(2), e.fixed(3));
                let Some(offer) = clip.offer(clip.dragged) else { return };
                if offer.files {
                    self.wire.say(&offer.at, 0, &[e.uint(0).into()], FILES);
                    if self.wire.version_of(&clip.manager) >= 3 {
                        self.wire.send(&offer.at, 4, args![1, 1]);
                    }
                } else {
                    self.wire.send(&offer.at, 0, args![e.uint(0), NULL]);
                }
            }
            2 => {
                let gone = std::mem::replace(&mut clip.dragged, ptr::null_mut());
                self.drop_offer(gone);
            }
            3 => clip.drag_pos = vec2(e.fixed(1), e.fixed(2)),
            4 => {
                let dropped = std::mem::replace(&mut clip.dragged, ptr::null_mut());
                let pos = clip.drag_pos;
                if let Some(offer) = self.clip.files(dropped) {
                    if let Some(file) = self.receive(&offer.at, FILES) {
                        self.clip.reading.push(Arriving { file, bytes: Vec::new(), drop: Some((dropped, pos)) });
                    }
                } else {
                    self.drop_offer(dropped);
                }
            }
            5 => {
                let before = std::mem::replace(&mut clip.selection, e.id(0));
                if before != e.id(0) {
                    self.drop_offer(before);
                }
            }
            _ => {}
        }
    }

    fn drop_offer(&mut self, offer: Id) {
        self.clip.offers.retain_mut(|o| {
            let gone = o.at.id() == offer;
            if gone {
                self.wire.end(&mut o.at, 2);
            }
            !gone
        });
    }

    pub(super) fn move_pipes(&mut self, fds: &[PollFd]) {
        let mut ready = fds.iter().map(|f| f.revents != 0);
        for mut r in std::mem::take(&mut self.clip.reading) {
            if ready.next() == Some(true) && read_some(&mut r) {
                self.arrived(r);
            } else {
                self.clip.reading.push(r);
            }
        }
        self.clip.writing.retain_mut(|o| ready.next() != Some(true) || !write_some(o));
    }

    fn arrived(&mut self, r: Arriving) {
        let text = String::from_utf8_lossy(&r.bytes);
        let Some((offer, at)) = r.drop else {
            self.events.push(Event::Paste(text.replace("\r\n", "\n")));
            return;
        };
        // finish, which says that the files were taken
        if let Some(offer) = self.clip.offer(offer).filter(|_| self.wire.version_of(&self.clip.manager) >= 3) {
            self.wire.send(&offer.at, 3, &mut []);
        }
        self.drop_offer(offer);
        let paths = file_paths(&text);
        if !paths.is_empty() {
            self.events.push(Event::Drop { at, paths });
        }
    }
}

/// True at the end.
fn read_some(r: &mut Arriving) -> bool {
    let mut part = [0; 16384];
    loop {
        match r.file.read(&mut part) {
            Ok(0) => return true,
            Ok(n) => r.bytes.extend_from_slice(&part[..n]),
            // Nothing more for now
            Err(_) => return false,
        }
    }
}

/// True when everything is written or nobody reads it anymore, which is only an error since `std` turns off the signal
/// for it. A pipe that can be written to takes 4 KB at once, more could wait.
fn write_some(o: &mut Outgoing) -> bool {
    let rest = &o.text.as_bytes()[o.sent..];
    let Ok(n) = o.file.write(&rest[..rest.len().min(4096)]) else { return true };
    o.sent += n;
    o.sent == o.text.len()
}

/// The files in a list of URIs, one a line. Others and comments (`#`) are left out.
pub fn file_paths(list: &str) -> Vec<String> {
    list.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("file://")?;
            // What's before the next slash is the computer's name, mostly empty
            Some(percent_decode(&rest[rest.find('/')?..]))
        })
        .collect()
}
