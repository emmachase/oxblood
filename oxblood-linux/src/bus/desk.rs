//! The connection to the session's bus and who listens to it.

use super::files::FileAsk;
use super::message::{
    CALL, ERROR, F_FROM, F_MEMBER, Message, RETURN, Route, SIGNAL, message_size, read_message, socket_names,
    write_message,
};
use super::notes::Note;
use super::reveal::Reveal;
use super::settings::Settings;
use super::tray::Tray;
use super::value::Writer;
use super::variable;
use crate::sys::{FOREVER, PollFd, getuid, seconds, sleep_on};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::sync::atomic::{AtomicU32, Ordering};

/// What a part hears.
#[derive(Clone, Copy)]
pub(super) enum Heard<'a> {
    Message(&'a Message<'a>),
    /// The bus is gone
    Lost,
    /// It's the time it asked for
    Time,
    /// A call that no part knows. One that others call answers with [`Desk::refuse`].
    Strange(&'a Message<'a>),
}

/// True when it was for this part.
pub(super) type Hear = fn(&mut Desk, Heard<'_>) -> bool;

/// Something an app can use: a function that hears every message, and what it remembers. Only what starts the part
/// names its function, so an app that has no tray icon doesn't have the code for one.
pub(super) struct Part<T> {
    pub hear: Hear,
    pub memory: T,
}

const PARTS: usize = 6;

/// What the app is told.
#[derive(Clone, Debug)]
pub enum Event {
    /// For the tree
    Of(oxblood_core::Event),
    /// What the compositor wants to see before it brings the window to the front, and whether that's to be done now
    Token { token: String, now: bool },
}

/// The connection to the session's bus. Sleep on [`Desk::wait_entry`] until [`Desk::next_due`], then:
///
/// ```ignore
/// desk.turn();
/// for e in desk.take() { .. }
/// ```
///
/// Nothing waits here except [`Desk::settle`] and [`Desk::single`]. Without a bus everything can be called and does
/// nothing. Dropping it sends what's left and closes the connection.
pub struct Desk {
    /// `None` when there's no bus, or it's gone
    socket: Option<UnixStream>,
    /// The bus hasn't said yet that we may talk
    asking: bool,
    /// Of the last message sent
    serial: u32,
    /// Counts what needs a name of its own
    count: u32,
    /// Different for every desk of the program
    pub(super) number: u32,
    /// When the files part wants to hear [`Heard::Time`]
    pub(super) due: f64,
    out: Vec<u8>,
    came: Vec<u8>,
    told: Vec<Event>,
    pub(super) settings: Option<Part<Settings>>,
    pub(super) files: Option<Part<FileAsk>>,
    pub(super) notes: Option<Part<Vec<Note>>>,
    pub(super) tray: Option<Part<Tray>>,
    /// The name the app gave itself
    pub(super) single: Option<Part<String>>,
    pub(super) reveal: Option<Part<Reveal>>,
}

impl Desk {
    /// Connects to the session's bus, if there's one, and asks for the theme.
    pub fn open() -> Self {
        static OPENED: AtomicU32 = AtomicU32::new(0);
        let mut address = variable("DBUS_SESSION_BUS_ADDRESS");
        if address.is_empty() {
            address = format!("unix:path={}/bus", variable("XDG_RUNTIME_DIR"));
        }
        let socket = socket_names(&address).iter().find_map(|name| connect_to(name));
        let connected = socket.is_some();
        let mut desk = Self {
            socket,
            asking: connected,
            serial: 0,
            count: 0,
            number: OPENED.fetch_add(1, Ordering::Relaxed),
            due: FOREVER,
            out: Vec::new(),
            came: Vec::new(),
            told: Vec::new(),
            settings: None,
            files: None,
            notes: None,
            tray: None,
            single: None,
            reveal: None,
        };
        if connected {
            // Everything at once. The answers to it come in the same order.
            desk.out = greeting(getuid());
            desk.bus_call("Hello", "", &Writer::new());
            desk.ask_settings();
        }
        desk
    }

    /// There's a bus to talk to.
    pub fn is_open(&self) -> bool {
        self.socket.is_some()
    }

    /// What to sleep on, or nothing.
    pub fn wait_entry(&self) -> Option<PollFd> {
        let socket = self.socket.as_ref()?;
        // Readable, and writable while not everything could be sent
        let events = if self.out.is_empty() { 1 } else { 5 };
        Some(PollFd { fd: socket.as_raw_fd(), events, revents: 0 })
    }

    /// When [`Desk::turn`] has to be called at the latest, in the time of [`seconds`].
    pub fn next_due(&self) -> f64 {
        if self.is_open() { self.due } else { FOREVER }
    }

    /// Whether [`Desk::take`] has something.
    pub fn has_events(&self) -> bool {
        !self.told.is_empty()
    }

    pub fn take(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.told)
    }

    /// Sends and reads what it can without waiting, and lets the parts hear it.
    pub fn turn(&mut self) {
        if !self.is_open() {
            return;
        }
        self.write_out();
        self.read_in();
        while let Some(bytes) = self.next_message() {
            self.spread(&read_message(&bytes));
        }
        if seconds() >= self.next_due() {
            self.hear_all(Heard::Time);
        }
    }

    fn write_out(&mut self) {
        let Some(socket) = &mut self.socket else { return };
        while !self.out.is_empty() {
            match socket.write(&self.out) {
                // Full for now, or gone, which reading finds out
                Ok(0) | Err(_) => break,
                Ok(n) => _ = self.out.drain(..n),
            }
        }
    }

    fn read_in(&mut self) {
        let mut room = [0; 4096];
        while let Some(socket) = &mut self.socket {
            match socket.read(&mut room) {
                Ok(0) => self.lose(),
                Ok(n) => {
                    self.came.extend_from_slice(&room[..n]);
                    // There was no more
                    if n < room.len() {
                        return;
                    }
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => return,
                Err(_) => self.lose(),
            }
        }
    }

    /// The bus is gone or doesn't want us.
    fn lose(&mut self) {
        if self.socket.take().is_none() {
            return;
        }
        self.out.clear();
        self.came.clear();
        self.hear_all(Heard::Lost);
    }

    /// Takes the next whole message out of what came.
    fn next_message(&mut self) -> Option<Vec<u8>> {
        if !self.is_open() {
            return None;
        }
        if self.asking {
            // "OK" and the number of the bus, in a line
            let end = self.came.iter().position(|&b| b == b'\n')?;
            if !self.came[..end].starts_with(b"OK") {
                self.lose();
                return None;
            }
            self.came.drain(..=end);
            self.asking = false;
        }
        let first = self.came.get(..16)?;
        let Some(size) = message_size(first) else {
            self.lose();
            return None;
        };
        (self.came.len() >= size).then(|| self.came.drain(..size).collect())
    }

    /// Lets the parts hear a message.
    fn spread(&mut self, m: &Message<'_>) {
        // Whoever calls something that isn't there would wait for the answer
        if !self.hear_all(Heard::Message(m)) && m.kind == CALL {
            self.hear_all(Heard::Strange(m));
        }
    }

    /// True when a part says it was for it.
    fn hear_all(&mut self, heard: Heard<'_>) -> bool {
        (0..PARTS).any(|i| self.part(i).is_some_and(|hear| hear(self, heard)))
    }

    /// Looked up one by one, since a part may end while it hears something.
    fn part(&self, i: usize) -> Option<Hear> {
        match i {
            0 => self.settings.as_ref().map(|p| p.hear),
            1 => self.files.as_ref().map(|p| p.hear),
            2 => self.notes.as_ref().map(|p| p.hear),
            3 => self.tray.as_ref().map(|p| p.hear),
            4 => self.single.as_ref().map(|p| p.hear),
            _ => self.reveal.as_ref().map(|p| p.hear),
        }
    }

    /// Waits for the answer to a call, at most for `secs`.
    pub(super) fn wait_for(&mut self, serial: u32, secs: f64) -> Option<Vec<u8>> {
        let end = seconds() + secs;
        loop {
            self.write_out();
            self.read_in();
            while let Some(bytes) = self.next_message() {
                let m = read_message(&bytes);
                if m.reply_to == serial {
                    return Some(bytes);
                }
                self.spread(&m);
            }
            let left = end - seconds();
            let entry = self.wait_entry()?;
            if left <= 0.0 {
                return None;
            }
            sleep_on(&mut [entry], left);
        }
    }

    // For the parts

    /// A number that's new in this connection.
    pub(super) fn next_count(&mut self) -> u32 {
        self.count += 1;
        self.count
    }

    pub(super) fn tell(&mut self, event: Event) {
        self.told.push(event);
    }

    pub(super) fn tell_answer(&mut self, key: &str, answer: oxblood_core::Answer) {
        self.tell(Event::Of(oxblood_core::Event::Answer { key: key.to_owned(), answer }));
    }

    /// Sends a message as soon as the bus takes it, and returns its number.
    fn send_to(&mut self, kind: u8, reply_to: u32, route: Route<'_>, signature: &str, body: &Writer) -> u32 {
        if !self.is_open() {
            return 0;
        }
        self.serial += 1;
        self.out.extend_from_slice(&write_message(kind, self.serial, reply_to, route, signature, body));
        self.write_out();
        self.serial
    }

    pub(super) fn call(&mut self, what: Route<'_>, signature: &str, body: &Writer) -> u32 {
        self.send_to(CALL, 0, what, signature, body)
    }

    /// Sends a signal to whoever listens.
    pub(super) fn signal(&mut self, what: Route<'_>, signature: &str, body: &Writer) {
        self.send_to(SIGNAL, 0, what, signature, body);
    }

    /// Calls the bus itself.
    pub(super) fn bus_call(&mut self, member: &str, signature: &str, body: &Writer) -> u32 {
        let what = Route { path: "/org/freedesktop/DBus", interface: BUS, member, to: BUS, ..Route::EMPTY };
        self.call(what, signature, body)
    }

    /// Asks for the signals that fit a rule.
    pub(super) fn listen(&mut self, rule: &str) {
        self.change_rule("AddMatch", rule);
    }

    pub(super) fn stop_listening(&mut self, rule: &str) {
        self.change_rule("RemoveMatch", rule);
    }

    fn change_rule(&mut self, member: &str, rule: &str) {
        let mut w = Writer::new();
        w.text(rule);
        self.bus_call(member, "s", &w);
    }

    /// Answers a call.
    pub(super) fn answer(&mut self, to: &Message<'_>, signature: &str, body: &Writer) {
        if to.is_silent() {
            return;
        }
        self.send_to(RETURN, to.serial, Route { to: &to.field(F_FROM), ..Route::EMPTY }, signature, body);
    }

    /// Says that there's nothing to call. For [`Heard::Strange`].
    pub(super) fn refuse(&mut self, m: &Message<'_>) {
        if m.is_silent() {
            return;
        }
        let mut w = Writer::new();
        w.text(&format!("There's no {} here", m.field(F_MEMBER)));
        let error = "org.freedesktop.DBus.Error.UnknownMethod";
        self.send_to(ERROR, m.serial, Route { error, to: &m.field(F_FROM), ..Route::EMPTY }, "s", &w);
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.write_out();
    }
}

const BUS: &str = "org.freedesktop.DBus";

/// "I'm the user with this number", in hexadecimal digits of its decimal ones, and that what follows are messages.
pub(super) fn greeting(user: u32) -> Vec<u8> {
    let mut out = b"\0AUTH EXTERNAL ".to_vec();
    for digit in user.to_string().bytes() {
        // 0 is 30 and 9 is 39
        out.extend([b'3', digit]);
    }
    out.extend_from_slice(b"\r\nBEGIN\r\n");
    out
}

/// `None` when nobody is there. For the name see [`socket_names`].
fn connect_to(name: &str) -> Option<UnixStream> {
    let address = match name.strip_prefix('\0') {
        Some(name) => SocketAddr::from_abstract_name(name),
        None => SocketAddr::from_pathname(name),
    };
    let socket = UnixStream::connect_addr(&address.ok()?).ok()?;
    socket.set_nonblocking(true).ok()?;
    Some(socket)
}

/// The rule for hearing who has a name on the bus.
pub(super) fn owner_rule(name: &str) -> String {
    format!("type='signal',sender='{BUS}',interface='{BUS}',member='NameOwnerChanged',arg0='{name}'")
}

/// Whether a message says that a name has a new owner, or none, and whether there's one.
pub(super) fn owner_changed(m: &Message<'_>, name: &str) -> Option<bool> {
    if !m.is_signal("NameOwnerChanged") || m.field(F_FROM) != BUS {
        return None;
    }
    let mut r = m.body.clone();
    if r.text() != name {
        return None;
    }
    r.text();
    Some(!r.text().is_empty())
}
