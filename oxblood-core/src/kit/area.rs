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
    /// Text of many lines that wraps: `if ui.text_area("Notes", &mut app.notes, AreaOptions::DEFAULT) { .. }` is `true`
    /// when the user changed it. Ctrl+Enter shows up in [`Ui::submitted`]. Only what can be seen costs anything, so the
    /// text can be long.
    pub fn text_area(&mut self, name: &str, text: &mut String, options: AreaOptions) -> bool {
        let o = options;
        let (align, fg) = (o.style.text_align, o.style.fg);
        let most = o.max_lines.max(o.min_lines);
        let frame = FieldFrame { titled: o.titled, error: !o.error.is_empty(), area: true };
        let node = self.open_field(name, o.style, frame);
        if o.autofocus {
            self.focus_new();
        }
        let how = Editing {
            hint: o.hint.clone(),
            read_only: o.read_only,
            limit: o.limit,
            tabs: o.tabs,
            wrap: o.wrap,
            text_align: align,
            fg,
            ..Editing::DEFAULT
        };
        let r = self.edit_area(text, most, how);
        // How high a line is comes from the last layout
        let Node { id, style, .. } = &mut self.nodes[node as usize];
        if let Some(f) = self.input.fields.iter().find(|f| f.id == *id)
            && matches!(style.h, Len::Fit)
        {
            let line_h = f.area.line_h;
            let pad = style.padding().height();
            style.min_h = or_else(style.min_h, line_h * o.min_lines as f32 + pad);
            style.max_h = or_else(style.max_h, line_h * most as f32 + pad);
        }
        // It grows at once with what's typed
        if r.changed {
            self.snap();
        }
        self.shut();
        let count = o.counter.then(|| grapheme_count(text));
        let below = self.field_below(&o.helper, &o.error, count, o.limit);
        let meaning = Meaning {
            edited: true,
            placeholder: o.hint,
            read_only: o.read_only,
            required: o.required,
            invalid: !o.error.is_empty(),
            described_by: below,
            ..Meaning::DEFAULT
        };
        self.said.push(Said { node, meaning });
        self.shut();
        r.changed
    }
}

#[cfg(test)]
mod tests;
