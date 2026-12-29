//! Where a caret may stand in a text and how far a word goes.

use unicode_segmentation::UnicodeSegmentation;

use crate::*;

defaults! {
    /// Bytes `from..to` of a text.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct EditRange {
        pub from: usize = 0,
        pub to: usize = 0,
    }
}

impl EditRange {
    pub fn is_empty(self) -> bool {
        self.from >= self.to
    }
}

/// How many characters a text has, as people count them.
pub(crate) fn grapheme_count(text: &str) -> usize {
    text.graphemes(true).count()
}

/// What belongs together when moving by words. Chinese and Japanese have no spaces, so there a run of one script
/// counts as a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WordClass {
    Break,
    Blank,
    Letters,
    Han,
    Hiragana,
    Katakana,
    Other,
}

/// The class of the character that starts at `at`, which has to be one.
fn word_class(text: &str, at: usize) -> WordClass {
    if newline_len(text.as_bytes(), at) > 0 {
        return WordClass::Break;
    }
    let Some(c) = text[at..].chars().next() else { return WordClass::Other };
    match c {
        _ if c.is_whitespace() => WordClass::Blank,
        '_' => WordClass::Letters,
        '\u{3041}'..='\u{309f}' => WordClass::Hiragana,
        '\u{30a1}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{ff66}'..='\u{ff9f}' => WordClass::Katakana,
        '\u{3400}'..='\u{9fff}' | '\u{3005}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}' => WordClass::Han,
        _ if c.is_alphanumeric() => WordClass::Letters,
        _ => WordClass::Other,
    }
}

/// `at` itself, or the end of the character it's in the middle of.
pub fn caret_near(text: &str, at: usize) -> usize {
    if at >= text.len() {
        return text.len();
    }
    let whole = text.floor_char_boundary(at);
    if whole == 0 {
        return if at == 0 { 0 } else { next_grapheme(text, 0) };
    }
    // What's before `whole` decides where its character starts, whatever comes after
    let start = prev_grapheme(text, whole);
    let end = next_grapheme(text, start);
    if end == whole && at > whole { next_grapheme(text, whole) } else { end }
}

pub fn caret_before(text: &str, at: usize) -> usize {
    prev_grapheme(text, at)
}

pub fn caret_after(text: &str, at: usize) -> usize {
    next_grapheme(text, at)
}

/// An apostrophe or point with letters or digits on both sides is part of the word: don't, 3.14.
fn is_inner_mark(text: &str, at: usize) -> bool {
    let Some(c @ ('\'' | '\u{2019}' | '.')) = text[at..].chars().next() else { return false };
    let after = at + c.len_utf8();
    at > 0
        && after < text.len()
        && word_class(text, prev_grapheme(text, at)) == WordClass::Letters
        && word_class(text, after) == WordClass::Letters
}

fn joins_word(text: &str, at: usize, class: WordClass) -> bool {
    word_class(text, at) == class || (class == WordClass::Letters && is_inner_mark(text, at))
}

/// The end of the run of characters like the one at `at`.
fn run_end(text: &str, at: usize) -> usize {
    let class = word_class(text, at);
    let mut to = next_grapheme(text, at);
    while to < text.len() && joins_word(text, to, class) {
        to = next_grapheme(text, to);
    }
    to
}

/// The start of the run of characters like the one before `at`.
fn run_start(text: &str, at: usize) -> usize {
    let mut from = prev_grapheme(text, at);
    let class = word_class(text, from);
    while from > 0 {
        let before = prev_grapheme(text, from);
        if !joins_word(text, before, class) {
            break;
        }
        from = before;
    }
    from
}

/// The start of the next word, stopping at the end of the line on the way.
pub fn word_after(text: &str, at: usize) -> usize {
    if at >= text.len() {
        return text.len();
    }
    let class = word_class(text, at);
    if class == WordClass::Break {
        return next_grapheme(text, at);
    }
    let to = if class == WordClass::Blank { at } else { run_end(text, at) };
    if to < text.len() && word_class(text, to) == WordClass::Blank { run_end(text, to) } else { to }
}

/// The start of the word before, stopping at the start of the line on the way.
pub fn word_before(text: &str, at: usize) -> usize {
    if at == 0 {
        return 0;
    }
    let before = prev_grapheme(text, at);
    match word_class(text, before) {
        WordClass::Break => before,
        WordClass::Blank => {
            let from = run_start(text, at);
            if from == 0 || word_class(text, prev_grapheme(text, from)) == WordClass::Break {
                from
            } else {
                run_start(text, from)
            }
        }
        _ => run_start(text, at),
    }
}

/// The word the character at `at` is in.
pub fn word_around(text: &str, at: usize) -> EditRange {
    if at >= text.len() || word_class(text, at) == WordClass::Break {
        return EditRange { from: at, to: at };
    }
    EditRange { from: run_start(text, next_grapheme(text, at)), to: run_end(text, at) }
}

/// The line `at` is in as written, without what ends it.
pub fn line_around(text: &str, at: usize) -> EditRange {
    let b = text.as_bytes();
    let mut from = at;
    while from > 0 && !ends_line(b, from) {
        from -= 1;
    }
    let mut to = at;
    while to < b.len() && newline_len(b, to) == 0 {
        to += 1;
    }
    EditRange { from, to }
}

/// A newline ends at byte `at`.
fn ends_line(b: &[u8], at: usize) -> bool {
    match b[at - 1] {
        b'\n' | b'\r' => true,
        0xa8 | 0xa9 => at >= 3 && newline_len(b, at - 3) == 3,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
