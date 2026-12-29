//! Messages: calls, what's returned or went wrong, and signals. A header with some fields, and values.

use super::percent_decode;
use super::value::{Reader, Writer};
use std::borrow::Cow;

pub const CALL: u8 = 1;
pub const RETURN: u8 = 2;
pub const ERROR: u8 = 3;
pub const SIGNAL: u8 = 4;

/// More than this isn't for us, in bytes. The bus allows 128 MB.
const LARGEST: usize = 16_777_216;

/// How big a whole message is, once its first 16 bytes are there. `None` when it can't be one.
pub fn message_size(first: &[u8]) -> Option<usize> {
    // l is for little-endian, which everything on this machine is
    if first.len() < 16 || first[0] != b'l' {
        return None;
    }
    let mut r = Reader { at: 4, ..Reader::new(first) };
    let body = r.uint() as usize;
    r.uint();
    let fields = r.uint() as usize;
    let size = 16 + fields.next_multiple_of(8) + body;
    (size <= LARGEST).then_some(size)
}

/// One that arrived. Its texts are looked up when somebody asks for them.
#[derive(Clone, Debug)]
pub struct Message<'a> {
    bytes: &'a [u8],
    pub kind: u8,
    /// Its number, for the answer
    pub serial: u32,
    /// The number of the call it answers, or 0
    pub reply_to: u32,
    pub body: Reader<'a>,
}

// The numbers of the fields in a header
pub(crate) const F_PATH: u8 = 1;
pub(crate) const F_INTERFACE: u8 = 2;
pub(crate) const F_MEMBER: u8 = 3;
pub(crate) const F_ERROR: u8 = 4;
pub(crate) const F_REPLY_TO: u8 = 5;
pub(crate) const F_TO: u8 = 6;
pub(crate) const F_FROM: u8 = 7;
pub(crate) const F_SIGNATURE: u8 = 8;

/// `bytes` are as many as [`message_size`] says.
pub fn read_message(bytes: &[u8]) -> Message<'_> {
    let mut r = Reader { at: 8, ..Reader::new(bytes) };
    let serial = r.uint();
    let (_, reply_to) = pass_fields(&mut r, 0);
    r.align(8);
    let body = &bytes[if r.broken { bytes.len() } else { r.at }..];
    Message { bytes, kind: bytes[1], serial, reply_to, body: Reader { broken: r.broken, ..Reader::new(body) } }
}

impl<'a> Message<'a> {
    /// The text of a field, empty when it's not there.
    pub fn field(&self, code: u8) -> Cow<'a, str> {
        pass_fields(&mut Reader { at: 12, ..Reader::new(self.bytes) }, code).0
    }

    /// Whoever called doesn't want to hear about it.
    pub fn is_silent(&self) -> bool {
        self.bytes[2] & 1 != 0
    }

    pub fn is_signal(&self, member: &str) -> bool {
        self.kind == SIGNAL && self.field(F_MEMBER) == member
    }
}

/// Goes over the fields of a header, for the text of one and the number of the call that's answered.
fn pass_fields<'a>(r: &mut Reader<'a>, wanted: u8) -> (Cow<'a, str>, u32) {
    let (mut text, mut reply_to) = (Cow::Borrowed(""), 0);
    let end = r.open(8);
    while r.more(end) {
        r.align(8);
        let code = r.byte();
        // The bus only lets through what it knows
        let one = match &*r.kind() {
            "g" => r.kind(),
            "u" => {
                let v = r.uint();
                if code == F_REPLY_TO {
                    reply_to = v;
                }
                continue;
            }
            _ => r.text(),
        };
        if code == wanted {
            text = one;
        }
    }
    (text, reply_to)
}

/// What a message is about and who it's for. The empty ones are left out.
#[derive(Clone, Copy, Debug)]
pub struct Route<'a> {
    pub path: &'a str,
    pub interface: &'a str,
    pub member: &'a str,
    /// An error's name
    pub error: &'a str,
    /// A name on the bus
    pub to: &'a str,
}

impl Route<'_> {
    pub const EMPTY: Self = Self { path: "", interface: "", member: "", error: "", to: "" };
}

pub fn write_message(
    kind: u8,
    serial: u32,
    reply_to: u32,
    route: Route<'_>,
    signature: &str,
    body: &Writer,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.byte(b'l');
    w.byte(kind);
    // Nobody answers those that aren't calls
    w.byte((kind != CALL).into());
    w.byte(1);
    w.uint(body.bytes.len() as u32);
    w.uint(serial);
    let fields = w.open(8);
    for (code, kind, text) in [
        (F_PATH, "o", route.path),
        (F_INTERFACE, "s", route.interface),
        (F_MEMBER, "s", route.member),
        (F_ERROR, "s", route.error),
        (F_TO, "s", route.to),
    ] {
        if text.is_empty() {
            continue;
        }
        w.align(8);
        w.byte(code);
        w.kind(kind);
        w.text(text);
    }
    if reply_to != 0 {
        w.align(8);
        w.byte(F_REPLY_TO);
        w.kind("u");
        w.uint(reply_to);
    }
    if !signature.is_empty() {
        w.align(8);
        w.byte(F_SIGNATURE);
        w.kind("g");
        w.kind(signature);
    }
    w.close(fields);
    w.align(8);
    w.bytes.extend_from_slice(&body.bytes);
    w.bytes
}

/// Where the bus is, from `DBUS_SESSION_BUS_ADDRESS`: the name of a socket, which starts with a zero when it isn't a
/// file. Several are separated by `;`, and those of other kinds, like over the network, are left out.
pub fn socket_names(address: &str) -> Vec<String> {
    let mut out = Vec::new();
    for one in address.split(';').filter_map(|one| one.strip_prefix("unix:")) {
        for part in one.split(',') {
            let name = if let Some(path) = part.strip_prefix("path=") {
                percent_decode(path)
            } else if let Some(name) = part.strip_prefix("abstract=") {
                format!("\0{}", percent_decode(name))
            } else {
                continue;
            };
            // As much as fits into an address
            if name.len() < 108 {
                out.push(name);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
