//! The line between two parts of a window that can be dragged:
//!
//! ```ignore
//! ui.row(h: .Fill) { ui =>
//!     ui.col(w: .Px(app.side)) { ui => .. }
//!     let _ = ui.splitter("Sidebar", mut app.side, range(160.0, 400.0), reset: 240.0)
//!     ui.col(w: .Fill) { ui => .. }
//! }
//! ```

use crate::*;

options! {
    /// How a splitter works, after its label, value and limits.
    #[derive(Clone, Debug)]
    pub struct Splitting {
        /// The size is that of what comes after it, for a panel at the right or the bottom
        pub after: bool = false,
        /// What a double click or Enter goes back to, what it was at first when it isn't set
        pub reset: f32 = UNSET,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct SplitPlace {
        pub(crate) known: bool = false,
        pub(crate) first: f32 = 0.0,
        pub(crate) from: f32 = 0.0,
    }
}

/// How far an arrow key moves it, and Page Up and Page Down
pub(crate) const SPLIT_STEP: f32 = 8.0;

pub(crate) const SPLIT_PAGE: f32 = 64.0;

impl Ui {
    /// Changes `size`, in points, of the part before it, by dragging or with arrow keys, Home and End. In a row it stands,
    /// in a column it lies. True when the user changed it.
    pub fn splitter(&mut self, label: &str, size: &mut f32, limits: Range, how: Splitting) -> bool {
        todo!()
    }
}
