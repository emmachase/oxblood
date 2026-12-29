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

pub use area::*;
pub use area_text::*;
pub use field::*;
pub use lines::*;
pub use pin::*;
pub use text::*;

pub trait EditLines {
    fn total(&self) -> usize;
    /// The bytes of a line, without a line break or the spaces it was wrapped at
    fn bytes(&self, line: usize) -> EditRange;
    fn x_at(&self, line: usize, at: usize) -> f32;
    fn at_x(&self, line: usize, x: f32) -> usize;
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
        todo!()
    }
    fn x_at(&self, _line: usize, _at: usize) -> f32 {
        todo!()
    }
    fn at_x(&self, _line: usize, _x: f32) -> usize {
        todo!()
    }
    fn under(&self, _line: usize, _x: f32) -> Option<usize> {
        todo!()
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
        todo!()
    }

    pub fn has_selection(&self) -> bool {
        todo!()
    }

    pub fn is_composing(&self) -> bool {
        todo!()
    }

    pub fn can_undo(&self) -> bool {
        todo!()
    }

    pub fn can_redo(&self) -> bool {
        todo!()
    }

    /// The selected text, empty for a password.
    pub fn selected(&self, text: &str) -> String {
        todo!()
    }

    /// Notices when the app changed the text by itself, and says so. The caret stays at the end if it was there, otherwise
    /// where it was as far as that still exists. There's nothing to undo then, the steps wouldn't fit anymore.
    /// Everything here calls it, a widget does too before it reads `caret`.
    pub fn sync(&mut self, text: &str) -> bool {
        todo!()
    }

    /// Puts `with` over bytes `from..to` without a word to anyone.
    pub(crate) fn splice(&mut self, text: &mut String, from: usize, to: usize, with: &str) {
        todo!()
    }

    /// Replaces bytes `from..to` as a step that can be undone, joined to the last one where that's what the user expects.
    pub(crate) fn edit(&mut self, text: &mut String, from: usize, to: usize, with: &str, kind: EditKind, now: f64) {
        todo!()
    }

    /// `typed` without what doesn't belong in a field, and with line breaks as this field has them.
    pub(crate) fn cleaned(&self, typed: &str) -> String {
        todo!()
    }

    /// As much of `typed` as fits over bytes `from..to` with [`Editor::max`].
    pub(crate) fn fitting(&self, text: &str, from: usize, to: usize, typed: String) -> String {
        todo!()
    }

    /// Types `typed` over the selection. `false` when nothing of it was allowed in.
    pub fn insert(&mut self, text: &mut String, typed: &str, now: f64) -> bool {
        todo!()
    }

    /// The same for the clipboard, as a step of its own.
    pub fn paste(&mut self, text: &mut String, pasted: &str, now: f64) -> bool {
        todo!()
    }

    pub(crate) fn put(&mut self, text: &mut String, typed: &str, kind: EditKind, now: f64) -> bool {
        todo!()
    }

    /// Deletes the selection, or from the caret to where `go` leads: a character with `.Left`, a word with `.WordRight`,
    /// and so on. Lines here are lines as written, wrapping doesn't matter.
    pub fn delete(&mut self, text: &mut String, go: EditMove, now: f64) -> bool {
        todo!()
    }

    /// Deletes the selection and returns it for the clipboard. Leaves passwords alone.
    pub fn cut(&mut self, text: &mut String, now: f64) -> String {
        todo!()
    }

    pub fn undo(&mut self, text: &mut String) -> bool {
        todo!()
    }

    pub fn redo(&mut self, text: &mut String) -> bool {
        todo!()
    }

    /// What's being composed now, with the caret in bytes of it. Takes the place of the selection. Empty ends it without
    /// a trace, what's committed comes as typed text.
    pub fn compose(&mut self, text: &mut String, composing: &str, caret: usize, now: f64) {
        todo!()
    }

    pub fn end_compose(&mut self) {
        todo!()
    }

    /// Puts the caret at a byte of the text, `select` leaves the other end of the selection where it is.
    pub fn move_to(&mut self, text: &str, at: usize, select: bool) {
        todo!()
    }

    pub fn select_all(&mut self, text: &str) {
        todo!()
    }

    /// The line the caret is in.
    pub fn line<L: EditLines>(&self, text: &str, lines: &L) -> usize {
        todo!()
    }

    pub fn go<L: EditLines>(&mut self, text: &str, go: EditMove, select: bool, lines: &L) {
        todo!()
    }

    /// To byte `at` of the view, which is in `line` even if it's also the start of the next.
    pub(crate) fn move_in_line<L: EditLines>(&mut self, text: &str, lines: &L, line: usize, at: usize, select: bool) {
        todo!()
    }

    /// The pointer went down at `x` in a line. Two clicks select a word and three a line, `extend` (Shift) moves only the
    /// end of the selection.
    pub fn press<L: EditLines>(&mut self, text: &str, lines: &L, line: usize, x: f32, clicks: u32, extend: bool) {
        todo!()
    }

    /// The pointer moved while down.
    pub fn drag<L: EditLines>(&mut self, text: &str, lines: &L, line: usize, x: f32) {
        todo!()
    }

    /// The character, word or line under the pointer.
    pub(crate) fn unit_at<L: EditLines>(&self, text: &str, lines: &L, line: usize, x: f32) -> EditRange {
        todo!()
    }
}

pub(crate) const EDIT_DOT: &str = "\u{2022}";

impl Editor {
    /// What to lay out and paint.
    pub fn view(&self, text: &str) -> EditView {
        todo!()
    }

    /// From a byte of the text to one of [`EditView::text`].
    pub fn to_view(&self, text: &str, at: usize) -> usize {
        todo!()
    }

    /// From a byte of [`EditView::text`] to one of the text. All of what's being composed is at the caret.
    pub fn from_view(&self, text: &str, shown: usize) -> usize {
        todo!()
    }

    /// Does what an event means in a text field. `now` in seconds, for joining what's typed quickly into one step.
    /// `lines` may be from before the last change, then up and down are only roughly right.
    pub fn handle<L: EditLines>(&mut self, text: &mut String, event: &Event, lines: &L, now: f64) -> EditReply {
        todo!()
    }

    /// Ctrl works like Command here and Alt like Option, since no system uses the others for something else in a text.
    pub(crate) fn key<L: EditLines>(
        &mut self,
        text: &mut String,
        key: Key,
        mods: Mods,
        lines: &L,
        now: f64,
    ) -> EditReply {
        todo!()
    }
}

pub(crate) fn edit_move_of(key: Key, mods: Mods) -> Option<EditMove> {
    todo!()
}
