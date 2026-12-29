//! Editing text of many lines in a node that scrolls.

use crate::*;

/// How many line heights above and below what can be seen are declared too.
pub(crate) const AREA_SPARE: f32 = 4.0;

impl Ui {
    /// Edits text of any number of lines in the open node, which has to be `focusable` and `scroll_y`. Only the lines that
    /// can be seen are declared, so its length hardly matters. `lines` is how high the area gets before it scrolls, for the
    /// first layout.
    pub fn edit_area(&mut self, text: &mut String, lines: u32, how: Editing) -> EditReply {
        todo!()
    }

    /// The text of an area, for whoever asks what's in it.
    pub(crate) fn edited_text(&self, id: u64) -> String {
        todo!()
    }
}

/// A range of parts that are declared.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AreaSpan {
    pub(crate) from: usize,
    pub(crate) to: usize,
}
