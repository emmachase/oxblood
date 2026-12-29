//! A long text in parts, one for each line as it was written, so that only parts that change are shaped again and only
//! those that can be seen are declared. How high the others are is a guess until they have been seen.

use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct AreaPart {
    /// Bytes of the text, without the newline
    pub(crate) from: usize,
    pub(crate) to: usize,
    /// How many lines it wraps to, and how high that is
    pub(crate) lines: usize,
    pub(crate) h: f32,
    /// How wide it is on one line, not set until it was laid out
    pub(crate) natural: f32,
    /// Its lines from the last layout, or [`NIL`]. Only from [`AreaText::learn`] until it's declared again.
    pub(crate) para: u32,
    pub(crate) y: f32,
    pub(crate) first: usize,
}

impl AreaPart {
    pub(crate) fn new(from: usize, to: usize) -> Self {
        Self { from, to, lines: 1, h: 0.0, natural: UNSET, para: NIL, y: 0.0, first: 0 }
    }
}

/// A part that was declared, and the node of its text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AreaShown {
    pub(crate) part: usize,
    pub(crate) id: u64,
}

defaults! {
    #[derive(Clone, Debug)]
    pub(crate) struct AreaText {
        pub(crate) text: Str = Str::EMPTY,
        pub(crate) parts: Vec<AreaPart> = Vec::new(),
        pub(crate) shown: Vec<AreaShown> = Vec::new(),
        /// The width it's wrapped to, 0 while nobody knows
        pub(crate) w: f32 = 0.0,
        pub(crate) line_h: f32 = 0.0,
        /// What the guesses are made with: how wide so many bytes were
        pub(crate) seen_w: f32 = 0.0,
        pub(crate) seen_len: usize = 0,
        pub(crate) guess_h: f32 = 0.0,
        pub(crate) guess_known: bool = false,
    }
}

impl AreaText {
    /// Takes over a text. Returns whether it's another one. Parts that stayed the same keep what's known about them.
    pub(crate) fn update(&mut self, text: &str) -> bool {
        todo!()
    }

    /// Guesses again when there's something new to go by. `line_h` counts until a line was seen.
    pub(crate) fn fit(&mut self, w: f32, line_h: f32) {
        todo!()
    }

    /// Takes over what the last layout made of the parts that were declared.
    pub(crate) fn learn(&mut self, ui: &Ui) {
        todo!()
    }

    pub(crate) fn height(&self) -> f32 {
        todo!()
    }

    /// The part that byte `at` is in, or whose newline it's at.
    pub(crate) fn part_at_byte(&self, at: usize) -> usize {
        todo!()
    }

    /// The part at a height, the first or last when it's outside.
    pub(crate) fn part_at(&self, y: f32) -> usize {
        todo!()
    }
}

/// Its lines for [`Editor`]. `texts` is that of the [`Ui`], for as long as something is asked.
#[derive(Clone, Debug)]
pub(crate) struct AreaLines {
    pub(crate) area: AreaText,
    pub(crate) texts: Texts,
}

impl AreaLines {
    /// The line at a height.
    pub(crate) fn line_at(&self, y: f32) -> usize {
        todo!()
    }
}

impl EditLines for AreaLines {
    fn total(&self) -> usize {
        todo!()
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
