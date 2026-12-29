//! Text between the platform's shaping and painting: which style a text has, and the cache of shaped and wrapped texts.
//! Breaking lines is in `text_wrap.blood`, positions of glyphs and carets in `text_lines.blood`.

mod lines;
mod wrap;

use crate::*;

pub use lines::*;
pub use wrap::*;

/// Shaped and wrapped texts, kept from frame to frame, and the buffers of [`layout`].
#[derive(Clone, Debug)]
pub struct Texts {
    /// By [`Node::para`]. Slots are reused, so an index is only good until its text wasn't used for [`PARA_LIFE`] layouts.
    pub paras: Vec<Para>,
    /// The text styles of this frame, and which one a node has, by its index
    pub looks: Vec<TextLook>,
    pub look_of: Vec<u32>,
    /// The first of the paras with a hash, the others follow through [`Para::next_same`]
    pub(crate) index: IdMap<u32>,
    pub(crate) free: Vec<u32>,
    /// The para a node had last, by its index in [`Ui::kept`]
    pub(crate) memo: Vec<u32>,
    /// Counts layouts
    pub(crate) tick: u64,
    pub(crate) boxes: Vec<LBox>,
    pub(crate) flex: Vec<FlexItem>,
    pub(crate) grid: GridWork,
    pub(crate) roots: Vec<u32>,
    /// Something is aligned to its first line of text
    pub(crate) baselines: bool,
    pub(crate) scrollers: Vec<u32>,
    pub(crate) sides: Vec<PlacedSide>,
    pub(crate) old_sides: Vec<PlacedSide>,
}

impl Texts {
    pub fn new() -> Texts {
        todo!()
    }
}

/// How many layouts a text stays without being used.
pub const PARA_LIFE: u64 = 120;

/// The text style of a node, after what it inherits. `line_height` is a multiple of `size`, not set for the font's own.
#[derive(Clone, Copy, Debug)]
pub struct TextLook {
    pub size: f32,
    pub weight: u32,
    pub italic: bool,
    pub line_height: f32,
    pub spacing: f32,
    pub fg: Color,
    /// The nodes whose `font` and `features` count, or [`NIL`] for [`Ui::font`] and none
    pub font_node: u32,
    pub features_node: u32,
    /// A hash of everything but `fg`
    pub key: u64,
}

impl TextLook {
    pub fn new(size: f32, fg: Color) -> Self {
        Self {
            size,
            weight: 400,
            italic: false,
            line_height: UNSET,
            spacing: 0.0,
            fg,
            font_node: NIL,
            features_node: NIL,
            key: 0,
        }
    }
}

/// What the lines of a [`Para`] depend on besides its text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ParaFit {
    /// Infinite when nothing depends on it
    pub(crate) w: f32,
    pub(crate) lines: u32,
    pub(crate) nowrap: bool,
    pub(crate) align: Align,
}

defaults! {
    /// One text in one style, wrapped to a width.
    #[derive(Clone, Debug)]
    pub struct Para {
        pub text: Str = Str::EMPTY,
        /// `spacing` is already in the advances, and tabs are four spaces wide
        pub shaped: Shaped = Shaped::DEFAULT,
        /// The size in points of each of its runs, as parts of a text can have their own
        pub sizes: Vec<f32> = Vec::new(),
        /// The ellipsis, when a line has `dots`
        pub dots: Shaped = Shaped::DEFAULT,
        pub lines: Vec<ParaLine> = Vec::new(),
        /// Of the widest line, and of all lines
        pub w: f32 = 0.0,
        pub h: f32 = 0.0,
        /// The width it needs to wrap nowhere, and that of its longest word
        pub natural_w: f32 = 0.0,
        pub word_w: f32 = 0.0,
        /// Some of the text isn't on any line
        pub cut: bool = false,
        /// The style of all that has none of its own, and of the ellipsis
        pub spec: TextSpec = TextSpec::DEFAULT,
        /// How far the pen moves for the cluster that starts at a byte, by byte
        pub(crate) adv: Vec<f32> = Vec::new(),
        pub(crate) words: Vec<TextWord> = Vec::new(),
        pub(crate) hard_lines: u32 = 0,
        /// Has something from right to left, and then which way each line of the text goes
        pub(crate) bidi: bool = false,
        pub(crate) ways: Vec<TextWay> = Vec::new(),
        /// What every line has at least
        pub(crate) ascent: f32 = 0.0,
        pub(crate) descent: f32 = 0.0,
        pub(crate) line_gap: f32 = 0.0,
        pub(crate) line_height: f32 = UNSET,
        pub(crate) spacing: f32 = 0.0,
        pub(crate) key: u64 = 0,
        pub(crate) look: u64 = 0,
        pub(crate) next_same: u32 = NIL,
        /// The last layout that used it
        pub(crate) used: u64 = 0,
        pub(crate) fit: ParaFit = ParaFit { w: - 1.0, lines: 0, nowrap: false, align: Align::Start },
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ParaLine {
    /// Range of bytes, without the spaces the line was broken at
    pub start: u32,
    pub end: u32,
    /// Top and baseline from the top of the text
    pub y: f32,
    pub base: f32,
    pub h: f32,
    pub x: f32,
    pub w: f32,
    /// The end with those spaces, but without a newline
    pub tail: u32,
    /// Ends with an ellipsis, which `w` includes
    pub dots: bool,
    /// Its text runs from right to left
    pub rtl: bool,
}

impl ParaLine {
    pub fn new(start: u32, end: u32, y: f32, base: f32, h: f32, x: f32, w: f32) -> Self {
        Self { start, end, y, base, h, x, w, tail: 0, dots: false, rtl: false }
    }
}

/// Something that stays on one line, and the spaces after it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextWord {
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) next: u32,
    pub(crate) w: f32,
    pub(crate) gap: f32,
    /// A newline or the end of the text comes after it
    pub(crate) hard: bool,
}

impl TextWord {
    pub(crate) fn new(start: u32, end: u32, next: u32, w: f32, gap: f32) -> Self {
        Self { start, end, next, w, gap, hard: false }
    }
}

/// The direction of the text up to a newline.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextWay {
    pub(crate) end: u32,
    pub(crate) rtl: bool,
}

/// A part of a text that's shaped in a style of its own.
#[derive(Clone, Debug)]
pub(crate) struct TextPart {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) spec: TextSpec,
}

/// 8 bytes at a time.
pub(crate) fn hash_text(bytes: &[u8], seed: u64) -> u64 {
    todo!()
}

pub(crate) fn weight_number(w: Weight, inherited: u32) -> u32 {
    todo!()
}

impl TextLook {
    /// With its `key`. `nodes` has the fonts and features, `usual` is [`Ui::font`].
    pub(crate) fn keyed(self, nodes: &[Node], usual: &str) -> TextLook {
        todo!()
    }
}

pub(crate) fn theme_look(t: Theme, usual: &str) -> TextLook {
    todo!()
}

/// The look of node `n`, whose parent has `above`, or nothing when it's the same. `theme` is [`theme_look`].
pub(crate) fn own_look(
    s: &Style,
    above: TextLook,
    theme: TextLook,
    n: u32,
    nodes: &[Node],
    usual: &str,
) -> Option<TextLook> {
    todo!()
}

impl TextLook {
    pub(crate) fn spec(self, nodes: &[Node], usual: &str) -> TextSpec {
        todo!()
    }
}

/// The key of a node's text: the one of its look, with what its spans change about shaping.
pub(crate) fn spans_key(spans: &[Span], n: &Node, key: u64) -> u64 {
    todo!()
}

/// The parts of a node's text that are shaped on their own, none when there's just one style.
pub(crate) fn text_parts(spans: &[Span], n: &Node, base: &TextSpec) -> Vec<TextPart> {
    todo!()
}

impl Ui {
    /// The index in [`Ui::spans`] of what has byte `at` of the text of a node, such as [`PlacedGlyph::cluster`], or [`NIL`].
    pub fn span_at(&self, node: u32, at: u32) -> u32 {
        todo!()
    }

    /// The text style of a node after layout, with everything it inherits.
    pub fn text_look(&self, node: u32) -> TextLook {
        todo!()
    }
}

/// The para of `text`, or [`NIL`] when it has to be made. `kept` remembers it, so a text that didn't change isn't hashed.
pub(crate) fn find_para(texts: &mut Texts, text: &str, look: usize, kept: u32) -> u32 {
    todo!()
}

/// Shapes a text that [`find_para`] didn't find.
pub(crate) fn make_para(
    fonts: &dyn Fonts,
    texts: &mut Texts,
    text: &str,
    key: u64,
    look: TextLook,
    spec: TextSpec,
    parts: &[TextPart],
    kept: u32,
) -> u32 {
    todo!()
}

impl Texts {
    pub(crate) fn add(&mut self, p: Para) -> u32 {
        todo!()
    }
}

/// Wraps the text of para `at` as `wanted` says. When another node uses it otherwise in this layout, it's copied.
pub(crate) fn fit_para(fonts: &dyn Fonts, texts: &mut Texts, at: u32, wanted: ParaFit, kept: u32) -> u32 {
    todo!()
}

impl ParaFit {
    #[inline]
    pub(crate) fn same(self, b: ParaFit) -> bool {
        todo!()
    }
}

impl Para {
    /// The same for every width when the text needs no wrapping, so texts that stay on their line are never wrapped again.
    pub(crate) fn simpler(&self, fit: ParaFit) -> ParaFit {
        todo!()
    }
}

impl Texts {
    /// Keeps a para for the next layout that no node of the tree uses, for nodes that play their `exit`.
    pub fn hold(&mut self, para: u32) {
        todo!()
    }

    /// Drops texts that weren't used for a while. Looks at all of them only now and then.
    pub(crate) fn sweep(&mut self) {
        todo!()
    }
}
