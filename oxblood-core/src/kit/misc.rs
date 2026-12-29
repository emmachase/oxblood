//! Small things: badges, chips, avatars, separators, cards, keyboard hints.

use crate::*;

impl Ui {
    /// A short word or number that stands out a little: `ui.badge("3", tone: .Danger)`
    pub fn badge(&mut self, text: &str, style: Style) {
        todo!()
    }

    /// A filter that's on or off: `ui.chip("Unread", mut app.unread)`. `true` when it changed.
    pub fn chip(&mut self, label: &str, on: &mut bool, style: Style) -> bool {
        todo!()
    }

    /// Something chosen that can be taken away again, by its cross or with Delete: `if ui.tag(name) { app.names.remove(i) }`
    pub fn tag(&mut self, label: &str, style: Style) -> bool {
        todo!()
    }

    /// Two crossed lines in a box of `side`, for things that close.
    pub fn cross(&mut self, side: f32, color: Color) {
        todo!()
    }

    /// A person: a picture with `image`, or the first letters of the name on a color that always is the same for it.
    /// As high as a control, `w` makes it another size.
    pub fn avatar(&mut self, name: &str, style: Style) {
        todo!()
    }

    /// A line across a column.
    pub fn separator(&mut self, style: Style) {
        todo!()
    }

    /// A line between things in a row, as high as the row.
    pub fn separator_up(&mut self, style: Style) {
        todo!()
    }

    /// A panel for things that belong together.
    pub fn card(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// A card that's pressed as a whole. Needs a `key` or a `label`.
    pub fn card_button(&mut self, style: Style, body: impl FnOnce(&mut Ui)) -> bool {
        todo!()
    }

    /// Stars, 0 to `most` of them: `ui.rating("Quality", mut app.stars, 5)`. Pressing the last one again takes it back, and so
    /// do arrow keys. `true` when it changed.
    pub fn rating(&mut self, label: &str, stars: &mut usize, most: usize, style: Style) -> bool {
        todo!()
    }
}

/// For [`Ui::icon`], as all of these made for 24 x 24
pub const STAR_PATH: &str =
    "M12 2.5l2.94 5.96 6.56.95-4.75 4.63 1.12 6.55L12 17.5l-5.87 3.09 1.12-6.55L2.5 9.41l6.56-.95z";

impl Ui {
    /// Which keys to press: `ui.key_hint("Ctrl+Shift+P")`
    pub fn key_hint(&mut self, keys: &str, style: Style) {
        todo!()
    }
}
