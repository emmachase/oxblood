//! Radio buttons, switches and checkboxes with anything in them: a picture, a description, a whole card. The row is
//! pressed as a whole, and what's called first in it says what it is.
//! ```ignore
//! ui.choices("Plan", gap: 8.0) { ui =>
//!     for p in app.plans { ui.choice(key: p.name.clone(), pad: 12.0, radius: 8.0, border: 1.0) { ui =>
//!         if ui.choose(mut app.plan, p.id) { save(app) }
//!         ui.choice_mark()
//!         ui.icon(p.icon)
//!         ui.col { ui =>
//!             ui.text(p.name)
//!             ui.text(p.detail, fg: ui.theme.muted)
//!         }
//!     } }
//! }
//! ```

use crate::*;

/// A row of [`Ui::choice`] while it's declared.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenChoice {
    pub(crate) node: u32,
    pub(crate) row: ChoiceRow,
    pub(crate) checked: Checked,
}

impl OpenChoice {
    pub(crate) fn new(node: u32, row: ChoiceRow) -> Self {
        Self { node, row, checked: Checked::None }
    }
}

/// A group of [`Ui::choices`] while it's declared, with its items in [`Rolls::choice_items`] from `first` on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenChoices {
    pub(crate) first: usize,
    /// One of them is the chosen one
    pub(crate) any: bool,
    /// The arrow key that was pressed on an item
    pub(crate) key: Option<Key>,
    pub(crate) from: usize,
}

impl OpenChoices {
    pub(crate) fn new(first: usize) -> Self {
        Self { first, any: false, key: None, from: 0 }
    }
}

defaults! {
    /// An arrow key goes to this one, which chooses itself when it's declared.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ChoiceNote {
        pub(crate) id: u64 = 0,
        pub(crate) frame: u64 = 0,
    }
}

impl Ui {
    /// One of several: what's inside with [`Ui::choose`] belongs together, wherever it is in there. Tab stops once, at the
    /// chosen one, and arrow keys, Home and End choose another. `flow` and the rest of the style lay them out.
    pub fn choices(&mut self, label: &str, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// A row that's pressed as a whole, with anything in it. Call one of these first in it: [`Ui::choose`] for one of several,
    /// [`Ui::flip`] for a switch, [`Ui::check`] for a checkbox. Its name is the text inside, or `label` when there is none.
    /// It has no look of its own but the ring around it when it has the focus.
    pub fn choice(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// First in a [`Ui::choice`]: it stands for `value`, and pressing it makes `chosen` that. `true` when it changed.
    pub fn choose<T: Eq>(&mut self, chosen: &mut T, value: T) -> bool {
        todo!()
    }

    /// First in a [`Ui::choice`]: it's a switch, which takes effect at once. `true` when it changed.
    pub fn flip(&mut self, on: &mut bool) -> bool {
        todo!()
    }

    /// First in a [`Ui::choice`]: it's a checkbox. `true` when it changed.
    pub fn check(&mut self, on: &mut bool) -> bool {
        todo!()
    }

    /// The circle, box or switch of the [`Ui::choice`] around it, anywhere in there. Leave it out if the row shows by itself
    /// what's chosen.
    pub fn choice_mark(&mut self) {
        todo!()
    }
}
