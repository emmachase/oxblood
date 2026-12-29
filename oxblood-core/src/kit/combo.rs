//! Choosing one of many: a combo box, one with a field to search in, and suggestions for a text field.
//!
//! The list never has the focus, that stays on the box or in the field, and keys move what's marked in the list. Only
//! rows that can be seen are declared, so lists may be long.
//! ```ignore
//! let _ = ui.combo("Language", mut app.language, ["Deutsch", "English"])
//! ```

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct ComboOptions {
        /// Seen while nothing is chosen, that is when the choice is past the end
        pub hint: Str = Str::EMPTY,
        /// How many rows are seen at most, the rest scrolls
        pub rows: usize = 10,
        /// What stands there when nothing fits the search
        pub none: Str = Str::from_static("Nothing found"),
        pub style: Style = Style::DEFAULT,
    }
}

/// When suggestions open by themselves. Down opens them in any case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuggestOpens {
    /// Once something is typed
    Typed,
    /// Also when the field is pressed, for a few things worth knowing about before typing
    Pressed,
}

options! {
    /// How [`Ui::suggest`] works. What stands in an empty field is the field's own `hint`.
    #[derive(Clone, Debug)]
    pub struct SuggestOptions {
        pub opens: SuggestOpens = SuggestOpens::Typed,
        /// How many rows are seen at most, the rest scrolls
        pub rows: usize = 10,
    }
}

defaults! {
    /// What the open list remembers.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ComboOpen {
        /// The marked row
        pub(crate) at: usize = 0,
        /// The marked row has to be brought into view
        pub(crate) show: bool = false,
        pub(crate) pointer: Vec2 = Vec2::DEFAULT,
        /// Scrolling over the closed box that wasn't enough for a step
        pub(crate) wheel: f32 = 0.0,
    }
}

defaults! {
    /// What suggestions remember about the field that has the focus.
    #[derive(Clone, Debug)]
    pub(crate) struct Suggesting {
        pub(crate) field: u64 = 0,
        pub(crate) seen: u64 = 0,
        /// The text they were last made for, or that was taken from them
        pub(crate) known: Str = Str::EMPTY,
        pub(crate) open: bool = false,
        /// It was opened without typing, so it has everything, whatever the field says
        pub(crate) all: bool = false,
        /// Something is marked. Until then Enter is for the field.
        pub(crate) marked: bool = false,
    }
}

/// The rows of a list: all items, or some of them in another order.
#[derive(Clone, Debug)]
pub(crate) struct ListRows {
    pub(crate) count: usize,
    pub(crate) some: Option<Vec<u32>>,
}

impl ListRows {
    pub(crate) fn new(count: usize) -> Self {
        Self { count, some: None }
    }
}

impl ListRows {
    pub(crate) fn item(&self, row: usize) -> usize {
        todo!()
    }

    /// The row of an item, or `count`.
    pub(crate) fn row_of(&self, item: usize) -> usize {
        todo!()
    }
}

impl Ui {
    /// A box that opens a list. Closed, arrows, Home, End, the wheel and typing choose at once. Alt+Down, F4, Enter or a
    /// press opens it. Then they only mark a row, Enter takes it and Escape leaves everything as it was.
    /// `true` when the choice changed.
    pub fn combo(&mut self, label: &str, chosen: &mut usize, items: &[String], how: ComboOptions) -> bool {
        todo!()
    }

    /// A combo box whose list has a field on top. The app declares the field and keeps its text, and the list has what fits:
    /// ```ignore
    /// let _ = ui.combo_search("Country", mut app.country, COUNTRIES, mut app.query) { ui, mut query =>
    ///     let _ = ui.search_field("Search", mut query)
    /// }
    /// ```
    pub fn combo_search(
        &mut self,
        label: &str,
        chosen: &mut usize,
        items: &[String],
        query: &mut String,
        how: ComboOptions,
        field: impl FnMut(&mut Ui, &mut String),
    ) -> bool {
        todo!()
    }

    /// Suggests how a text could go on, in a list below the text field with the id `field`, which keeps the focus.
    /// Declare it after the field. `true` when one was taken, and then `text` is that one.
    /// ```ignore
    /// let _ = ui.text_field("City", mut app.city)
    /// if ui.suggest(ui.field_id("City"), mut app.city, CITIES) { .. }
    /// ```
    /// It opens while typing with what fits the text, and is gone when nothing does. With Down, or a press of the field and
    /// `opens: .Pressed`, it has all items until the text changes. The Tab key never opens it.
    ///
    /// Nothing is marked at first, so Enter is the field's. Down, Up and the pointer mark a suggestion, then Enter takes it.
    /// Escape closes the list until it's asked for again.
    pub fn suggest(&mut self, field: u64, text: &mut String, items: &[String], how: SuggestOptions) -> bool {
        todo!()
    }
}

pub(crate) const ALT_DOWN: Shortcut = Shortcut { key: Key::Down, mods: Mods { alt: true, ..Mods::DEFAULT } };

pub(crate) const ALT_UP: Shortcut = Shortcut { key: Key::Up, mods: Mods { alt: true, ..Mods::DEFAULT } };

/// Items with `query` in them: first those that start with it, then where a word does, then the others.
pub(crate) fn rows_for(items: &[String], query: &str) -> ListRows {
    todo!()
}

/// 0 when `text` starts with `query`, 1 when a word in it does, 2 when it's somewhere else in it, 3 when it isn't.
pub(crate) fn fit_of(text: &str, query: &str) -> u32 {
    todo!()
}

impl Ui {
    /// Where in [`Ui::said`] the meaning of a node is that counts, to add to it. Makes one if there's none.
    pub(crate) fn said_of(&mut self, n: u32) -> u64 {
        todo!()
    }
}
