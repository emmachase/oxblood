//! What an app asks its node, the tree and the system, apart from input: sizes, time and answers.

use crate::*;

/// Never, as a time in [`Ui::wake_at`].
pub const NEVER: f64 = 1.0e18;

impl Ui {
    /// One more frame in `secs` seconds even if nothing happens, at the latest. Declare it for as long as it matters:
    /// a toast that goes away, a tooltip that waits, "2 minutes ago".
    pub fn wake_in(&mut self, secs: f64) {
        self.wake_at = self.wake_at.min(self.now + secs.max(0.0));
    }

    /// Where the open node is in the window from the last layout, without motion, and zero in its first pass. When this
    /// frame's layout comes out different the app declares again, so what depends on it is right when it's seen.
    pub fn laid(&mut self) -> Rect {
        let kept = self.kept_here();
        kept.laid_read = true;
        kept.laid
    }

    /// Where a node is in the window, see [`Ui::laid`]. `None` when it isn't there.
    pub fn rect_of(&mut self, id: u64) -> Option<Rect> {
        let k = *self.index.get(&id)?;
        let kept = &mut self.kept[k as usize];
        if kept.seen + 1 < self.frame {
            return None;
        }
        kept.laid_read = true;
        Some(kept.laid)
    }

    /// Text in the open node was cut off, for a tooltip with all of it.
    pub fn was_cut(&mut self) -> bool {
        self.kept_here().cut
    }

    /// Changes the pointer over the open node after the fact, for when it depends on where in the node it is.
    pub fn cursor(&mut self, cursor: Cursor) {
        let n = self.here();
        self.nodes[n as usize].style.cursor = cursor;
    }

    /// What outlives the frame about the open node.
    pub(crate) fn kept_here(&mut self) -> &mut Kept {
        let k = self.nodes[self.here() as usize].kept;
        &mut self.kept[k as usize]
    }
}

/// What the system said to a question of [`Ui::ask`].
#[derive(Clone, Debug)]
pub struct Answered {
    pub key: String,
    pub answer: Answer,
}

impl Ui {
    /// Asks the system something. The answer comes some frames later to [`Ui::answer`] with the same key:
    /// ```ignore
    /// if ui.button("Open", style()) {
    ///     ui.ask("folder", Question::PickFolder { title: String::new(), folder: String::new() });
    /// }
    /// if let Some(Answer::Paths(paths)) = ui.answer("folder") { .. }
    /// ```
    pub fn ask(&mut self, key: &str, question: Question) {
        self.requests.push(Request::Ask { key: key.into(), question });
    }

    /// Gives an answer once. The app declares again after it, so everything is painted with what it changed.
    pub fn answer(&mut self, key: &str) -> Option<Answer> {
        let i = self.answers.iter().position(|a| a.key == key)?;
        let got = self.answers.remove(i);
        self.declare_again();
        Some(got.answer)
    }
}
