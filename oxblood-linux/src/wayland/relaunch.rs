//! Starting the program again.

use std::ffi::OsStr;
use std::fs;
use std::process::{Child, Command};

pub use crate::sys::is_root;

/// Where the program's file was when it started. Once there's another in its place, Linux says that the old one is deleted.
fn program_file() -> String {
    let file = fs::read_link("/proc/self/exe").unwrap_or_default();
    without_deleted(&file.to_string_lossy()).to_owned()
}

fn without_deleted(path: &str) -> &str {
    path.strip_suffix(" (deleted)").unwrap_or(path)
}

/// Starts this program's file once more, in the same folder and with the same environment. False when it doesn't start.
pub fn relaunch<S: AsRef<OsStr>>(arguments: &[S]) -> bool {
    start_program(&program_file(), arguments).is_some()
}

fn start_program<S: AsRef<OsStr>>(file: &str, arguments: &[S]) -> Option<Child> {
    Command::new(file).args(arguments).spawn().ok()
}

#[cfg(test)]
mod tests;
