//! The model of a text field: caret, selection, undo, composing. It knows nothing of nodes, and the text stays with
//! the app: every function takes it.
//!
//! A widget keeps one [`Editor`] per field that has the focus, gives it each event from [`Ui::take_keys`] with
//! [`Editor::handle`], and paints [`Editor::view`]. Where the lines are comes from [`EditLines`].

mod area;
mod area_text;
mod field;
mod lines;
mod pin;
mod text;

use crate::*;

pub(crate) use area_text::*;
pub use field::*;
pub use pin::*;
pub use text::*;

/// The wrapped lines of what [`Editor::view`] returned, for moving up and down and for clicks. The text part of the
/// layout has them. Lines count from 0 and there's always one, an empty text or a line break at the end makes one too.
pub trait EditLines {
    fn total(&self) -> usize;
    /// The bytes of a line, without a line break or the spaces it was wrapped at
    fn bytes(&self, line: usize) -> EditRange;
    fn x_at(&self, line: usize, at: usize) -> f32;
    /// The place between two characters that's nearest to `x`
    fn at_x(&self, line: usize, x: f32) -> usize;
    /// Where the character that's at `x` starts, whichever way it's read
    fn under(&self, line: usize, x: f32) -> Option<usize>;
}

/// For fields with one line where nobody clicks: all of it is one line, and every byte is a point wide.
#[derive(Clone, Copy, Debug)]
pub struct OneLine {
    pub len: usize,
}

impl EditLines for OneLine {
    fn total(&self) -> usize {
        1
    }

    fn bytes(&self, _line: usize) -> EditRange {
        EditRange { from: 0, to: self.len }
    }

    fn x_at(&self, _line: usize, at: usize) -> f32 {
        at as f32
    }

    fn at_x(&self, _line: usize, x: f32) -> usize {
        (x.max(0.0) as usize).min(self.len)
    }

    fn under(&self, _line: usize, x: f32) -> Option<usize> {
        (x >= 0.0 && x < self.len as f32).then_some(x as usize)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditMove {
    Left,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Up,
    Down,
    PageUp,
    PageDown,
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditKind {
    Typed,
    Backspaced,
    Deleted,
    Other,
}

/// One thing to undo: at `at`, `removed` became `inserted`.
#[derive(Clone, Debug)]
pub(crate) struct EditStep {
    pub(crate) at: usize,
    pub(crate) removed: String,
    pub(crate) inserted: String,
    /// The selection before and the caret after
    pub(crate) anchor: usize,
    pub(crate) caret: usize,
    pub(crate) after: usize,
    pub(crate) kind: EditKind,
    pub(crate) time: f64,
}

/// What a selection grows by while dragging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditGrain {
    Char,
    Word,
    Line,
}

/// Typing goes into the same step until a pause of this many seconds.
pub(crate) const EDIT_PAUSE: f64 = 1.0;

pub(crate) const EDIT_STEPS: usize = 1000;

defaults! {
    #[derive(Clone, Debug)]
    pub struct Editor {
        /// Bytes, always between two characters. What's between the two is selected.
        pub caret: usize = 0,
        pub anchor: usize = 0,
        /// Where a line is wrapped inside a word, one byte is the end of a line and the start of the next. This is the end.
        pub at_line_end: bool = false,
        /// Enter makes a new line, and pasted line breaks stay
        pub multiline: bool = false,
        /// A password: shown as dots, can't be copied, and moving by words gives nothing away
        pub secret: bool = false,
        /// Can be selected and copied, but not changed
        pub read_only: bool = false,
        /// The most characters, as the user counts them. 0 for any number.
        pub max: usize = 0,
        /// How many lines Page Up and Page Down go
        pub page: usize = 10,
        /// What an input method is composing at the caret. The text gets it when it's committed.
        pub composing: Str = Str::EMPTY,
        pub composing_caret: usize = 0,
        /// Where up and down want to go when lines are shorter
        pub(crate) goal: f32 = UNSET,
        pub(crate) undo: Vec<EditStep> = Vec::new(),
        pub(crate) redo: Vec<EditStep> = Vec::new(),
        /// The next edit may still join the last step
        pub(crate) joining: bool = false,
        pub(crate) grain: EditGrain = EditGrain::Char,
        pub(crate) pivot: EditRange = EditRange::DEFAULT,
        pub(crate) known: bool = false,
        pub(crate) seen_hash: u64 = 0,
        pub(crate) seen_len: usize = 0,
    }
}

defaults! {
    /// What an event did to the text, and what the widget has to do.
    #[derive(Clone, Debug)]
    pub struct EditReply {
        pub changed: bool = false,
        /// Enter in a single line, or Ctrl+Enter
        pub submitted: bool = false,
        /// For [`Ui::copy_text`]
        pub copy: Option<String> = None,
        /// Ask with [`Ui::paste`]
        pub paste: bool = false,
        /// The editor had a use for the event
        pub used: bool = false,
    }
}

/// How the text looks right now.
#[derive(Clone, Debug)]
pub struct EditView {
    /// With what's being composed in it, dots for a password
    pub text: String,
    /// These are bytes of this `text`
    pub caret: usize,
    pub selected: EditRange,
    /// Underlined, what's being composed
    pub composed: EditRange,
}

impl Editor {
    pub fn selection(&self) -> EditRange {
        EditRange { from: self.caret.min(self.anchor), to: self.caret.max(self.anchor) }
    }

    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    pub fn is_composing(&self) -> bool {
        !self.composing.is_empty()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The selected text, empty for a password.
    pub fn selected<'a>(&self, text: &'a str) -> &'a str {
        let s = self.selection();
        if self.secret || s.to > text.len() { "" } else { &text[s.from..s.to] }
    }

    /// Notices when the app changed the text by itself, and says so. The caret stays at the end if it was there, otherwise
    /// where it was as far as that still exists. There's nothing to undo then, the steps wouldn't fit anymore.
    /// Everything here calls it, a widget does too before it reads `caret`.
    pub fn sync(&mut self, text: &str) -> bool {
        let hash = hash_text(text.as_bytes(), 0);
        if self.known && self.seen_len == text.len() && self.seen_hash == hash {
            return false;
        }
        let was_known = self.known;
        let at_end = was_known && self.caret == self.seen_len && !self.has_selection();
        self.known = true;
        self.seen_len = text.len();
        self.seen_hash = hash;
        self.caret = if at_end { text.len() } else { caret_near(text, self.caret) };
        self.anchor = if at_end { text.len() } else { caret_near(text, self.anchor) };
        self.at_line_end = false;
        self.goal = UNSET;
        self.joining = false;
        self.undo.clear();
        self.redo.clear();
        was_known
    }
}

// Changing the text

impl Editor {
    /// Puts `with` over bytes `from..to` without a word to anyone.
    fn splice(&mut self, text: &mut String, from: usize, to: usize, with: &str) {
        text.replace_range(from..to, with);
        self.seen_len = text.len();
        self.seen_hash = hash_text(text.as_bytes(), 0);
        self.at_line_end = false;
        self.goal = UNSET;
    }

    /// Replaces bytes `from..to` as a step that can be undone, joined to the last one where that's what the user expects.
    fn edit(&mut self, text: &mut String, from: usize, to: usize, with: &str, kind: EditKind, now: f64) {
        let mut removed = text[from..to].to_owned();
        let (anchor, caret) = (self.anchor, self.caret);
        self.splice(text, from, to, with);
        self.caret = caret_near(text, from + with.len());
        self.anchor = self.caret;
        self.redo.clear();
        let after = self.caret;
        let joining = std::mem::replace(&mut self.joining, kind != EditKind::Other);
        if joining
            && let Some(last) = self.undo.last_mut()
            && joins_step(last, from, &removed, with, kind, now)
        {
            match kind {
                EditKind::Backspaced => {
                    removed.push_str(&last.removed);
                    last.removed = removed;
                    last.at = from;
                }
                EditKind::Deleted => last.removed.push_str(&removed),
                EditKind::Typed | EditKind::Other => last.inserted.push_str(with),
            }
            last.after = after;
            last.time = now;
            return;
        }
        if self.undo.len() >= EDIT_STEPS {
            self.undo.remove(0);
        }
        let inserted = with.to_owned();
        self.undo.push(EditStep { at: from, removed, inserted, anchor, caret, after, kind, time: now });
    }

    /// `typed` without what doesn't belong in a field, and with line breaks as this field has them.
    fn cleaned(&self, typed: &str) -> String {
        let mut out = String::with_capacity(typed.len());
        let mut rest = typed.chars();
        while let Some(c) = rest.next() {
            match c {
                '\r' if rest.as_str().starts_with('\n') => {}
                '\n' | '\r' | '\u{2028}' | '\u{2029}' => {
                    // One line copied somewhere often comes with its line break
                    if self.multiline {
                        out.push('\n');
                    } else if !rest.as_str().is_empty() {
                        out.push(' ');
                    }
                }
                '\t' => out.push(c),
                _ if !c.is_control() => out.push(c),
                _ => {}
            }
        }
        out
    }

    /// As much of `typed` as fits over bytes `from..to` with [`Editor::max`].
    fn fitting(&self, text: &str, from: usize, to: usize, mut typed: String) -> String {
        if self.max == 0 {
            return typed;
        }
        while !typed.is_empty() {
            let count = grapheme_count(&[&text[..from], &typed, &text[to..]].concat());
            if count <= self.max {
                break;
            }
            // At least so many have to go. Characters may join at the seams, so it's counted again.
            let mut end = typed.len();
            for _ in self.max..count {
                end = prev_grapheme(&typed, end);
            }
            typed.truncate(end);
        }
        typed
    }

    /// Types `typed` over the selection. `false` when nothing of it was allowed in.
    pub fn insert(&mut self, text: &mut String, typed: &str, now: f64) -> bool {
        self.put(text, typed, EditKind::Typed, now)
    }

    /// The same for the clipboard, as a step of its own.
    pub fn paste(&mut self, text: &mut String, pasted: &str, now: f64) -> bool {
        self.put(text, pasted, EditKind::Other, now)
    }

    fn put(&mut self, text: &mut String, typed: &str, kind: EditKind, now: f64) -> bool {
        self.sync(text);
        let s = self.selection();
        let clean = self.fitting(text, s.from, s.to, self.cleaned(typed));
        if clean.is_empty() {
            return false;
        }
        self.edit(text, s.from, s.to, &clean, kind, now);
        true
    }

    /// Deletes the selection, or from the caret to where `go` leads: a character with [`EditMove::Left`], a word with
    /// [`EditMove::WordRight`], and so on. Lines here are lines as written, wrapping doesn't matter.
    pub fn delete(&mut self, text: &mut String, go: EditMove, now: f64) -> bool {
        self.sync(text);
        let s = self.selection();
        if !s.is_empty() {
            self.edit(text, s.from, s.to, "", EditKind::Other, now);
            return true;
        }
        let at = self.caret;
        let to = match go {
            EditMove::Left => caret_before(text, at),
            EditMove::Right => caret_after(text, at),
            EditMove::WordLeft => self.word_left(text),
            EditMove::WordRight => self.word_right(text),
            EditMove::LineStart => line_around(text, at).from,
            EditMove::LineEnd => line_around(text, at).to,
            EditMove::Start | EditMove::Up | EditMove::PageUp => 0,
            EditMove::End | EditMove::Down | EditMove::PageDown => text.len(),
        };
        if to < at {
            self.edit(text, to, at, "", EditKind::Backspaced, now);
        } else if to > at {
            self.edit(text, at, to, "", EditKind::Deleted, now);
        }
        to != at
    }

    /// Where a word to the left leads. In a password that's all the way, so that it doesn't tell where words are.
    fn word_left(&self, text: &str) -> usize {
        if self.secret { 0 } else { word_before(text, self.caret) }
    }

    fn word_right(&self, text: &str) -> usize {
        if self.secret { text.len() } else { word_after(text, self.caret) }
    }

    /// Deletes the selection and returns it for the clipboard. Leaves passwords alone.
    pub fn cut(&mut self, text: &mut String, now: f64) -> String {
        self.sync(text);
        let taken = self.selected(text).to_owned();
        if !taken.is_empty() {
            self.delete(text, EditMove::Left, now);
        }
        taken
    }

    pub fn undo(&mut self, text: &mut String) -> bool {
        self.sync(text);
        if self.is_composing() {
            return false;
        }
        let Some(step) = self.undo.pop() else { return false };
        self.splice(text, step.at, step.at + step.inserted.len(), &step.removed);
        self.anchor = step.anchor;
        self.caret = step.caret;
        self.joining = false;
        self.redo.push(step);
        true
    }

    pub fn redo(&mut self, text: &mut String) -> bool {
        self.sync(text);
        if self.is_composing() {
            return false;
        }
        let Some(step) = self.redo.pop() else { return false };
        self.splice(text, step.at, step.at + step.removed.len(), &step.inserted);
        self.caret = step.after;
        self.anchor = step.after;
        self.joining = false;
        self.undo.push(step);
        true
    }
}

fn joins_step(last: &EditStep, from: usize, removed: &str, with: &str, kind: EditKind, now: f64) -> bool {
    if last.kind != kind || now - last.time >= EDIT_PAUSE {
        return false;
    }
    match kind {
        EditKind::Typed => {
            // A new word is a new step
            let new_word = ends_blank(&last.inserted) && !ends_blank(with);
            removed.is_empty() && from == last.at + last.inserted.len() && !new_word
        }
        EditKind::Backspaced => from + removed.len() == last.at,
        EditKind::Deleted => from == last.at,
        EditKind::Other => false,
    }
}

fn ends_blank(text: &str) -> bool {
    text.ends_with(char::is_whitespace)
}

// Input methods

impl Editor {
    /// What's being composed now, with the caret in bytes of it. Takes the place of the selection. Empty ends it without
    /// a trace, what's committed comes as typed text.
    pub fn compose(&mut self, text: &mut String, composing: &str, caret: usize, now: f64) {
        self.sync(text);
        if !composing.is_empty() && self.has_selection() {
            let s = self.selection();
            // As typed, so that one undo brings back what was there before the composed text
            self.edit(text, s.from, s.to, "", EditKind::Typed, now);
        }
        // However long composing takes, it's one go
        if self.joining
            && let Some(last) = self.undo.last_mut()
        {
            last.time = now;
        }
        self.composing = composing.into();
        self.composing_caret = composing.floor_char_boundary(caret);
    }

    pub fn end_compose(&mut self) {
        self.composing = Str::EMPTY;
        self.composing_caret = 0;
    }
}

// Moving

impl Editor {
    /// Puts the caret at a byte of the text, `select` leaves the other end of the selection where it is.
    pub fn move_to(&mut self, text: &str, at: usize, select: bool) {
        self.sync(text);
        self.place(text, at, select);
    }

    /// [`Editor::move_to`] in a text that's known.
    fn place(&mut self, text: &str, at: usize, select: bool) {
        self.caret = caret_near(text, at);
        if !select {
            self.anchor = self.caret;
        }
        self.at_line_end = false;
        self.goal = UNSET;
        self.joining = false;
    }

    pub fn select_all(&mut self, text: &str) {
        self.sync(text);
        self.place(text, 0, false);
        self.place(text, text.len(), true);
    }

    /// The line the caret is in.
    pub fn line<L: EditLines>(&self, text: &str, lines: &L) -> usize {
        line_with(lines, self.to_view(text, self.caret), self.at_line_end)
    }

    pub fn go<L: EditLines>(&mut self, text: &str, go: EditMove, select: bool, lines: &L) {
        self.sync(text);
        let s = self.selection();
        let leaves = !select && !s.is_empty();
        let to = match go {
            EditMove::Left if leaves => s.from,
            EditMove::Left => caret_before(text, self.caret),
            EditMove::Right if leaves => s.to,
            EditMove::Right => caret_after(text, self.caret),
            EditMove::WordLeft => self.word_left(text),
            EditMove::WordRight => self.word_right(text),
            EditMove::Start => 0,
            EditMove::End => text.len(),
            EditMove::LineStart => {
                let line = self.line(text, lines);
                self.from_view(text, lines.bytes(line).from)
            }
            EditMove::LineEnd => {
                let line = self.line(text, lines);
                return self.move_in_line(text, lines, line, lines.bytes(line).to, select);
            }
            EditMove::Up => return self.go_lines(text, lines, 1, true, select),
            EditMove::Down => return self.go_lines(text, lines, 1, false, select),
            EditMove::PageUp => return self.go_lines(text, lines, self.page, true, select),
            EditMove::PageDown => return self.go_lines(text, lines, self.page, false, select),
        };
        self.place(text, to, select);
    }

    /// To byte `at` of the view, which is in `line` even if it's also the start of the next.
    fn move_in_line<L: EditLines>(&mut self, text: &str, lines: &L, line: usize, at: usize, select: bool) {
        self.place(text, self.from_view(text, at), select);
        let shown = self.to_view(text, self.caret);
        self.at_line_end =
            line + 1 < lines.total() && shown == lines.bytes(line).to && lines.bytes(line + 1).from == shown;
    }

    /// Up from the first line goes to the start, down from the last to the end.
    fn go_lines<L: EditLines>(&mut self, text: &str, lines: &L, by: usize, up: bool, select: bool) {
        let line = self.line(text, lines);
        let last = lines.total() - 1;
        let x = if is_set(self.goal) { self.goal } else { lines.x_at(line, self.to_view(text, self.caret)) };
        if up && line == 0 {
            self.place(text, 0, select);
        } else if !up && line >= last {
            self.place(text, text.len(), select);
        } else {
            let to = if up { line.saturating_sub(by) } else { (line + by).min(last) };
            self.move_in_line(text, lines, to, lines.at_x(to, x), select);
        }
        self.goal = x;
    }

    /// The pointer went down at `x` in a line. Two clicks select a word and three a line, `extend` (Shift) moves only the
    /// end of the selection.
    pub fn press<L: EditLines>(&mut self, text: &str, lines: &L, line: usize, x: f32, clicks: u32, extend: bool) {
        self.sync(text);
        let row = line.min(lines.total() - 1);
        if self.is_composing() {
            // `lines` have what's composed in them, so this is only good for one place
            let at = self.from_view(text, lines.at_x(row, x));
            self.end_compose();
            self.grain = EditGrain::Char;
            self.place(text, at, extend);
            self.pivot = EditRange { from: self.anchor, to: self.anchor };
            return;
        }
        self.grain = match clicks {
            _ if extend => EditGrain::Char,
            0 | 1 => EditGrain::Char,
            2 => EditGrain::Word,
            _ => EditGrain::Line,
        };
        if extend {
            self.pivot = EditRange { from: self.anchor, to: self.anchor };
            self.drag(text, lines, row, x);
            return;
        }
        self.pivot = self.unit_at(text, lines, row, x);
        if self.grain == EditGrain::Char {
            self.move_in_line(text, lines, row, lines.at_x(row, x), false);
        } else {
            self.place(text, self.pivot.from, false);
            self.place(text, self.pivot.to, true);
        }
    }

    /// The pointer moved while down.
    pub fn drag<L: EditLines>(&mut self, text: &str, lines: &L, line: usize, x: f32) {
        self.sync(text);
        let row = line.min(lines.total() - 1);
        let unit = self.unit_at(text, lines, row, x);
        let pivot = EditRange { from: caret_near(text, self.pivot.from), to: caret_near(text, self.pivot.to) };
        if unit.from < pivot.from {
            self.place(text, pivot.to, false);
            self.place(text, unit.from, true);
            return;
        }
        self.place(text, pivot.from, false);
        if self.grain == EditGrain::Char {
            self.move_in_line(text, lines, row, lines.at_x(row, x), true);
        } else {
            self.place(text, unit.to.max(pivot.to), true);
        }
    }

    /// The character, word or line under the pointer.
    fn unit_at<L: EditLines>(&self, text: &str, lines: &L, line: usize, x: f32) -> EditRange {
        let at = caret_near(text, self.from_view(text, lines.at_x(line, x)));
        match self.grain {
            EditGrain::Char => EditRange { from: at, to: at },
            _ if self.secret => EditRange { from: 0, to: text.len() },
            EditGrain::Line => line_around(text, at),
            EditGrain::Word => {
                // `at` is the nearer side of the character, the word needs the character itself
                let over = lines.under(line, x).map_or(at, |n| caret_near(text, self.from_view(text, n)));
                word_around(text, over)
            }
        }
    }
}

fn line_with<L: EditLines>(lines: &L, at: usize, at_line_end: bool) -> usize {
    let mut lo = 0;
    let mut hi = lines.total();
    // The last line that starts at or before `at`
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if lines.bytes(mid).from <= at {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let ends_before = at_line_end && lo > 0 && lines.bytes(lo).from == at && lines.bytes(lo - 1).to == at;
    if ends_before { lo - 1 } else { lo }
}

// Showing

const EDIT_DOT: &str = "\u{2022}";

impl Editor {
    /// What to lay out and paint.
    pub fn view(&self, text: &str) -> EditView {
        let caret = text.floor_char_boundary(self.caret);
        let s = self.selection();
        let mut out = String::with_capacity(text.len() + self.composing.len());
        push_shown(&mut out, &text[..caret], self.secret);
        let from = out.len();
        push_shown(&mut out, &self.composing, self.secret);
        let to = out.len();
        push_shown(&mut out, &text[caret..], self.secret);
        EditView {
            text: out,
            caret: from + shown_len(&self.composing[..self.composing_caret], self.secret),
            selected: EditRange { from: self.to_view(text, s.from), to: self.to_view(text, s.to) },
            composed: EditRange { from, to },
        }
    }

    /// From a byte of the text to one of [`EditView::text`].
    pub fn to_view(&self, text: &str, at: usize) -> usize {
        let byte = text.floor_char_boundary(at);
        let shown = shown_len(&text[..byte], self.secret);
        if byte > self.caret { shown + shown_len(&self.composing, self.secret) } else { shown }
    }

    /// From a byte of [`EditView::text`] to one of the text. All of what's being composed is at the caret.
    pub fn from_view(&self, text: &str, shown: usize) -> usize {
        let start = shown_len(&text[..text.floor_char_boundary(self.caret)], self.secret);
        let len = shown_len(&self.composing, self.secret);
        let rest = if shown <= start + len { shown.min(start) } else { shown - len };
        if !self.secret {
            return caret_near(text, rest);
        }
        (0..rest / EDIT_DOT.len()).fold(0, |at, _| caret_after(text, at))
    }
}

fn push_shown(out: &mut String, text: &str, secret: bool) {
    if !secret {
        out.push_str(text);
        return;
    }
    out.extend(std::iter::repeat_n(EDIT_DOT, grapheme_count(text)));
}

fn shown_len(text: &str, secret: bool) -> usize {
    if secret { grapheme_count(text) * EDIT_DOT.len() } else { text.len() }
}

// Events

impl Editor {
    /// Does what an event means in a text field. `now` in seconds, for joining what's typed quickly into one step.
    /// `lines` may be from before the last change, then up and down are only roughly right.
    pub fn handle<L: EditLines>(&mut self, text: &mut String, event: &Event, lines: &L, now: f64) -> EditReply {
        if let Event::KeyDown { key, mods, .. } = event {
            // While composing, keys belong to the input method
            return if self.is_composing() { EditReply::DEFAULT } else { self.key(text, *key, *mods, lines, now) };
        }
        if self.read_only {
            return EditReply::DEFAULT;
        }
        let changed = match event {
            Event::Text(typed) => {
                self.end_compose();
                self.insert(text, typed, now)
            }
            Event::Compose { text: composing, caret } => {
                let before = text.len();
                self.compose(text, composing, *caret as usize, now);
                text.len() != before
            }
            Event::Paste(pasted) => self.paste(text, pasted, now),
            _ => return EditReply::DEFAULT,
        };
        EditReply { changed, used: true, ..EditReply::DEFAULT }
    }

    /// Ctrl works like Command here and Alt like Option, since no system uses the others for something else in a text.
    fn key<L: EditLines>(&mut self, text: &mut String, key: Key, mods: Mods, lines: &L, now: f64) -> EditReply {
        let mut r = EditReply { used: true, ..EditReply::DEFAULT };
        if let Some(way) = edit_move_of(key, mods) {
            let by_line = matches!(key, Key::Up | Key::Down | Key::PageUp | Key::PageDown);
            if !self.multiline && by_line && !mods.super_key {
                return EditReply::DEFAULT;
            }
            self.go(text, way, mods.shift, lines);
            return r;
        }
        let word = mods.ctrl || mods.alt;
        let command = (mods.ctrl || mods.super_key) && !mods.alt;
        if self.read_only {
            match key {
                Key::A if command => self.select_all(text),
                Key::C | Key::X if command => r.copy = some_text(self.selected(text)),
                Key::Insert if mods.ctrl => r.copy = some_text(self.selected(text)),
                Key::Enter if !self.multiline || command => r.submitted = true,
                _ => r.used = false,
            }
            return r;
        }
        match key {
            Key::Backspace => {
                let go = if mods.super_key {
                    EditMove::LineStart
                } else if word {
                    EditMove::WordLeft
                } else {
                    EditMove::Left
                };
                r.changed = self.delete(text, go, now);
            }
            Key::Delete if mods.shift && !word => {
                r.copy = Some(self.cut(text, now)).filter(|cut| !cut.is_empty());
                r.changed = r.copy.is_some();
            }
            Key::Delete => {
                r.changed = self.delete(text, if word { EditMove::WordRight } else { EditMove::Right }, now);
            }
            Key::Enter if self.multiline && !command => r.changed = self.insert(text, "\n", now),
            Key::Enter => r.submitted = true,
            Key::Insert if mods.shift => r.paste = true,
            Key::Insert if mods.ctrl => r.copy = some_text(self.selected(text)),
            Key::A if command => self.select_all(text),
            Key::C if command => r.copy = some_text(self.selected(text)),
            Key::X if command => {
                r.copy = Some(self.cut(text, now)).filter(|cut| !cut.is_empty());
                r.changed = r.copy.is_some();
            }
            Key::V if command => r.paste = true,
            Key::Z if command => r.changed = if mods.shift { self.redo(text) } else { self.undo(text) },
            Key::Y if command => r.changed = self.redo(text),
            _ => r.used = false,
        }
        r
    }
}

fn some_text(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

pub(crate) fn edit_move_of(key: Key, mods: Mods) -> Option<EditMove> {
    let word = mods.ctrl || mods.alt;
    Some(match key {
        Key::Left if mods.super_key => EditMove::LineStart,
        Key::Left if word => EditMove::WordLeft,
        Key::Left => EditMove::Left,
        Key::Right if mods.super_key => EditMove::LineEnd,
        Key::Right if word => EditMove::WordRight,
        Key::Right => EditMove::Right,
        Key::Up if mods.super_key => EditMove::Start,
        Key::Up => EditMove::Up,
        Key::Down if mods.super_key => EditMove::End,
        Key::Down => EditMove::Down,
        Key::Home if mods.ctrl => EditMove::Start,
        Key::Home => EditMove::LineStart,
        Key::End if mods.ctrl => EditMove::End,
        Key::End => EditMove::LineEnd,
        Key::PageUp => EditMove::PageUp,
        Key::PageDown => EditMove::PageDown,
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
