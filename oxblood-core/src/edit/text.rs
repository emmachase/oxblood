//! Where a caret may stand in a text and how far a word goes.

use crate::*;

defaults! {
    /// Bytes `from..to` of a text.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct EditRange {
        pub from: usize = 0,
        pub to: usize = 0,
    }
}

impl EditRange {
    pub fn is_empty(self) -> bool {
        todo!()
    }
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

/// `at` itself, or the end of the character it's in the middle of.
pub fn caret_near(text: &str, at: usize) -> usize {
    todo!()
}

pub fn caret_before(text: &str, at: usize) -> usize {
    todo!()
}

pub fn caret_after(text: &str, at: usize) -> usize {
    todo!()
}

/// The start of the next word, stopping at the end of the line on the way.
pub fn word_after(text: &str, at: usize) -> usize {
    todo!()
}

/// The start of the word before, stopping at the start of the line on the way.
pub fn word_before(text: &str, at: usize) -> usize {
    todo!()
}

/// The word the character at `at` is in.
pub fn word_around(text: &str, at: usize) -> EditRange {
    todo!()
}

/// The line `at` is in as written, without what ends it.
pub fn line_around(text: &str, at: usize) -> EditRange {
    todo!()
}
