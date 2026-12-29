//! Short messages at the edge of the window that go away on their own. They can be sent from anywhere there's a `ui`,
//! and the app keeps nothing:
//! ```ignore
//! if ui.button("Archive") {
//!     archive(mut app)
//!     ui.toast("Archived", key: "archived", action: "Undo")
//! }
//! if ui.toast_pressed("archived") { bring_back(mut app) }
//! ```
//! They stack at the bottom right, or where `ui.toast_place` says: `ui.toast_place = .Top`, and as far from the edges as
//! `ui.toast_pad` says. For one with more in it than texts, a node with `place: .Window` does the same with whatever is in it.

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct ToastOptions {
        /// A toast with the same key is replaced and starts over. Without one, that's the text.
        pub key: Str = Str::EMPTY,
        /// The label of a button in it, see [`Ui::toast_pressed`]
        pub action: Str = Str::EMPTY,
        /// `.Danger` is told to assistive technology at once
        pub tone: Tone = Tone::Plain,
        /// Before the text, as in [`Ui::icon`], in the color of the tone
        pub icon: Str = Str::EMPTY,
        /// Smaller, below the text
        pub detail: Str = Str::EMPTY,
        /// How long it's there while nobody looks at it. 0 for until it's closed. By default 4, or 8 with an action.
        pub secs: f32 = UNSET,
    }
}

defaults! {
    /// The messages that are there, the oldest first.
    #[derive(Clone, Debug)]
    pub(crate) struct Toasts {
        pub(crate) items: Vec<Toast> = Vec::new(),
        /// Key of the one whose action was pressed, and the pass that saw it
        pub(crate) pressed: Str = Str::EMPTY,
        pub(crate) pressed_in: u64 = 0,
        /// The pointer or the focus is on one, so time stands still
        pub(crate) held: bool = false,
        /// When time was last taken off
        pub(crate) at: f64 = 0.0,
        /// The box around them stays this long after the last, so that one can leave with motion
        pub(crate) until: f64 = 0.0,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Toast {
    pub(crate) key: String,
    pub(crate) text: String,
    pub(crate) detail: String,
    pub(crate) icon: String,
    pub(crate) action: String,
    pub(crate) tone: Tone,
    pub(crate) left: f64,
    pub(crate) forever: bool,
}

pub(crate) const TOASTS_MOST: usize = 4;

pub(crate) const TOAST_WIDE: f32 = 380.0;

impl Ui {
    /// Shows a message at the edge of the window.
    pub fn toast(&mut self, text: &str, options: ToastOptions) {
        todo!()
    }

    /// The action of the toast with this key was pressed. True once.
    pub fn toast_pressed(&mut self, key: &str) -> bool {
        todo!()
    }

    /// Takes a toast away before its time.
    pub fn close_toast(&mut self, key: &str) {
        todo!()
    }

    /// Declares the toasts, after everything else in a frame.
    pub(crate) fn show_toasts(&mut self) {
        todo!()
    }
}

pub(crate) const PASSES_OF_FRAME: usize = 4;

pub(crate) const CROSS_ICON: &str =
    "M6.4 5L12 10.6 17.6 5 19 6.4 13.4 12l5.6 5.6-1.4 1.4-5.6-5.6L6.4 19 5 17.6l5.6-5.6L5 6.4z";
