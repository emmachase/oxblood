//! A native GUI library: code that reads like immediate mode, a retained tree that remembers and animates, and drawing
//! straight on Direct3D 12, Vulkan and Metal.
//!
//! ```no_run
//! use oxblood as ox;
//! use oxblood::style;
//!
//! fn view(count: &mut i64, ui: &mut ox::Ui) {
//!     let bg = ui.theme.bg;
//!     ui.col(style().fill().center().gap(16.0).bg(bg), |ui| {
//!         ui.text(&count.to_string(), style().size(48.0).bold());
//!         if ui.button("More", style().accent()) {
//!             *count += 1;
//!         }
//!     });
//! }
//!
//! fn main() {
//!     let mut count = 0;
//!     let mut win = ox::open(ox::window("Counter", 420.0, 280.0));
//!     while win.frame() {
//!         view(&mut count, &mut win.ui);
//!     }
//! }
//! ```

mod bar;
mod desktop;
mod drive;
mod inbox;
#[cfg(any(target_os = "linux", test))]
mod menu;
mod options;
#[cfg_attr(target_os = "linux", path = "platform/linux.rs")]
#[cfg_attr(target_os = "macos", path = "platform/mac.rs")]
#[cfg_attr(windows, path = "platform/windows.rs")]
mod platform;
mod relaunch;
mod window;

pub use bar::BarPart;
pub use desktop::{Placement, TrayIcon, start_at_login, starts_at_login};
pub use inbox::{Inbox, Outbox};
pub use options::{Backdrop, WindowOptions, window};
pub use oxblood_core::*;
pub use relaunch::{Relaunch, is_elevated, relaunch};
pub use window::{CantOpen, Waker, Window, fonts, frames, headless, open, try_open};

/// Compiles the code blocks of the documentation, so that they stay right.
#[cfg(doctest)]
mod documentation {
    #[doc = include_str!("../../README.md")]
    mod readme {}
    #[doc = include_str!("../../docs/DESIGN.md")]
    mod design {}
    #[doc = include_str!("../../docs/apps.md")]
    mod apps {}
    #[doc = include_str!("../../docs/widgets.md")]
    mod widgets {}
}
