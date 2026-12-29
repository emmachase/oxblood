//! oxblood on macOS: windows and input with AppKit, text with Core Text, and the renderer on Metal.
//!
//! With `--cfg oxblood_pretend` the renderer alone is built, for any system. It has to be linked with a pretend Metal, see
//! `pretend/run.sh`.

#[cfg(target_os = "macos")]
pub mod cocoa;
#[cfg(target_os = "macos")]
pub mod coretext;
#[cfg(any(target_os = "macos", test))]
mod geometry;
#[cfg(any(target_os = "macos", oxblood_pretend))]
pub mod metal;
#[cfg(any(target_os = "macos", oxblood_pretend))]
mod objc;

// What needs nothing of macOS is tested on other systems too. There nobody but the tests uses it.
#[cfg(all(test, not(target_os = "macos")))]
#[allow(dead_code)]
mod cocoa {
    mod endings;
    mod frame;
    mod keys;
    mod queue;
    mod scroll;
}
#[cfg(all(test, not(target_os = "macos")))]
#[allow(dead_code)]
mod coretext {
    mod line;
    mod picture;
    mod settings;
    mod style;
}
