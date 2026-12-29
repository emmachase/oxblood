//! Text of many lines.

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct AreaOptions {
        /// Seen while it's empty
        pub hint: Str = Str::EMPTY,
        /// Shows the name above it
        pub titled: bool = false,
        /// Below it. An error takes the helper's place and makes the box red.
        pub helper: Str = Str::EMPTY,
        pub error: Str = Str::EMPTY,
        /// It grows with its text from so many lines to so many, then it scrolls. With a height in `style` it has that.
        pub min_lines: u32 = 3,
        pub max_lines: u32 = 12,
        /// Tab makes a tab. Shift+Tab leaves, and so does Tab after Escape.
        pub tabs: bool = false,
        /// Lines wrap to the width, also within a word that's longer than a line. Turn it off for code: then lines go on
        /// and it scrolls sideways too.
        pub wrap: bool = true,
        /// The most characters, 0 for any number, and whether to show how many there are
        pub limit: usize = 0,
        pub counter: bool = false,
        pub read_only: bool = false,
        pub required: bool = false,
        /// Takes the focus when it appears
        pub autofocus: bool = false,
        pub style: Style = Style::DEFAULT,
    }
}

impl Ui {
    /// Text of many lines that wraps: `if ui.text_area("Notes", mut app.notes) { .. }` is `true` when the user changed it.
    /// Ctrl+Enter shows up in [`Ui::submitted`]. Only what can be seen costs anything, so the text can be long.
    pub fn text_area(&mut self, name: &str, text: &mut String, options: AreaOptions) -> bool {
        todo!()
    }
}
