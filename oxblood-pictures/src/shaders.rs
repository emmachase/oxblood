//! The shaders in shaders/ with the numbers they take, made by `ox shader`.

#[path = "../shaders/pane.rs"]
mod pane;
#[path = "../shaders/rings.rs"]
mod rings;

pub use pane::{PANE, Pane};
pub use rings::{RINGS, Rings};
