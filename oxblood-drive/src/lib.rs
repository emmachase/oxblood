//! Lets a coding agent, a test or a script see and use an app made with oxblood. Knows nothing of processes, files or
//! windows: whoever runs the app hands over lines, trees and pictures.

#![forbid(unsafe_code)]

/// Leaves the function with a [`Refused`].
macro_rules! refuse {
    ($($why:tt)*) => {
        return Err($crate::Refused::new(format!($($why)*)))
    };
}

mod asks;
mod command;
#[cfg(test)]
mod core_tests;
mod drive;
mod explain;
pub mod json;
mod lint;
mod page;
mod pattern;
mod picture;
mod plan;
pub mod png;
#[cfg(test)]
mod pretend;
mod refs;
mod select;
mod wire;

use oxblood_core::{Kept, Node, Ui};

pub use asks::*;
pub use command::*;
pub use drive::*;
pub use explain::*;
pub use lint::*;
pub use page::*;
pub use pattern::*;
pub use picture::*;
pub(crate) use plan::*;
pub use refs::*;
pub use select::*;
pub use wire::*;

/// Why something can't be done, as it's told to who asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub why: String,
}

impl Refused {
    pub(crate) fn new(why: impl Into<String>) -> Self {
        Self { why: why.into() }
    }
}

fn node(ui: &Ui, n: u32) -> &Node {
    &ui.nodes[n as usize]
}

/// The kept half of node `n`.
fn kept(ui: &Ui, n: u32) -> &Kept {
    &ui.kept[node(ui, n).kept as usize]
}

/// Every node of this frame by its index.
fn all_nodes(ui: &Ui) -> std::ops::Range<u32> {
    0..ui.nodes.len() as u32
}
