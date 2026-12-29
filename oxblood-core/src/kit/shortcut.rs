//! A field to choose a shortcut by pressing it.

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct ShortcutOptions {
        /// Shows the name above the field
        pub titled: bool = false,
        /// Below the field. An error takes the helper's place and makes the field red, for shortcuts that are taken.
        pub helper: Str = Str::EMPTY,
        pub error: Str = Str::EMPTY,
        /// Seen while there's no shortcut, and while it waits for keys
        pub hint: Str = Str::from_static("None"),
        pub waiting: Str = Str::from_static("Press keys"),
        /// What the button that empties it is called
        pub clear: Str = Str::from_static("Clear"),
        pub style: Style = Style::DEFAULT,
    }
}

impl Ui {
    /// `if ui.shortcut_field("Save", mut app.save_keys) { .. }` is `true` when the user chose another one or none. A click,
    /// Enter or Space makes it wait for keys, and the next one counts with its modifiers. Escape keeps what was, Backspace
    /// empties it, and Tab moves on. Use the value with [`Ui::shortcut_of`].
    pub fn shortcut_field(&mut self, name: &str, keys: &mut Option<Shortcut>, options: ShortcutOptions) -> bool {
        todo!()
    }
}
