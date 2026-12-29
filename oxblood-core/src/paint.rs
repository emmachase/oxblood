//! Writes the [`Scene`] from the tree, node by node as [`Ui::order`] has them.
//!
//! [`Kept::shown`] is taken as where a node is in the window with scrolling and `x`/`y`, but without any `scale` or
//! `rotate`, its own or those around it. Those are put on top here, around the middle of the node that has them.

mod brush;
mod picture;
mod text;

use crate::*;

pub use brush::*;
pub use picture::*;
pub use text::*;

pub(crate) const NOW_SCALE: usize = 6;

pub(crate) const NOW_ROTATE: usize = 7;

pub(crate) const NOW_OPACITY: usize = 8;

pub(crate) const NOW_BLUR: usize = 9;

pub(crate) const NOW_BG: usize = 10;

pub(crate) const NOW_FG: usize = 14;

pub(crate) const NOW_BORDER_COLOR: usize = 18;

pub(crate) const NOW_BORDER: usize = 22;

pub(crate) const NOW_RADIUS: usize = 23;

pub(crate) const NOW_SHADOW: usize = 24;

/// Less than half a step of 8 bits
pub(crate) const SEEN: f32 = 0.002;

impl Ui {
    /// Every glyph has to be sent again. Hosts call [`Ui::resend`].
    pub(crate) fn forget_atlas(&mut self) {
        todo!()
    }
}

pub(crate) fn paint(ui: &mut Ui) {
    todo!()
}

/// A canvas that keeps its drawing and has this many marks gets a layer, so the GPU can keep it too
pub(crate) const KEPT_MARKS: u32 = 256;

#[inline]
pub(crate) fn touches(a: Rect, b: Rect) -> bool {
    todo!()
}

defaults! {
    /// Where a node can be seen through: in `all`, but not in `clear`. Everywhere if nothing is said.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Faint {
        pub(crate) all: Rect = Rect { x: - 1000000.0, y: - 1000000.0, w: 2000000.0, h: 2000000.0 },
        pub(crate) clear: Rect = Rect { ..Rect::DEFAULT },
    }
}

/// Enough to say yes without looking further
pub(crate) const FADE_CHECKS: usize = 24;
