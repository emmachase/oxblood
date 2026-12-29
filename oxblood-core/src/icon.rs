//! Icons as text: the `d` of an SVG path, or several parts with `|` between them. What a part starts with says how
//! it's drawn, in this order:
//! ```ignore
//! "M4 4h16v16H4z"                     filled in the text color
//! "~2 M4 6h16|~2 M4 12h10"            two lines, 2 wide with round ends
//! "~2b M4 6h16"                       with ends cut off straight
//! "! M2 2h20v20H2zM8 8h8v8H8z"        holes are where it overlaps itself
//! "#d11f3a M4 4h8v8H4z|M12 12h8v8z"   the first in its own color
//! ```
//! Icon sets give SVG files. `sp svg file.svg` prints the text for one, and [`svg`] makes it while the app runs.

use crate::*;

defaults! {
    /// One of the parts, all in the same view.
    #[derive(Clone, Debug)]
    pub(crate) struct IconPart {
        pub(crate) ops: Vec<PathOp> = Vec::new(),
        /// 0 when it's filled
        pub(crate) width: f32 = 0.0,
        pub(crate) cap: Cap = Cap::Round,
        pub(crate) even_odd: bool = false,
        pub(crate) color: Color = NO_COLOR,
    }
}

/// Icons that were read, kept for as long as the window.
#[derive(Clone, Debug)]
pub(crate) struct Icons {
    pub(crate) index: IdMap<u32>,
    pub(crate) read: Vec<Vec<IconPart>>,
}

impl Icons {
    pub(crate) fn new() -> Icons {
        todo!()
    }

    pub(crate) fn find(&mut self, text: &str) -> u32 {
        todo!()
    }
}
