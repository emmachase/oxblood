//! The program itself: what it was started with, its input and output, and its end.

use std::fs;
use std::io::{self, BufRead, Write};
use std::process::Command;
use std::thread;
use std::time::Duration;

/// The program's file and its arguments.
fn command_line() -> Vec<String> {
    words_in("/proc/self/cmdline")
}

/// What's in the environment under this name since the program started, or nothing.
pub fn variable(name: &str) -> String {
    let words = words_in("/proc/self/environ");
    let value = words.iter().find_map(|word| word.strip_prefix(name)?.strip_prefix('='));
    value.unwrap_or_default().to_owned()
}

fn words_in(file: &str) -> Vec<String> {
    words_of(&fs::read(file).unwrap_or_default())
}

/// Each word ends with a zero.
pub(super) fn words_of(bytes: &[u8]) -> Vec<String> {
    let words = bytes.split_inclusive(|b| *b == 0).filter_map(|word| word.strip_suffix(&[0]));
    words.map(|word| String::from_utf8_lossy(word).into_owned()).collect()
}

/// Whether the program was started with this word.
pub fn started_with(word: &str) -> bool {
    command_line().iter().skip(1).any(|w| w == word)
}

/// What the program was started with, without its own name.
pub fn arguments() -> Vec<String> {
    command_line().into_iter().skip(1).collect()
}

/// The name of the program's file, which its `.desktop` file should have too.
pub fn program_name() -> String {
    match command_line().first() {
        Some(file) => file.rsplit('/').next().unwrap_or_default().to_owned(),
        None => "oxblood".to_owned(),
    }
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

/// Writes a line where the program was started.
pub fn complain(text: &str) -> bool {
    // In one piece, so that lines of several programs don't mix
    io::stderr().write_all(format!("{text}\n").as_bytes()).is_ok()
}

/// Says why the program can't go on and ends it.
pub fn give_reason(title: &str, text: &str) -> ! {
    complain(&format!("{title}: {text}"));
    std::process::exit(1)
}

/// Sleeps, whatever happens.
pub fn pause(secs: f64) {
    thread::sleep(Duration::from_secs_f64(secs.max(0.0)));
}

/// Opens an address with the user's browser, mail program and so on. The shell in between ends at once and leaves
/// what it started to the system.
pub fn open_url(url: &str) {
    // Not an option for xdg-open
    if url.is_empty() || url.starts_with('-') {
        return;
    }
    // Without a shell or xdg-open there's nobody who could open it
    let _ = Command::new("sh").args(["-c", "xdg-open \"$0\" > /dev/null 2>&1 &", url]).status();
}
