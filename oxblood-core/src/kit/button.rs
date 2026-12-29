//! Things to press: buttons, buttons that stay down, groups of them, and links. All of them say `true` once when they're
//! pressed with the pointer, or with Enter or Space.

use crate::*;

impl Ui {
    /// `if ui.button("Save", tone: .Accent) { .. }`
    pub fn button(&mut self, label: &str, style: Style) -> bool {
        todo!()
    }

    /// A button with anything in it: `if (ui.button_with(key: "go") { ui => .. }) { .. }`, with the parentheses. Give it a `label` when there's no text inside, or a `key`.
    pub fn button_with(&mut self, style: Style, body: impl FnOnce(&mut Ui)) -> bool {
        todo!()
    }

    /// Stays down while `on`: `ui.toggle_button("Bold", mut app.bold)`. `true` when it changed.
    pub fn toggle_button(&mut self, label: &str, on: &mut bool, style: Style) -> bool {
        todo!()
    }

    /// A square button with a picture from SVG path text made for 24 x 24: `ui.icon_button("Star", STAR_PATH, tone: .Quiet)`.
    /// The label isn't shown, it's the name for screen readers.
    pub fn icon_button(&mut self, label: &str, svg: &str, style: Style) -> bool {
        todo!()
    }

    /// An icon button that stays down while `on`.
    pub fn icon_toggle(&mut self, label: &str, svg: &str, on: &mut bool, style: Style) -> bool {
        todo!()
    }

    /// Text that's pressed, in a paragraph's size: `if ui.link("Read more") { .. }`
    pub fn link(&mut self, label: &str, style: Style) -> bool {
        todo!()
    }

    /// Joins the buttons inside to one, with a line between them. Arrow keys move in it.
    /// ```ignore
    /// ui.button_group { ui =>
    ///     let _ = ui.toggle_button("Bold", mut app.bold)
    ///     let _ = ui.toggle_button("Italic", mut app.italic)
    /// }
    /// ```
    pub fn button_group(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// Opens a button. `on` is held down for good, `square` as wide as it's high.
    pub(crate) fn start_button(&mut self, label: &str, on: bool, square: bool, style: Style) -> u32 {
        todo!()
    }

    /// Closes what [`Ui::start_button`] opened, `true` when it was pressed.
    pub(crate) fn end_button(&mut self) -> bool {
        todo!()
    }
}
