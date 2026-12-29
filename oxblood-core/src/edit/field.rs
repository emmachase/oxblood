//! Editing text in a node: what all fields are made of. The text belongs to the app. Caret, selection and what can be
//! undone are kept here for every field that had the focus, as long as its node is there.
//!
//! ```ignore
//! let _ = ui.start(.{ key: "name", role: .TextField, focusable: true, cursor: .Text, pad: 6.0 })
//! if ui.edit_line(mut app.name, hint: "Ada").changed { .. }
//! ui.shut()
//! ```

use crate::*;

options! {
    /// How [`Ui::edit_line`] and [`Ui::edit_area`] behave.
    #[derive(Clone, Debug)]
    pub struct Editing {
        /// Seen while there's no text
        pub hint: Str = Str::EMPTY,
        /// Shows dots
        pub secret: bool = false,
        /// Can be selected and copied, but not changed
        pub read_only: bool = false,
        /// The most characters, 0 for any number
        pub limit: usize = 0,
        /// Tab makes a tab, only in an area. Shift+Tab leaves it, and so does Tab after Escape.
        pub tabs: bool = false,
        /// Lines of an area wrap to its width, also within a word that's longer than a line. Without it they go on and the
        /// area scrolls sideways too.
        pub wrap: bool = true,
        /// Tab into a line selects all of it, and so does `autofocus`
        pub select: bool = true,
        pub text_align: Align = Align::Start,
        /// Of the caret, the theme's text color when it isn't set
        pub fg: Color = NO_COLOR,
    }
}

defaults! {
    /// What's kept for a node that edits text.
    #[derive(Clone, Debug)]
    pub(crate) struct EditField {
        pub(crate) id: u64 = 0,
        pub(crate) editor: Editor = Editor::DEFAULT,
        /// It had the focus in the last pass
        pub(crate) focused: bool = false,
        /// It was given the focus because it's new, nobody pressed in it
        pub(crate) given: bool = false,
        /// When the caret last had something to do. It doesn't blink right after.
        pub(crate) woke: f64 = 0.0,
        /// The pointer went down in it and selects
        pub(crate) held: bool = false,
        pub(crate) reveal: bool = false,
        /// Escape was pressed, so Tab leaves
        pub(crate) leaving: bool = false,
        /// The text node of a line, and what holds the text of an area
        pub(crate) text_id: u64 = 0,
        /// Longer texts, see `edit_area`
        pub(crate) area: AreaText = AreaText::DEFAULT,
        /// A password can be read
        pub(crate) plain: bool = false,
        /// What was typed for a value, while that's being typed
        pub(crate) draft: Option<String> = None,
        pub(crate) draft_of: f32 = 0.0,
        /// When a button that's held down does it again, 0 while none is
        pub(crate) again_at: f64 = 0.0,
        /// Scrolled, but not enough for a step yet
        pub(crate) rolled: f32 = 0.0,
        /// The next key is a shortcut
        pub(crate) listening: bool = false,
    }
}

/// How long the caret is on, and then off, in seconds
pub(crate) const BLINK: f64 = 0.53;

impl Ui {
    /// The field of node `id`, taken out while something works on it. Give it back with [`Ui::keep_field`].
    pub(crate) fn take_field(&mut self, id: u64) -> EditField {
        todo!()
    }

    pub(crate) fn keep_field(&mut self, f: EditField) {
        todo!()
    }

    /// The para that node `id` had in the last layout, if it was for this text, or [`NIL`].
    pub(crate) fn para_seen(&self, id: u64, text: &str) -> u32 {
        todo!()
    }

    /// Edits one line of text in the open node, which has to be `focusable`. The text takes the width that's left.
    pub fn edit_line(&mut self, text: &mut String, how: Editing) -> EditReply {
        todo!()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusTurn {
    Away,
    Gained,
    Has,
}

impl EditField {
    /// Notices the focus coming and going.
    pub(crate) fn take_focus(&mut self, ui: &mut Ui, off: bool) -> FocusTurn {
        todo!()
    }

    /// Gives the editor what was typed and does what it says. What it has no use for can be read with [`Ui::key`] after.
    pub(crate) fn type_in<L: EditLines>(
        &mut self,
        ui: &mut Ui,
        text: &mut String,
        keys: Vec<Event>,
        lines: &L,
    ) -> EditReply {
        todo!()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PressTurn {
    None,
    Down,
    Held,
}

impl EditField {
    /// Whether the pointer selects text in the open node.
    pub(crate) fn take_press(&mut self, ui: &mut Ui) -> PressTurn {
        todo!()
    }

    /// The pointer, from the top left of a node of the last layout.
    pub(crate) fn point_in(&self, ui: &Ui, id: u64) -> Vec2 {
        todo!()
    }

    /// Declares the caret of the open node, and when to look again. [`settle_edits`] puts it in its place.
    pub(crate) fn show_caret(&self, ui: &mut Ui, fg: Color) -> u32 {
        todo!()
    }
}

impl Ui {
    /// Opens a node with text that isn't told to screen readers, as the field tells it, with a line under `composed`.
    pub(crate) fn start_text(&mut self, text: &str, composed: EditRange, style: Style) -> u32 {
        todo!()
    }

    pub(crate) fn show_hint(&mut self, hint: &str, align: Align, one_line: bool) {
        todo!()
    }

    /// Rectangles behind a text that comes right after in the open node, at its top left. `past`: its newline too.
    pub(crate) fn show_selected(&mut self, para: u32, s: EditRange, past: bool) {
        todo!()
    }

    pub(crate) fn say_submitted(&mut self) {
        todo!()
    }

    /// Enter was pressed in a field inside the open node, or Ctrl+Enter in an area. Ask after the fields:
    /// ```ignore
    /// let _ = ui.text_field("Name", mut app.name)
    /// if ui.button("Save") || ui.submitted() { .. }
    /// ```
    pub fn submitted(&mut self) -> bool {
        todo!()
    }
}

/// A copy that shares nothing with what it's of.
pub(crate) fn own_text(text: &str) -> String {
    todo!()
}
