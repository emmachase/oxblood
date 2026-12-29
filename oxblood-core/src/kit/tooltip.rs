//! A few words about what's under the pointer or has the keyboard focus.
//! ```ignore
//! if ui.button("Save") { save(mut app) }
//! ui.tip("Saves the file", anchor: ui.last_id())
//! ui.row { ui => ui.tip("About the whole row") }
//! ```

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct TipOptions {
        pub place: Place = Place::Above,
        /// What it's about, the open node when 0. See [`Ui::last_id`].
        pub anchor: u64 = 0,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    /// What tooltips remember. Only one is there at a time.
    #[derive(Clone, Debug)]
    pub(crate) struct TipTime {
        /// The node it's about, 0 for none, and since when
        pub(crate) owner: u64 = 0,
        pub(crate) since: f64 = 0.0,
        pub(crate) shown: bool = false,
        /// It doesn't wait, because another one was there just before or it came by keyboard
        pub(crate) at_once: bool = false,
        /// Was pressed, so it's known what it does
        pub(crate) pressed: bool = false,
        /// When one was last taken away
        pub(crate) hidden_at: f64 = - 10.0,
        /// The nodes with a tooltip that have the pointer on them, in this pass and in the last one, with their depth
        pub(crate) pass: u64 = 0,
        pub(crate) over: Vec<TipOver> = Vec::new(),
        pub(crate) before: Vec<TipOver> = Vec::new(),
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TipOver {
    pub(crate) id: u64,
    pub(crate) depth: u32,
}

pub(crate) const TIP_WAIT: f64 = 0.5;

/// So long after one is gone, the next one comes at once
pub(crate) const TIP_AGAIN: f64 = 0.4;

pub(crate) const TIP_WIDE: f32 = 280.0;

impl Ui {
    /// Says something about the open node or `anchor` when the pointer rests on it, or when it gets the focus by keyboard.
    /// The pointer goes through it, and of nodes in each other the innermost one's is shown.
    pub fn tip(&mut self, text: &str, options: TipOptions) {
        todo!()
    }
}
