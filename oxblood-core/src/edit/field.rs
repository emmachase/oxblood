//! Editing text in a node: what all fields are made of. The text belongs to the app. Caret, selection and what can be
//! undone are kept here for every field that had the focus, as long as its node is there.
//!
//! ```ignore
//! ui.start(style().key("name").role(Role::TextField).focusable(true).cursor(Cursor::Text).pad(6.0));
//! if ui.edit_line(&mut app.name, Editing::DEFAULT.hint("Ada")).changed { .. }
//! ui.shut();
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
        let fields = &mut self.input.fields;
        if let Some(i) = fields.iter().position(|f| f.id == id) {
            return fields.remove(i);
        }
        // A new one is a good time to forget those whose node is gone
        fields.retain(|f| self.index.contains_key(&f.id));
        EditField { id, ..EditField::DEFAULT }
    }

    pub(crate) fn keep_field(&mut self, f: EditField) {
        self.input.fields.push(f);
    }

    /// The para that node `id` had in the last layout, if it was for this text, or [`NIL`].
    pub(crate) fn para_seen(&self, id: u64, text: &str) -> u32 {
        let Some(&k) = self.index.get(&id) else { return NIL };
        let Some(&p) = self.texts.memo.get(k as usize) else { return NIL };
        if p == NIL {
            return NIL;
        }
        let para = &self.texts.paras[p as usize];
        if !para.lines.is_empty() && para.text == *text { p } else { NIL }
    }

    /// Edits one line of text in the open node, which has to be `focusable`. The text takes the width that's left.
    pub fn edit_line(&mut self, text: &mut String, how: Editing) -> EditReply {
        let id = self.id();
        let field = self.here();
        let mut f = self.take_field(id);
        let off = is_disabled(self, field);
        f.editor.multiline = false;
        f.editor.secret = how.secret && !f.plain;
        f.editor.read_only = how.read_only;
        f.editor.max = how.limit;
        f.editor.sync(text);
        let focused = f.take_focus(self, off);
        if focused == FocusTurn::Gained && how.select && (self.focus_shown || f.given) {
            f.editor.select_all(text);
        }
        if focused != FocusTurn::Away {
            f.given = false;
        }

        let mut r = EditReply::DEFAULT;
        if !off {
            // Where things were before this pass
            let seen = f.editor.view(text).text;
            let para = self.para_seen(f.text_id, &seen);
            let keys = self.take_keys(false, false);
            if para == NIL {
                r = f.type_in(self, text, keys, &OneLine { len: seen.len() });
            } else {
                let lines = std::mem::take(&mut self.texts.paras[para as usize]);
                r = f.type_in(self, text, keys, &lines);
                self.texts.paras[para as usize] = lines;
            }
            let at = f.point_in(self, f.text_id);
            let press = f.take_press(self);
            if para != NIL {
                let lines = &self.texts.paras[para as usize];
                match press {
                    PressTurn::Down => {
                        let clicks = self.signals_here().clicks;
                        f.editor.press(text, lines, 0, at.x, clicks, self.input.mods.shift);
                    }
                    PressTurn::Held => f.editor.drag(text, lines, 0, at.x),
                    PressTurn::None => {}
                }
            }
        }

        let look = f.editor.view(text);
        let area = self.start(Style {
            flow: Flow::Row,
            w: Len::Fill,
            min_w: 0.0,
            scroll_x: true,
            motion: Motion::None,
            layout_motion: Motion::None,
            ..Style::DEFAULT
        });
        if f.held {
            let (kept, to) = (self.nodes[area as usize].kept, self.input.pointer);
            scroll_past_edge(self, kept, to);
        }
        self.start(Style { w: Len::Fill, ..Style::DEFAULT });
        let shown = self.focus == id && !off;
        let mut pin = EditPin::new(self.frame, field, area);
        pin.reveal = f.reveal;
        pin.types = !how.read_only;
        if shown && !look.selected.is_empty() {
            let now = self.para_seen(f.text_id, &look.text);
            pin.stale = now == NIL;
            if now != NIL {
                self.show_selected(now, look.selected, false);
            }
        }
        if look.text.is_empty() {
            self.show_hint(&how.hint, how.text_align, true);
        }
        let n = self.start_text(
            &look.text,
            look.composed,
            Style {
                nowrap: true,
                pad_r: CARET_W,
                text_align: how.text_align,
                role: if look.text.is_empty() { Role::Text } else { Role::None },
                ..Style::DEFAULT
            },
        );
        f.text_id = self.nodes[n as usize].id;
        self.shut();
        if shown && self.active && !how.read_only {
            pin.caret = f.show_caret(self, how.fg);
            pin.text = n;
            pin.spot = TextSpot { at: look.caret as u32, upstream: f.editor.at_line_end };
        }
        self.shut();
        self.shut();
        self.input.pins.push(pin);
        self.keep_field(f);
        r
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusTurn {
    Away,
    Gained,
    Has,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PressTurn {
    None,
    Down,
    Held,
}

impl EditField {
    /// Notices the focus coming and going.
    pub(crate) fn take_focus(&mut self, ui: &mut Ui, off: bool) -> FocusTurn {
        let has = ui.focused() && !off;
        let had = std::mem::replace(&mut self.focused, has);
        if !has {
            self.editor.end_compose();
            self.leaving = false;
            return FocusTurn::Away;
        }
        if had {
            return FocusTurn::Has;
        }
        self.woke = ui.now;
        if ui.focus_shown {
            self.reveal = true;
        }
        FocusTurn::Gained
    }

    /// Gives the editor what was typed and does what it says. What it has no use for can be read with [`Ui::key`] after.
    pub(crate) fn type_in<L: EditLines>(
        &mut self,
        ui: &mut Ui,
        text: &mut String,
        keys: Vec<Event>,
        lines: &L,
    ) -> EditReply {
        let mut all = EditReply::DEFAULT;
        for e in keys {
            let was = self.editor.is_composing();
            let r = self.editor.handle(text, &e, lines, ui.now);
            if let Some(t) = &r.copy {
                ui.copy_text(t);
            }
            if r.paste {
                ui.paste();
            }
            all.changed |= r.changed;
            all.submitted |= r.submitted;
            if r.used || r.submitted {
                all.used = true;
                self.woke = ui.now;
                self.reveal = true;
            } else if !was {
                ui.input.keys.push(e);
            }
        }
        if all.submitted {
            ui.say_submitted();
        }
        all
    }

    /// Whether the pointer selects text in the open node.
    pub(crate) fn take_press(&mut self, ui: &mut Ui) -> PressTurn {
        // Dragging too, so what the field is in doesn't move
        ui.wants_input(ASK_PRESS | ASK_DRAG);
        let s = ui.signals_here();
        if s.press_started {
            self.held = true;
            self.woke = ui.now;
            self.leaving = false;
            ui.declare_again();
            return PressTurn::Down;
        }
        self.held = self.held && s.pressed;
        if self.held { PressTurn::Held } else { PressTurn::None }
    }

    /// The pointer, from the top left of a node of the last layout.
    pub(crate) fn point_in(&self, ui: &Ui, id: u64) -> Vec2 {
        let Some(&k) = ui.index.get(&id) else { return Vec2::DEFAULT };
        let shown = ui.kept[k as usize].shown;
        ui.input.pointer.sub(vec2(shown.x, shown.y))
    }

    /// Declares the caret of the open node, and when to look again. [`settle_edits`] puts it in its place.
    pub(crate) fn show_caret(&self, ui: &mut Ui, fg: Color) -> u32 {
        let since = (ui.now - self.woke).max(0.0);
        let turns = (since / BLINK).floor();
        ui.wake_in((turns + 1.0) * BLINK - since + 0.001);
        let on = (turns as u64).is_multiple_of(2);
        let n = ui.start(Style {
            key: Str::from_static("caret"),
            place: Place::Absolute,
            left: 0.0,
            top: 0.0,
            w: Len::Px(CARET_W),
            h: Len::Px(1.0),
            ghost: true,
            bg: fg.or_else(ui.theme.text),
            opacity: if on { 1.0 } else { 0.0 },
            motion: Motion::None,
            layout_motion: Motion::None,
            ..Style::DEFAULT
        });
        ui.shut();
        n
    }
}

impl Ui {
    /// Opens a node with text that isn't told to screen readers, as the field tells it, with a line under `composed`.
    pub(crate) fn start_text(&mut self, text: &str, composed: EditRange, style: Style) -> u32 {
        let n = self.start(style);
        let from = self.text_pool.len() as u32;
        self.text_pool.push_str(text);
        let to = self.text_pool.len() as u32;
        let node = &mut self.nodes[n as usize];
        node.text_from = from;
        node.text_to = to;
        if composed.is_empty() {
            return n;
        }
        node.spans_from = self.spans.len() as u32;
        let a = from + composed.from as u32;
        let b = from + composed.to as u32;
        if a > from {
            self.spans.push(Span { from, to: a, ..Span::DEFAULT });
        }
        self.spans.push(Span { from: a, to: b, underline: true, ..Span::DEFAULT });
        if b < to {
            self.spans.push(Span { from: b, to, ..Span::DEFAULT });
        }
        node.spans_to = self.spans.len() as u32;
        n
    }

    pub(crate) fn show_hint(&mut self, hint: &str, align: Align, one_line: bool) {
        if hint.is_empty() {
            return;
        }
        let style = Style {
            place: Place::Absolute,
            left: 0.0,
            right: 0.0,
            top: 0.0,
            ghost: true,
            fg: self.theme.muted,
            text_align: align,
            lines: u32::from(one_line),
            ..Style::DEFAULT
        };
        self.start_text(hint, EditRange::DEFAULT, style);
        self.shut();
    }

    /// Rectangles behind a text that comes right after in the open node, at its top left. `past`: its newline too.
    pub(crate) fn show_selected(&mut self, para: u32, s: EditRange, past: bool) {
        let bg = if self.active { self.theme.accent.alpha(0.4) } else { self.theme.muted.alpha(0.3) };
        for r in self.texts.paras[para as usize].selected_rects(s, past) {
            self.block(Style {
                place: Place::Absolute,
                left: r.x,
                top: r.y,
                w: Len::Px(r.w),
                h: Len::Px(r.h),
                ghost: true,
                bg,
                ..Style::DEFAULT
            });
        }
    }

    pub(crate) fn say_submitted(&mut self) {
        self.input.submitted_in = self.frame;
        self.input.submitted_path.clear();
        self.input.submitted_path.extend(self.open.iter().map(|&n| self.nodes[n as usize].id));
    }

    /// Enter was pressed in a field inside the open node, or Ctrl+Enter in an area. Ask after the fields:
    /// ```ignore
    /// ui.text_field("Name", &mut app.name, FieldOptions::DEFAULT);
    /// if ui.button("Save", style()) || ui.submitted() { .. }
    /// ```
    pub fn submitted(&mut self) -> bool {
        let id = self.id();
        let yes = self.input.submitted_in == self.frame && self.frame > 0 && self.input.submitted_path.contains(&id);
        self.used(yes)
    }
}

#[cfg(test)]
mod tests;
