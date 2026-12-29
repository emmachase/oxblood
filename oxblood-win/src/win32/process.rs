//! The program itself: what it was started with, its output, and its end.

use std::io::{self, BufRead};
use std::process;
use std::ptr;

use super::sys::{
    CommandLineToArgvW, GetCommandLineW, GetStdHandle, Hwnd, LocalFree, MessageBoxW, QueryPerformanceCounter,
    QueryPerformanceFrequency, WriteFile, units_at,
};
use super::translate::{narrow, wide};

const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const STD_ERROR_HANDLE: u32 = -12i32 as u32;

/// A clock for motion.
pub fn seconds() -> f64 {
    let (mut n, mut per) = (0, 1);
    QueryPerformanceCounter(&mut n);
    QueryPerformanceFrequency(&mut per);
    n as f64 / per as f64
}

/// Whether the program was started with this word.
pub fn started_with(word: &str) -> bool {
    // SAFETY: the line ends in a 0 and stays for as long as the program
    has_word(&narrow(&unsafe { units_at(GetCommandLineW()) }), word)
}

fn has_word(line: &str, word: &str) -> bool {
    line.split(' ').any(|w| w.trim() == word)
}

/// What the program was started with, without its own name.
pub fn arguments() -> Vec<String> {
    // SAFETY: the line ends in a 0 and stays for as long as the program
    unsafe { arguments_in(GetCommandLineW()) }
}

/// The words of a command line after the first, which has rules of its own.
///
/// # Safety
///
/// It's a text that ends in a 0.
pub(super) unsafe fn arguments_in(line: *const u16) -> Vec<String> {
    let mut count = 0;
    // SAFETY: the caller answers for the line. What comes back is a list of `count` texts, in one piece of memory that's
    // ours to free.
    unsafe {
        let list = CommandLineToArgvW(line, &mut count);
        if list.is_null() {
            return Vec::new();
        }
        let out = (1..count as usize).map(|i| narrow(&units_at(*list.add(i)))).collect();
        LocalFree(list.cast());
        out
    }
}

/// Writes a line where the program was started, if that's a place that shows it.
pub fn complain(text: &str) -> bool {
    write_to(STD_ERROR_HANDLE, &format!("{text}\n"))
}

/// Writes to the standard output.
pub fn write_output(text: &str) -> bool {
    write_to(STD_OUTPUT_HANDLE, text)
}

/// Not with `std`, which says that all went well when a program has no output. A pipe may take less than all of it at
/// once.
fn write_to(which: u32, text: &str) -> bool {
    let to = GetStdHandle(which);
    let mut left = text.as_bytes();
    while !left.is_empty() {
        let mut wrote = 0;
        // SAFETY: the bytes are there for as long as the call takes, as it comes back when they're written
        let done = !to.is_null()
            && unsafe { WriteFile(to, left.as_ptr(), left.len() as u32, &mut wrote, ptr::null_mut()) } != 0;
        if !done {
            return false;
        }
        left = &left[wrote as usize..];
    }
    true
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

/// Says why the program can't go on, where it was started or in a box, and ends it.
pub fn give_reason(title: &str, text: &str) -> ! {
    if !complain(&format!("{title}: {text}")) {
        const MB_ICONERROR: u32 = 0x10;
        // SAFETY: both texts end in a 0 and stay until the user has closed the box
        unsafe { MessageBoxW(Hwnd::NONE, wide(text).as_ptr(), wide(title).as_ptr(), MB_ICONERROR) };
    }
    process::exit(1)
}

#[cfg(test)]
mod tests;
