//! Starting the program again: after it replaced its own file, or with the rights of an administrator.

use std::env;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr;

use super::desk::next_window;
use super::sys::*;
use super::translate::wide;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launched {
    Started,
    /// The user said no to the question for an administrator
    Refused,
    Failed,
}

/// Starts this program's file once more, in the same folder. With `elevated` Windows asks the user for the rights of an
/// administrator, and this waits for the answer. When it started, this program should end: until then a new one that calls
/// [`Window::single`](super::Window::single) waits for it.
pub fn relaunch(arguments: &[&str], elevated: bool) -> Launched {
    // The file is where it was when this started: a new one in its place counts
    let Ok(file) = env::current_exe() else { return Launched::Failed };
    let folder = env::current_dir().unwrap_or_default();
    let verb = if elevated { "runas" } else { "open" };
    // First, because the new one may look before this goes on
    mark_leaving(true);
    let got = launch(&file.to_string_lossy(), &command_line(arguments), &folder.to_string_lossy(), verb, 1);
    if got != Launched::Started {
        mark_leaving(false);
    }
    got
}

fn launch(file: &str, arguments: &str, folder: &str, verb: &str, show: i32) -> Launched {
    let [verb, file, arguments, folder] = [verb, file, arguments, folder].map(wide);
    let mut info = ShellRun {
        size: size_of::<ShellRun>() as u32,
        // It's done when this returns, Windows shows no message of its own when it fails, and doesn't ask about a file
        // that was downloaded, since the user has started the program already
        flags: 0x100 | 0x400 | 0x80_0000,
        // Windows asks its question in front of this one
        window: next_own(Hwnd::NONE).unwrap_or_default(),
        verb: verb.as_ptr(),
        file: file.as_ptr(),
        arguments: arguments.as_ptr(),
        folder: folder.as_ptr(),
        show,
        module: 0,
        list: ptr::null_mut(),
        class: ptr::null(),
        key: 0,
        hot_key: 0,
        monitor: 0,
        process: ptr::null_mut(),
    };
    // SAFETY: all texts end in a 0 and stay until this is back
    let ok = unsafe { ShellExecuteExW(&mut info) } != 0;
    launched(ok, GetLastError())
}

fn launched(ok: bool, code: u32) -> Launched {
    const ERROR_CANCELLED: u32 = 1223;
    match code {
        _ if ok => Launched::Started,
        ERROR_CANCELLED => Launched::Refused,
        _ => Launched::Failed,
    }
}

/// Arguments as one text, from which [`arguments`](super::arguments) and the C library of every program get the same ones
/// back.
fn command_line(arguments: &[&str]) -> String {
    let mut out = String::new();
    for argument in arguments {
        if !out.is_empty() {
            out.push(' ');
        }
        push_quoted(&mut out, argument);
    }
    out
}

/// Backslashes only mean themselves twice when a quote follows, also the one that ends the argument.
fn push_quoted(out: &mut String, argument: &str) {
    if !argument.is_empty() && !argument.contains([' ', '\t', '\n', '"']) {
        out.push_str(argument);
        return;
    }
    out.push('"');
    let mut slashes = 0;
    for c in argument.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes + 1));
                slashes = 0;
            }
            _ => slashes = 0,
        }
        out.push(c);
    }
    out.extend(std::iter::repeat_n('\\', slashes));
    out.push('"');
}

/// A name for windows of programs that are about to end because they started themselves again.
const LEAVING: [u16; 16] = ascii(b"oxblood:leaving\0");

/// This program's next window after `at`.
fn next_own(mut at: Hwnd) -> Option<Hwnd> {
    loop {
        at = next_window(at)?;
        let mut process = 0;
        GetWindowThreadProcessId(at, &mut process);
        if process == GetCurrentProcessId() {
            return Some(at);
        }
    }
}

fn mark_leaving(on: bool) {
    let mut at = Hwnd::NONE;
    while let Some(own) = next_own(at) {
        // SAFETY: the name ends in a 0
        unsafe {
            if on {
                SetPropW(own, LEAVING.as_ptr(), 1);
            } else {
                RemovePropW(own, LEAVING.as_ptr());
            }
        }
        at = own;
    }
}

pub(super) fn is_leaving(window: Hwnd) -> bool {
    // SAFETY: the name ends in a 0
    unsafe { GetPropW(window, LEAVING.as_ptr()) != 0 }
}

/// Whether this program has the rights of an administrator.
pub fn is_elevated() -> bool {
    const TOKEN_QUERY: u32 = 8;
    const TOKEN_ELEVATION: u32 = 20;
    // What `GetCurrentProcess` returns
    let this_process: RawHandle = ptr::without_provenance_mut(usize::MAX);
    let mut token = ptr::null_mut();
    // SAFETY: it writes a handle that's ours to close
    let token = unsafe {
        if OpenProcessToken(this_process, TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        OwnedHandle::from_raw_handle(token)
    };
    let (mut on, mut needed) = (0u32, 0);
    // SAFETY: a TOKEN_ELEVATION is one number of 32 bits
    let ok = unsafe {
        GetTokenInformation(token.as_raw_handle(), TOKEN_ELEVATION, (&raw mut on).cast(), 4, &mut needed) != 0
    };
    ok && on != 0
}

#[cfg(test)]
mod tests;
