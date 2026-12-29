//! The platform-independent part of oxblood: the tree, layout, motion, input, painting and widgets.
//! It reaches nothing outside the program.

#![forbid(unsafe_code)]
// While porting: goes when no `todo!()` is left
#![allow(unused_variables, dead_code, unused_imports, private_interfaces)]

#[macro_use]
mod options;

mod ask;
mod atlas;
mod canvas;
mod color;
mod edit;
mod event;
mod focus;
mod font_names;
mod fonts;
mod frame;
mod geom;
mod icon;
mod id_map;
mod images;
mod input;
mod kit;
mod layers;
mod layout;
mod motion;
mod order;
mod outline;
mod paint;
mod path;
mod requests;
mod scene;
mod scroll;
mod sdf;
mod semantics;
mod small_str;
mod style;
mod svg;
#[cfg(test)]
mod test_support;
mod text;
mod theme;
mod tree;
mod ui;

use std::collections::HashMap;

pub use ask::*;
pub use atlas::*;
pub use canvas::*;
pub use color::*;
pub use edit::*;
pub use event::*;
pub use focus::*;
pub use font_names::*;
pub use fonts::*;
pub use frame::*;
pub use geom::*;
pub use icon::*;
pub use id_map::*;
pub use images::*;
pub use input::*;
pub use kit::*;
pub use layers::*;
pub use layout::*;
pub use motion::*;
pub use options::Arg;
pub use order::*;
pub use outline::*;
pub use paint::*;
pub use path::*;
pub use requests::*;
pub use scene::*;
pub use scroll::*;
pub use sdf::*;
pub use semantics::*;
pub use small_str::*;
pub use style::*;
pub use svg::*;
pub use text::*;
pub use theme::*;
pub use tree::*;
pub use ui::*;
