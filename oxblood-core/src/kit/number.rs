//! A field for a number.

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct NumberOptions {
        /// Shows the name above the field
        pub titled: bool = false,
        /// Below the field. An error takes the helper's place and makes the field red.
        pub helper: Str = Str::EMPTY,
        pub error: Str = Str::EMPTY,
        /// Short text before and after the number, like a unit
        pub before: Str = Str::EMPTY,
        pub after: Str = Str::EMPTY,
        /// Shows buttons for less and more
        pub buttons: bool = true,
        pub read_only: bool = false,
        pub required: bool = false,
        /// Takes the focus when it appears, with all of it selected
        pub autofocus: bool = false,
        /// What the buttons are called
        pub less: Str = Str::from_static("Less"),
        pub more: Str = Str::from_static("More"),
        pub style: Style = Style::DEFAULT,
    }
}

/// How many steps Page Up, Page Down and an arrow with Shift go
pub(crate) const NUMBER_PAGE: f32 = 10.0;

/// How far to scroll for a step, in points. A notch of the wheel is always one.
pub(crate) const NUMBER_SCROLL: f32 = 24.0;

/// A button that's held down goes on after this long, and then again after each of these, in seconds
pub(crate) const NUMBER_HOLD: f64 = 0.4;

pub(crate) const NUMBER_NEXT: f64 = 0.06;

pub(crate) const MINUS_PATH: &str = "M6 11h12v2H6z";

pub(crate) const PLUS_PATH: &str = "M11 6h2v5h5v2h-5v5h-2v-5H6v-2h5z";

impl Ui {
    /// `if ui.number_field("Width", mut app.width, range(0.0, 500.0, step: 1.0), after: "px") { .. }` is `true` when the user
    /// changed the value. Arrow keys, Page Up and Down, the wheel while it has the focus, and buttons go in steps.
    /// `value` is always allowed: what's typed stays as it is, red while it's no number of the range, and counts as soon as
    /// it is one. When the field is left or with Enter, the nearest value that's allowed is taken, or the last one that was.
    pub fn number_field(&mut self, name: &str, value: &mut f32, r: Range, options: NumberOptions) -> bool {
        todo!()
    }
}
