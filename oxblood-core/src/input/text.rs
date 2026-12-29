//! The pointer on plain text: links in it, and what's for them and for selecting, which is in `input_text_select`.

use crate::*;

/// The [`Para`] with the lines of a node's text, or [`NIL`] when it has no text or no layout yet.
pub(crate) fn para_of(ui: &Ui, n: u32) -> u32 {
    todo!()
}

/// From a point in the window to one in the text.
pub(crate) fn in_text(ui: &Ui, n: u32, at: Vec2) -> Vec2 {
    todo!()
}

/// The link under a point, 0 for none.
pub(crate) fn link_at(ui: &Ui, n: u32, at: Vec2) -> u32 {
    todo!()
}

impl Ui {
    /// The [`Span::link`] that was pressed in the open node or a text in it, 0 for none:
    /// `ui.rich { mut p => p.text("the docs", link: 1) }; if ui.clicked_span() == 1 { .. }`
    pub fn clicked_span(&mut self) -> u32 {
        todo!()
    }
}

/// The left button went down. `true` when a link took the press, so nothing around it gets it.
pub(crate) fn press_text(ui: &mut Ui, hit: u32, at: Vec2, clicks: u32, mods: Mods) -> bool {
    todo!()
}

/// The left button went up. `true` when something was selected, so it wasn't a click.
pub(crate) fn release_text(ui: &mut Ui, hit: u32, at: Vec2) -> bool {
    todo!()
}

/// How many points a second an area scrolls for each point the pointer is outside of it.
pub(crate) const EDGE_SPEED: f32 = 10.0;

pub(crate) const EDGE_MOST: f32 = 2500.0;

/// Scrolls an area on while the pointer at `to` is outside of it. `true` when it moved, and then there will be another frame.
pub(crate) fn scroll_past_edge(ui: &mut Ui, kept: u32, to: Vec2) -> bool {
    todo!()
}

/// What the pointer looks like over plain text, when its style doesn't say.
pub(crate) fn text_cursor(ui: &Ui, n: u32) -> Cursor {
    todo!()
}
