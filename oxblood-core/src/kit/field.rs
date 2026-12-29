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
    /// One line of text: `if ui.text_field("Name", &mut app.name, FieldOptions::DEFAULT.hint("Ada")) { .. }` is `true` when
    /// the user changed it. Enter shows up in [`Ui::submitted`].
    pub fn text_field(&mut self, name: &str, text: &mut String, options: FieldOptions) -> bool {
        self.field_around(name, text, options, &mut |_, _| {})
    }

    /// With something of your own before and after the text. Buttons there want `keep_focus`, so that typing goes on:
    /// ```ignore
    /// ui.text_field_with("Path", &mut app.path, FieldOptions::DEFAULT, |ui, end| {
    ///     if end == FieldEnd::After && ui.button("..", style().keep_focus(true)) { .. }
    /// });
    /// ```
    pub fn text_field_with(
        &mut self,
        name: &str,
        text: &mut String,
        options: FieldOptions,
        mut body: impl FnMut(&mut Ui, FieldEnd),
    ) -> bool {
        self.field_around(name, text, options, &mut body)
    }

    /// [`Ui::text_field_with`], compiled only once.
    fn field_around(
        &mut self,
        name: &str,
        text: &mut String,
        options: FieldOptions,
        body: &mut dyn FnMut(&mut Ui, FieldEnd),
    ) -> bool {
        let o = options;
        let (align, fg) = (o.style.text_align, o.style.fg);
        let invalid = !o.error.is_empty();
        let node = self.open_field(name, o.style, FieldFrame { titled: o.titled, error: invalid, area: false });
        let id = self.nodes[node as usize].id;
        if o.autofocus {
            self.focus_new();
        }
        body(self, FieldEnd::Before);
        self.field_text(&o.before);
        let how = Editing {
            hint: o.hint.clone(),
            secret: o.password,
            read_only: o.read_only,
            limit: o.limit,
            text_align: align,
            fg,
            ..Editing::DEFAULT
        };
        let mut changed = self.edit_line(text, how).changed;
        self.field_text(&o.after);
        if o.clear && !o.read_only && !text.is_empty() && self.clear_button(&o.words.clear) {
            self.empty_field(id, text);
            changed = true;
        }
        if o.password {
            let mut f = self.take_field(id);
            let word = if f.plain { &o.words.hide } else { &o.words.show };
            if self.field_button(word, word, true) {
                f.plain = !f.plain;
            }
            self.keep_field(f);
        }
        body(self, FieldEnd::After);
        self.shut();
        let count = o.counter.then(|| grapheme_count(text));
        let below = self.field_below(&o.helper, &o.error, count, o.limit);
        let meaning = Meaning {
            value: if o.password { Str::EMPTY } else { text.as_str().into() },
            placeholder: o.hint,
            secret: o.password,
            read_only: o.read_only,
            required: o.required,
            invalid,
            described_by: below,
            ..Meaning::DEFAULT
        };
        self.said.push(Said { node, meaning });
        self.shut();
        changed
    }

    /// A field to search with: a button empties it, and so does Escape.
    pub fn search_field(&mut self, name: &str, text: &mut String, mut options: FieldOptions) -> bool {
        options.clear = true;
        let read_only = options.read_only;
        let id = self.field_id(if options.style.key.is_empty() { name } else { &options.style.key });
        let changed = self.field_around(name, text, options, &mut |ui, end| {
            if end == FieldEnd::Before {
                ui.icon(FIND_PATH, Style { fg: ui.theme.muted, ..Style::DEFAULT });
            }
        });
        if read_only || text.is_empty() || self.focus != id {
            return changed;
        }
        let keys = &mut self.input.keys;
        let Some(i) = keys.iter().position(|e| matches!(e, Event::KeyDown { key: Key::Escape, .. })) else {
            return changed;
        };
        keys.remove(i);
        self.empty_field(id, text);
        self.used(true)
    }

    /// The id of the field with this name, or `key`, in the open node, for [`Ui::set_focus`] and [`Ui::rect_of`].
    pub fn field_id(&self, name: &str) -> u64 {
        id_of(id_of(self.id() ^ self.scope, name.as_bytes()) ^ self.scope, b"field")
    }
}

// What the kinds of fields share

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
    pub(crate) fn open_field(&mut self, name: &str, mut style: Style, how: FieldFrame) -> u32 {
        let t = self.theme;
        let size = self.text_size(style.size);
        let h = t.height(size);
        let label = std::mem::take(&mut style.label);
        let mut inner = Style {
            key: Str::from_static("field"),
            label: if label.is_empty() { name.into() } else { label },
            role: if how.area { Role::TextArea } else { Role::TextField },
            flow: Flow::Row,
            align: Align::Center,
            w: Len::Fill,
            h: Len::Px(h),
            gap: t.gap * 0.75,
            pad_x: t.gap * 1.25,
            radius: t.radius,
            border: 1.0,
            bg: t.bg,
            border_color: t.line,
            fg: t.text,
            hover: Look { border_color: t.muted, ..Look::DEFAULT },
            focus: t.ring_look(),
            focusable: true,
            cursor: Cursor::Text,
            baseline: true,
            ..Style::DEFAULT
        };
        if how.area {
            inner.flow = Flow::Column;
            inner.align = Align::Stretch;
            inner.scroll_y = true;
            inner.pad_y = t.gap * 0.75;
            inner.h = match style.h {
                Len::Fit | Len::Px(_) => style.h,
                _ => Len::Fill,
            };
        }
        let column = Style {
            key: name.into(),
            w: Len::Px((h * FIELD_WIDTH).round()),
            gap: t.gap * 0.5,
            size: style.size,
            ..Style::DEFAULT
        };
        let placed = Style {
            key: std::mem::take(&mut style.key),
            w: style.w,
            h: if matches!(style.h, Len::Px(_)) { Len::Fit } else { style.h },
            min_w: style.min_w,
            max_w: style.max_w,
            self_align: style.self_align,
            place: style.place,
            left: style.left,
            top: style.top,
            right: style.right,
            bottom: style.bottom,
            anchor: style.anchor,
            offset: style.offset,
            z: style.z,
            opacity: style.opacity,
            scale: style.scale,
            rotate: style.rotate,
            x: style.x,
            y: style.y,
            blur: style.blur,
            enter: style.enter,
            exit: style.exit,
            motion: style.motion,
            layout_motion: style.layout_motion,
            delay: style.delay,
            enter_motion: style.enter_motion,
            exit_motion: style.exit_motion,
            enter_nested: style.enter_nested,
            disabled: style.disabled,
            ..Style::DEFAULT
        };
        // Those are the column's now
        let own = Style {
            w: Len::Fit,
            h: if matches!(style.h, Len::Px(_)) { style.h } else { Len::Fit },
            min_w: UNSET,
            max_w: UNSET,
            self_align: None,
            place: Place::Inline,
            left: UNSET,
            top: UNSET,
            right: UNSET,
            bottom: UNSET,
            anchor: 0,
            offset: 0.0,
            z: 0,
            opacity: 1.0,
            scale: 1.0,
            rotate: 0.0,
            x: 0.0,
            y: 0.0,
            blur: 0.0,
            enter: Look::DEFAULT,
            exit: Look::DEFAULT,
            motion: Motion::Default,
            layout_motion: Motion::Default,
            delay: 0.0,
            enter_motion: Motion::Default,
            exit_motion: Motion::Default,
            enter_nested: false,
            disabled: false,
            ..style
        };
        let outer = self.dress(column, placed);
        let outer = self.start(outer);
        if how.titled {
            let key = self.nodes[outer as usize].style.key.clone();
            let title = if name.is_empty() { &key } else { name };
            self.text(title, Style { weight: Weight::Medium, fg: t.text, ghost: true, ..Style::DEFAULT });
        }
        let n = self.start(inner.under(own));
        if is_disabled(self, n) {
            self.nodes[n as usize].style.cursor = Cursor::Default;
        }
        if how.error || self.focused() {
            let edge = if how.error { t.danger } else { t.ring };
            let style = &mut self.nodes[n as usize].style;
            style.border_color = edge;
            style.hover.border_color = edge;
        }
        n
    }

    /// Gives the open node the focus when it's new. In every pass until it's seen, as a dialog around it does so for itself.
    pub(crate) fn focus_new(&mut self) {
        if !self.appears() {
            return;
        }
        let id = self.id();
        self.set_focus(id);
        let mut f = self.take_field(id);
        f.given = true;
        self.keep_field(f);
    }

    /// Short text at an end of the open field.
    pub(crate) fn field_text(&mut self, text: &str) {
        if !text.is_empty() {
            self.text(text, Style { fg: self.theme.muted, nowrap: true, ..Style::DEFAULT });
        }
    }

    /// A small button in the open field. The text keeps the focus when it's pressed.
    pub(crate) fn field_button(&mut self, name: &str, face: &str, by_tab: bool) -> bool {
        self.open_field_button(name, by_tab, false);
        self.text(face, Style { nowrap: true, ..Style::DEFAULT });
        let hit = self.clicked();
        self.shut();
        hit
    }

    /// Opens such a button, for a picture or one that does more than being clicked.
    pub(crate) fn open_field_button(&mut self, name: &str, by_tab: bool, off: bool) {
        let t = self.theme;
        let c = t.colors(Tone::Quiet);
        let side = t.height(self.text_size(UNSET)) - t.gap;
        let name = Str::from(name);
        self.start(Style {
            key: name.clone(),
            label: name,
            role: Role::Button,
            pressable: true,
            keep_focus: true,
            focusable: by_tab,
            disabled: off,
            opacity: if off { OFF } else { 1.0 },
            cursor: Cursor::Pointer,
            h: Len::Px(side),
            min_w: side,
            pad_x: t.gap * 0.25,
            flow: Flow::Row,
            align: Align::Center,
            justify: Justify::Center,
            radius: t.radius * 0.6,
            bg: c.bg,
            hover: Look { bg: c.hover, fg: t.text, ..Look::DEFAULT },
            press: Look { bg: c.press, fg: t.text, ..Look::DEFAULT },
            focus: t.ring_look(),
            fg: t.muted,
            ..Style::DEFAULT
        });
    }

    pub(crate) fn clear_button(&mut self, name: &str) -> bool {
        self.open_field_button(name, false, false);
        self.icon(CROSS_PATH, Style::DEFAULT);
        let hit = self.clicked();
        self.shut();
        hit
    }

    /// Empties a field so that it can be undone.
    pub(crate) fn empty_field(&mut self, id: u64, text: &mut String) {
        let mut f = self.take_field(id);
        f.editor.select_all(text);
        f.editor.delete(text, EditMove::Left, self.now);
        f.woke = self.now;
        self.keep_field(f);
    }

    /// The line under a field. Returns the id of its text, 0 without one.
    pub(crate) fn field_below(&mut self, helper: &str, error: &str, count: Option<usize>, limit: usize) -> u64 {
        let t = self.theme;
        let bad = !error.is_empty();
        let says = if bad { error } else { helper };
        if says.is_empty() && count.is_none() {
            return 0;
        }
        let mut id = 0;
        let size = self.text_size(UNSET) * 0.86;
        self.row(Style { gap: t.gap, size, w: Len::Fill, ..Style::DEFAULT }, |ui| {
            let style = Style {
                role: if bad { Role::Alert } else { Role::Text },
                w: Len::Fill,
                fg: if bad { t.danger } else { t.muted },
                ..Style::DEFAULT
            };
            let n = ui.start_text(says, EditRange::DEFAULT, style);
            if bad {
                ui.describe(Meaning { live: Live::Polite, ..Meaning::DEFAULT });
            }
            ui.shut();
            id = ui.nodes[n as usize].id;
            if let Some(c) = count {
                let text = if limit > 0 { format!("{c}/{limit}") } else { c.to_string() };
                ui.text(&text, Style { fg: t.muted, nowrap: true, ..Style::DEFAULT });
            }
        });
        if says.is_empty() { 0 } else { id }
    }
}

#[cfg(test)]
mod tests;
