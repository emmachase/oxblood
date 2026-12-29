//! Fields for one line of text: names, passwords, searches.

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct FieldOptions {
        /// Seen while the field is empty
        pub hint: Str = Str::EMPTY,
        /// Shows the name above the field
        pub titled: bool = false,
        /// Below the field. An error takes the helper's place and makes the field red.
        pub helper: Str = Str::EMPTY,
        pub error: Str = Str::EMPTY,
        /// Short text before and after what's typed, like a unit. For more there's [`Ui::text_field_with`].
        pub before: Str = Str::EMPTY,
        pub after: Str = Str::EMPTY,
        /// Shows dots, and a button to look at them
        pub password: bool = false,
        /// A button that empties it, while there's something in it
        pub clear: bool = false,
        /// The most characters, 0 for any number, and whether to show how many there are
        pub limit: usize = 0,
        pub counter: bool = false,
        pub read_only: bool = false,
        pub required: bool = false,
        /// Takes the focus when it appears, with all of it selected
        pub autofocus: bool = false,
        /// What the buttons say
        pub words: FieldWords = FieldWords::DEFAULT,
        pub style: Style = Style::DEFAULT,
    }
}

pub(crate) const CROSS_PATH: &str =
    "M7.4 6L6 7.4 10.6 12 6 16.6 7.4 18 12 13.4 16.6 18 18 16.6 13.4 12 18 7.4 16.6 6 12 10.6z";

/// A ring with a handle, its hole goes the other way around
pub(crate) const FIND_PATH: &str = "M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13zM10.5 6a4.5 4.5 0 1 1 0 9a4.5 4.5 0 1 1 0-9zM15.2 16.6L19.6 21 21 19.6 16.6 15.2z";

defaults! {
    /// For other languages.
    #[derive(Clone, Debug)]
    pub struct FieldWords {
        pub clear: Str = Str::from_static("Clear"),
        pub show: Str = Str::from_static("Show"),
        pub hide: Str = Str::from_static("Hide"),
    }
}

/// Which end of a field is being filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEnd {
    Before,
    After,
}

impl Ui {
    /// One line of text: `if ui.text_field("Name", mut app.name, hint: "Ada") { .. }` is `true` when the user changed it.
    /// Enter shows up in [`Ui::submitted`].
    pub fn text_field(&mut self, name: &str, text: &mut String, options: FieldOptions) -> bool {
        todo!()
    }

    /// With something of your own before and after the text. Buttons there want `keep_focus`, so that typing goes on:
    /// `ui.text_field_with("Path", mut app.path) { ui, end => if end == .After { if ui.button("..", keep_focus: true) { .. } } }`
    pub fn text_field_with(
        &mut self,
        name: &str,
        text: &mut String,
        options: FieldOptions,
        body: impl FnMut(&mut Ui, FieldEnd),
    ) -> bool {
        todo!()
    }

    /// A field to search with: a button empties it, and so does Escape.
    pub fn search_field(&mut self, name: &str, text: &mut String, options: FieldOptions) -> bool {
        todo!()
    }

    /// The id of the field with this name, or `key`, in the open node, for [`Ui::set_focus`] and [`Ui::rect_of`].
    pub fn field_id(&self, name: &str) -> u64 {
        todo!()
    }
}

defaults! {
    /// How the box of a field looks.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct FieldFrame {
        pub(crate) titled: bool = false,
        pub(crate) error: bool = false,
        /// Many lines
        pub(crate) area: bool = false,
    }
}

/// How wide a field is when nobody says, in heights of a control.
pub(crate) const FIELD_WIDTH: f32 = 7.0;

impl Ui {
    /// Opens a field: a column that has the title and what's below, and in it the box, whose index this returns.
    /// Where the app wants the field and how wide is about the column, everything else about the box.
    pub(crate) fn open_field(&mut self, name: &str, style: Style, how: FieldFrame) -> u32 {
        todo!()
    }

    /// Gives the open node the focus when it's new. In every pass until it's seen, as a dialog around it does so for itself.
    pub(crate) fn focus_new(&mut self) {
        todo!()
    }

    /// Short text at an end of the open field.
    pub(crate) fn field_text(&mut self, text: &str) {
        todo!()
    }

    /// A small button in the open field. The text keeps the focus when it's pressed.
    pub(crate) fn field_button(&mut self, name: &str, face: &str, by_tab: bool) -> bool {
        todo!()
    }

    /// Opens such a button, for a picture or one that does more than being clicked.
    pub(crate) fn open_field_button(&mut self, name: &str, by_tab: bool, off: bool) {
        todo!()
    }

    pub(crate) fn clear_button(&mut self, name: &str) -> bool {
        todo!()
    }

    /// Empties a field so that it can be undone.
    pub(crate) fn empty_field(&mut self, id: u64, text: &mut String) {
        todo!()
    }

    /// The line under a field. Returns the id of its text, 0 without one.
    pub(crate) fn field_below(&mut self, helper: &str, error: &str, count: Option<usize>, limit: usize) -> u64 {
        todo!()
    }
}
