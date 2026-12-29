//! Windows on macOS with AppKit: their input, clipboard, input methods and dialogs. All of this has to be called on the
//! program's first thread, which is the only one AppKit works on, except [`Waker::wake`].
//!
//! ```no_run
//! # fn main() -> Result<(), oxblood_mac::cocoa::NotOpened> {
//! use oxblood_mac::cocoa::{FOREVER, Options, Show, Window, wait};
//! let win = Window::open(Options { title: "Counter".into(), w: 420.0, h: 280.0, ..Options::default() })?;
//! // The renderer gets `win.layer()`
//! loop {
//!     wait([&win], FOREVER);
//!     for event in win.events() { /* .. */ }
//!     // Draw a frame, together with the window if it `is_resizing()`, then:
//!     win.presented();
//!     win.show(Show::Usual);
//! }
//! # }
//! ```

mod api;
mod dialogs;
mod endings;
mod frame;
mod keys;
mod process;
mod pump;
mod queue;
mod scroll;
mod state;
mod typing;
mod view;
mod window;

pub use frame::{Area, Part};
pub use process::{complain, give_reason, pause, read_input, seconds, started_with, write_output};
pub use pump::{FOREVER, Waker, Woke, wait};
pub use window::{Look, NotOpened, Options, Placement, Show, Window};

/// The class of the views
const VIEW: &std::ffi::CStr = c"OxbloodView";

#[cfg(test)]
mod tests;
