//! What an app asks its node, the tree and the system, apart from input: sizes, time and answers.

use crate::*;

/// Never, as a time in [`Ui::wake_at`].
pub const NEVER: f64 = 1.0e18;

impl Ui {
    /// One more frame in `secs` seconds even if nothing happens, at the latest. Declare it for as long as it matters:
    /// a toast that goes away, a tooltip that waits, "2 minutes ago".
    pub fn wake_in(&mut self, secs: f64) {
        todo!()
    }

    /// Where the open node is in the window from the last layout, without motion, and zero in its first pass. When this frame's layout
    /// comes out different the app declares again, so what depends on it is right when it's seen.
    pub fn laid(&mut self) -> Rect {
        todo!()
    }

    /// Where a node is in the window, see [`Ui::laid`]. `None` when it isn't there.
    pub fn rect_of(&mut self, id: u64) -> Option<Rect> {
        todo!()
    }

    /// Text in the open node was cut off, for a tooltip with all of it.
    pub fn was_cut(&mut self) -> bool {
        todo!()
    }

    /// Changes the pointer over the open node after the fact, for when it depends on where in the node it is.
    pub fn cursor(&mut self, cursor: Cursor) {
        todo!()
    }
}

#[derive(Clone, Debug)]
pub struct Answered {
    pub key: String,
    pub answer: Answer,
}

impl Ui {
    /// Asks the system something. The answer comes some frames later to [`Ui::answer`] with the same key:
    /// ```ignore
    /// if ui.button("Export") { ui.ask("export", .SaveFile { name: "data.json" }) }
    /// if ui.answer("export") is .Some(a) { .. }
    /// ```
    pub fn ask(&mut self, key: &str, question: Question) {
        todo!()
    }

    /// Gives an answer once. The app declares again after it, so everything is painted with what it changed.
    pub fn answer(&mut self, key: &str) -> Option<Answer> {
        todo!()
    }
}
