//! Things that are on or off, and one of several: checkboxes, switches, radio groups and segmented controls.
//! All of them say `true` when the user changed them.

use crate::*;

/// The space between lines of a label, so its first line is known to be as high as the box beside it
pub(crate) const LABEL_LINE: f32 = 1.4;

impl Ui {
    /// `ui.checkbox("Remember me", mut app.remember)`. With an empty text and a `label` it's only the box.
    pub fn checkbox(&mut self, label: &str, on: &mut bool, style: Style) -> bool {
        todo!()
    }

    /// A checkbox that can also be `.Mixed`, for one that stands for several. Pressing it then turns all of them on.
    pub fn checkbox_mixed(&mut self, label: &str, state: &mut Checked, style: Style) -> bool {
        todo!()
    }

    /// One of several, all of them seen: `ui.radio_group("Size", mut app.size, ["Small", "Large"])`. `flow: .Row` puts them
    /// beside each other. An index that's none of the items chooses none. For more than texts see [`Ui::choices`].
    pub fn radio_group(&mut self, label: &str, chosen: &mut usize, items: &[String], style: Style) -> bool {
        todo!()
    }

    /// On or off, with its label in front. Takes effect at once, otherwise a checkbox is the right one.
    /// `w: .Fill` puts the label and the switch at the two ends.
    pub fn switch(&mut self, label: &str, on: &mut bool, style: Style) -> bool {
        todo!()
    }

    /// The part of a switch that moves.
    pub(crate) fn switch_track(&mut self, size: f32, row: ChoiceRow, on: bool) {
        todo!()
    }

    /// One of a few, beside each other and as wide as the widest: `ui.segmented("View", mut app.view, ["List", "Grid"])`.
    /// The marker slides to the chosen one.
    pub fn segmented(&mut self, label: &str, chosen: &mut usize, items: &[String], style: Style) -> bool {
        todo!()
    }
}

/// What the parts of a checkbox and the like need to know about the row they're in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChoiceRow {
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    /// Around the box, when the row has the focus
    pub(crate) ring: Shadow,
    /// Between the ring and what's filled with a strong color, as in [`Theme::ring_gap`]
    pub(crate) gap: f32,
    pub(crate) colors: ToneColors,
}

impl Ui {
    /// Opens a row that's pressed as a whole, with a box and a label in it.
    pub(crate) fn start_choice(&mut self, label: &str, role: Role, style: Style) -> ChoiceRow {
        todo!()
    }

    /// The box of a checkbox with what's in it.
    pub(crate) fn check_box(&mut self, size: f32, row: ChoiceRow, state: Checked) {
        todo!()
    }

    /// The circle of a radio button.
    pub(crate) fn radio_box(&mut self, size: f32, row: ChoiceRow, on: bool) {
        todo!()
    }

    /// Two sides of a box, turned. It grows into view.
    pub(crate) fn check_mark(&mut self, side: f32, color: Color, shown: bool) {
        todo!()
    }
}

/// The group that a radio button is in: its id, the scope around it and how many there are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChoiceGroup {
    pub(crate) id: u64,
    pub(crate) scope: u64,
    pub(crate) count: usize,
}

impl ChoiceGroup {
    /// The id of what's declared with the key "item" in `ui.each(i)` right in the group.
    pub(crate) fn item(self, i: usize) -> usize {
        todo!()
    }
}

impl Ui {
    /// Chooses the open one, and gives it the focus.
    pub(crate) fn chose(&mut self, chosen: &mut usize, i: usize) -> bool {
        todo!()
    }

    /// For the open one of several, the `i`th: chooses it when it's pressed, or another one by arrow keys. Only the chosen
    /// one can have the focus, so Tab goes to it and past the others. `true` when the choice changed.
    pub(crate) fn choose_one(&mut self, chosen: &mut usize, i: usize, g: ChoiceGroup) -> bool {
        todo!()
    }
}
