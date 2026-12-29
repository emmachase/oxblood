//! The program itself: what it was started with, its input and output, and its end.

use std::env;
use std::io::{self, BufRead, Write};
use std::process;
use std::thread;
use std::time::Duration;

use super::api::app;
use super::window::{on_first_thread, start_app};
use crate::objc::Obj;
use crate::objc::{Id, NsString, Pool, Receiver, class, msg};

unsafe extern "C" {
    safe fn clock_gettime_nsec_np(clock: u32) -> u64;
}

const CLOCK_UPTIME_RAW: u32 = 8;

/// Seconds from anywhere, which go on while the Mac sleeps no more than frames do.
pub fn seconds() -> f64 {
    clock_gettime_nsec_np(CLOCK_UPTIME_RAW) as f64 / 1.0e9
}

/// Sleeps, whatever happens.
pub fn pause(secs: f64) {
    thread::sleep(Duration::from_secs_f64(secs.max(0.0)));
}

/// Whether the program was started with this word.
pub fn started_with(word: &str) -> bool {
    env::args_os().skip(1).any(|w| w == word)
}

/// Waits for something on the standard input and adds it. False at its end.
pub fn read_input(to: &mut Vec<u8>) -> bool {
    let mut input = io::stdin().lock();
    let count = match input.fill_buf() {
        Ok(bytes) => {
            to.extend_from_slice(bytes);
            bytes.len()
        }
        Err(_) => 0,
    };
    input.consume(count);
    count > 0
}

/// Writes to the standard output.
pub fn write_output(text: &str) -> bool {
    let mut output = io::stdout().lock();
    output.write_all(text.as_bytes()).and_then(|()| output.flush()).is_ok()
}

/// Writes a line where the program was started, if that's a place that shows it.
pub fn complain(text: &str) -> bool {
    // In one piece, so that lines of several programs don't mix
    io::stderr().write_all(format!("{text}\n").as_bytes()).is_ok()
}

/// Says why the program can't go on, where it was started, and ends it. `in_box` also shows it to the user, who has to
/// close that first.
pub fn give_reason(title: &str, text: &str, in_box: bool) -> ! {
    complain(&format!("{title}: {text}"));
    // AppKit only works on the first thread, and that can be the reason
    if in_box && on_first_thread() {
        let _pool = Pool::open();
        start_app();
        // SAFETY: the types are those of NSApplication and NSAlert, which copies the texts, on the first thread
        unsafe {
            msg!(app(), c"activateIgnoringOtherApps:", fn(bool), true);
            let alert = msg!(class(c"NSAlert"), c"new", fn() -> Option<Id>);
            msg!(alert, c"setMessageText:", fn(Obj), NsString::new(title).obj());
            msg!(alert, c"setInformativeText:", fn(Obj), NsString::new(text).obj());
            msg!(alert, c"runModal", fn() -> i64);
        }
    }
    process::exit(1)
}
