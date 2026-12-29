//! A single instance: the first one has a name on the bus, and the next ones hand over what they were started with.
//! Only in the program when the app calls [`Desk::single`].

use super::desk::{Desk, Event, Heard, Part};
use super::message::{CALL, F_PATH, F_SIGNATURE, RETURN, Route, read_message};
use super::value::Writer;
use super::{link_at, variable};
use oxblood_core::Answer;
use std::fmt::Write;

const SINGLE_PATH: &str = "/oxblood/Single";
/// How long the first one may take to answer, in seconds
const HAND_OVER: f64 = 3.0;

impl Desk {
    /// Makes this the only instance of the program with this name, and says whether it is. If there's one already, it
    /// gets this one's folder and arguments as the [`Answer::Paths`] to `name`, and what brings its window to the
    /// front. This waits for the bus. Without one, everyone is the first.
    pub fn single(&mut self, name: &str) -> bool {
        if !self.is_open() {
            return true;
        }
        let known = single_name(name);
        let mut w = Writer::new();
        w.text(&known);
        // Without a queue
        w.uint(4);
        let asked = self.bus_call("RequestName", "su", &w);
        let Some(bytes) = self.wait_for(asked, HAND_OVER) else { return true };
        let m = read_message(&bytes);
        // In a sandbox it may not be allowed
        if m.kind != RETURN {
            return true;
        }
        if m.body.clone().uint() != 3 {
            self.single = Some(Part { hear, memory: name.to_owned() });
            return true;
        }
        let mut words = vec![link_at("/proc/self/cwd")];
        words.extend(std::env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()));
        let mut given = Writer::new();
        given.texts(&words);
        given.text(&start_token());
        let what = Route { path: SINGLE_PATH, interface: "oxblood.Single", member: "Open", to: &known, ..Route::EMPTY };
        let called = self.call(what, "ass", &given);
        // One that doesn't answer is no use: better two than none
        self.wait_for(called, HAND_OVER).is_none_or(|bytes| read_message(&bytes).kind != RETURN)
    }
}

/// What whoever started this program gave it for bringing its window to the front.
pub fn start_token() -> String {
    variable("XDG_ACTIVATION_TOKEN")
}

/// A name for the bus: letters, digits, `_` and `-`, in at least two parts. Others become their number.
pub(super) fn single_name(name: &str) -> String {
    // Nothing after a dot may start with a digit
    let mut out = String::from("oxblood.Single._");
    for c in name.bytes() {
        if c.is_ascii_alphanumeric() || c == b'-' {
            out.push(c.into());
        } else {
            _ = write!(out, "_{c}");
        }
    }
    // The bus allows 255
    out.truncate(255);
    out
}

fn hear(desk: &mut Desk, heard: Heard<'_>) -> bool {
    let m = match heard {
        Heard::Strange(m) => {
            desk.refuse(m);
            return true;
        }
        Heard::Message(m) => m,
        Heard::Lost | Heard::Time => return false,
    };
    if m.kind != CALL || m.field(F_PATH) != SINGLE_PATH || m.field(F_SIGNATURE) != "ass" {
        return false;
    }
    let Some(key) = desk.single.as_ref().map(|part| part.memory.clone()) else { return false };
    let mut body = m.body.clone();
    let paths = body.texts();
    let token = body.text();
    if !token.is_empty() {
        desk.tell(Event::Token { token: token.into_owned(), now: false });
    }
    desk.tell_answer(&key, Answer::Paths(paths));
    desk.answer(m, "", &Writer::new());
    true
}
