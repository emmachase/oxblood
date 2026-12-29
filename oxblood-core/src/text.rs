//! Text between the platform's shaping and painting: which style a text has, and the cache of shaped and wrapped texts.
//! Breaking lines is in `text/wrap.rs`, positions of glyphs and carets in `text/lines.rs`.

mod lines;
mod wrap;

use crate::*;

pub use lines::*;
pub(crate) use wrap::*;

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
        Texts {
            paras: Vec::new(),
            looks: Vec::new(),
            look_of: Vec::new(),
            index: IdMap::default(),
            free: Vec::new(),
            memo: Vec::new(),
            tick: 2,
            boxes: Vec::new(),
            flex: Vec::new(),
            grid: GridWork::DEFAULT,
            roots: Vec::new(),
            baselines: false,
            scrollers: Vec::new(),
            sides: Vec::new(),
            old_sides: Vec::new(),
        }
    }
}

impl Default for Texts {
    fn default() -> Self {
        Self::new()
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
#[derive(Clone, Copy, Debug, PartialEq)]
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
        pub(crate) fit: ParaFit = ParaFit { w: -1.0, lines: 0, nowrap: false, align: Align::Start },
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

/// The direction of the text up to a newline.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextWay {
    pub(crate) end: u32,
    pub(crate) rtl: bool,
}

/// A part of a text that's shaped in a style of its own. It starts where the one before ends.
#[derive(Clone, Debug)]
pub(crate) struct TextPart {
    pub(crate) to: u32,
    pub(crate) spec: TextSpec,
}

#[inline]
fn stir(h: u64, x: u64) -> u64 {
    let a = (h ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    a ^ (a >> 32)
}

/// 8 bytes at a time.
pub(crate) fn hash_text(bytes: &[u8], seed: u64) -> u64 {
    let (words, rest) = bytes.as_chunks();
    let h = words.iter().fold(stir(seed, bytes.len() as u64), |h, word| stir(h, u64::from_le_bytes(*word)));
    stir(h, rest.iter().fold(0, |all, byte| (all << 8) | u64::from(*byte)))
}

pub(crate) fn weight_number(w: Weight, inherited: u32) -> u32 {
    match w {
        Weight::Theme => inherited,
        Weight::Light => 300,
        Weight::Regular => 400,
        Weight::Medium => 500,
        Weight::Semibold => 600,
        Weight::Bold => 700,
        Weight::Exact(n) => n,
    }
}

impl TextLook {
    /// With its `key`. `nodes` has the fonts and features, `usual` is [`Ui::font`].
    pub(crate) fn keyed(self, nodes: &[Node], usual: &str) -> TextLook {
        let mut h = stir(self.size.to_bits().into(), u64::from(self.weight) * 2 + u64::from(self.italic));
        h = stir(h, self.line_height.to_bits().into());
        h = stir(h, self.spacing.to_bits().into());
        if self.font_node != NIL {
            h = hash_text(nodes[self.font_node as usize].style.font.as_bytes(), h);
        } else if !usual.is_empty() {
            h = hash_text(usual.as_bytes(), h);
        }
        if self.features_node != NIL {
            h = hash_text(nodes[self.features_node as usize].style.features.as_bytes(), h.wrapping_add(1));
        }
        TextLook { key: h, ..self }
    }

    pub(crate) fn spec(self, nodes: &[Node], usual: &str) -> TextSpec {
        TextSpec {
            font: if self.font_node == NIL { usual.into() } else { nodes[self.font_node as usize].style.font.clone() },
            size: self.size,
            weight: self.weight,
            italic: self.italic,
            features: if self.features_node == NIL {
                Str::EMPTY
            } else {
                nodes[self.features_node as usize].style.features.clone()
            },
        }
    }
}

pub(crate) fn theme_look(t: Theme, usual: &str) -> TextLook {
    TextLook { spacing: t.spacing, line_height: t.line_height, ..TextLook::new(t.size, t.text) }.keyed(&[], usual)
}

/// The look of node `n`, whose parent has `above`, or nothing when it's the same. `theme` is [`theme_look`].
pub(crate) fn own_look(
    s: &Style,
    mut above: TextLook,
    theme: TextLook,
    n: u32,
    nodes: &[Node],
    usual: &str,
) -> Option<TextLook> {
    let font = !s.font.is_empty();
    let features = !s.features.is_empty();
    // What floats isn't part of the text it hangs on, so a tooltip of a bold button isn't bold
    let anew = s.place.floats()
        && (above.weight != theme.weight
            || above.italic
            || above.spacing != theme.spacing
            || or_else(above.line_height, 0.0) != or_else(theme.line_height, 0.0));
    if anew {
        above.weight = theme.weight;
        above.italic = false;
        above.line_height = theme.line_height;
        above.spacing = theme.spacing;
    }
    if !(anew
        || is_set(s.size)
        || s.weight != Weight::Theme
        || s.italic
        || font
        || features
        || is_set(s.line_height)
        || is_set(s.spacing)
        || s.fg.is_set())
    {
        return None;
    }
    let look = TextLook {
        size: or_else(s.size, above.size),
        weight: weight_number(s.weight, above.weight),
        italic: s.italic || above.italic,
        line_height: or_else(s.line_height, above.line_height),
        spacing: or_else(s.spacing, above.spacing),
        fg: s.fg.or_else(above.fg),
        font_node: if font { n } else { above.font_node },
        features_node: if features { n } else { above.features_node },
        key: 0,
    };
    Some(look.keyed(nodes, usual))
}

impl Span {
    /// Whether it changes which glyphs come out, and not just how they're painted.
    fn reshapes(&self) -> bool {
        is_set(self.size)
            || self.weight != Weight::Theme
            || self.italic
            || !self.font.is_empty()
            || !self.features.is_empty()
    }
}

/// The key of a node's text: the one of its look, with what its spans change about shaping.
pub(crate) fn spans_key(spans: &[Span], n: &Node, key: u64) -> u64 {
    let mut h = key;
    for s in spans[n.spans_from as usize..n.spans_to as usize].iter().filter(|s| s.reshapes()) {
        h = stir(h, (u64::from(s.from - n.text_from) << 32) | u64::from(s.to - n.text_from));
        let weight = u64::from(weight_number(s.weight, 0)) * 2 + u64::from(s.italic);
        h = stir(h, (u64::from(s.size.to_bits()) << 32) | weight);
        h = hash_text(s.features.as_bytes(), hash_text(s.font.as_bytes(), h));
    }
    h
}

/// The parts of a node's text that are shaped on their own, none when there's just one style.
pub(crate) fn text_parts(spans: &[Span], n: &Node, base: &TextSpec) -> Vec<TextPart> {
    let spans = &spans[n.spans_from as usize..n.spans_to as usize];
    if !spans.iter().any(Span::reshapes) {
        return Vec::new();
    }
    let mut parts: Vec<TextPart> = Vec::new();
    for s in spans {
        let mut spec = base.clone();
        if s.reshapes() {
            spec.size = or_else(s.size, base.size);
            spec.weight = weight_number(s.weight, base.weight);
            spec.italic = s.italic || base.italic;
            if !s.font.is_empty() {
                spec.font = s.font.clone();
            }
            if !s.features.is_empty() {
                spec.features = s.features.clone();
            }
        }
        match parts.last_mut() {
            // Spans that differ in color only are one part, so ligatures and kerning go on
            Some(last) if same_spec(&last.spec, &spec) => last.to = s.to - n.text_from,
            _ if s.to > s.from => parts.push(TextPart { to: s.to - n.text_from, spec }),
            _ => {}
        }
    }
    parts
}

fn same_spec(a: &TextSpec, b: &TextSpec) -> bool {
    a.size == b.size && a.weight == b.weight && a.italic == b.italic && a.font == b.font && a.features == b.features
}

impl Ui {
    /// The index in [`Ui::spans`] of what has byte `at` of the text of a node, such as [`PlacedGlyph::cluster`], or [`NIL`].
    pub fn span_at(&self, node: u32, at: u32) -> u32 {
        let n = &self.nodes[node as usize];
        let spans = &self.spans[n.spans_from as usize..n.spans_to as usize];
        let byte = n.text_from + at;
        let i = spans.partition_point(|s| s.to <= byte);
        if spans.get(i).is_some_and(|s| s.from <= byte) { n.spans_from + i as u32 } else { NIL }
    }

    /// The text style of a node after layout, with everything it inherits.
    pub fn text_look(&self, node: u32) -> TextLook {
        self.texts.looks[self.texts.look_of[node as usize] as usize]
    }
}

/// The para of `text`, or [`NIL`] when it has to be made. `kept` remembers it, so a text that didn't change isn't hashed.
pub(crate) fn find_para(texts: &mut Texts, text: &str, look: u64, kept: u32) -> u32 {
    let kept = kept as usize;
    if texts.memo.len() <= kept {
        texts.memo.resize(kept + 1, NIL);
    }
    let last = texts.memo[kept];
    if last != NIL && texts.paras[last as usize].is(text, look) {
        return last;
    }
    let mut at = texts.first_with(hash_text(text.as_bytes(), look));
    while at != NIL {
        let p = &texts.paras[at as usize];
        if p.is(text, look) {
            texts.memo[kept] = at;
            return at;
        }
        at = p.next_same;
    }
    NIL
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
    let mut p = Para {
        text: text.into(),
        key: hash_text(text.as_bytes(), key),
        look: key,
        used: texts.tick - 1,
        spec,
        line_height: look.line_height,
        spacing: look.spacing,
        ..Para::DEFAULT
    };
    shape_para(fonts, &mut p, parts);
    let at = texts.add(p);
    texts.memo[kept as usize] = at;
    at
}

/// Wraps the text of para `at` as `wanted` says. When another node uses it otherwise in this layout, it's copied.
pub(crate) fn fit_para(fonts: &dyn Fonts, texts: &mut Texts, at: u32, wanted: ParaFit, kept: u32) -> u32 {
    let p = &texts.paras[at as usize];
    let fit = p.simpler(wanted);
    let mut found = at;
    if p.used == texts.tick && p.fit != fit {
        // One that fits already, or one that's free
        found = NIL;
        let mut spare = NIL;
        let mut i = texts.first_with(p.key);
        while i != NIL {
            let other = &texts.paras[i as usize];
            if other.is(&p.text, p.look) {
                if other.fit == fit {
                    found = i;
                    break;
                }
                if other.used != texts.tick {
                    spare = i;
                }
            }
            i = other.next_same;
        }
        if found == NIL {
            found = spare;
        }
        if found == NIL {
            let copy = p.clone();
            found = texts.add(copy);
        }
    }
    let p = &mut texts.paras[found as usize];
    if p.fit != fit {
        wrap_para(fonts, p, fit);
    }
    p.used = texts.tick;
    texts.memo[kept as usize] = found;
    found
}

impl Para {
    /// Whether it's `text` in the style `look`.
    #[inline]
    fn is(&self, text: &str, look: u64) -> bool {
        self.look == look && self.text.as_str() == text
    }

    /// The same for every width when the text needs no wrapping, so texts that stay on their line are never wrapped again.
    fn simpler(&self, fit: ParaFit) -> ParaFit {
        if self.natural_w > fit.w + WRAP_SLACK {
            return fit;
        }
        let left = matches!(fit.align, Align::Start | Align::Stretch) && !self.bidi;
        ParaFit {
            w: if left { f32::INFINITY } else { fit.w },
            lines: if self.hard_lines <= fit.lines { 0 } else { fit.lines },
            nowrap: false,
            align: if left { Align::Start } else { fit.align },
        }
    }
}

impl Texts {
    /// The first para with a hash, or [`NIL`].
    fn first_with(&self, key: u64) -> u32 {
        self.index.get(&key).copied().unwrap_or(NIL)
    }

    fn add(&mut self, mut p: Para) -> u32 {
        let key = p.key;
        p.next_same = self.first_with(key);
        let at = if let Some(slot) = self.free.pop() {
            self.paras[slot as usize] = p;
            slot
        } else {
            self.paras.push(p);
            (self.paras.len() - 1) as u32
        };
        self.index.insert(key, at);
        at
    }

    /// Keeps a para for the next layout that no node of the tree uses, for nodes that play their `exit`.
    pub fn hold(&mut self, para: u32) {
        if para != NIL {
            self.paras[para as usize].used = self.tick;
        }
    }

    /// Drops texts that weren't used for a while. Looks at all of them only now and then.
    pub(crate) fn sweep(&mut self) {
        self.tick += 1;
        if !self.tick.is_multiple_of(32) {
            return;
        }
        for p in 0..self.paras.len() {
            let used = self.paras[p].used;
            if used == 0 || used + PARA_LIFE >= self.tick {
                continue;
            }
            self.unlink(p as u32);
            self.paras[p] = Para::DEFAULT;
            self.free.push(p as u32);
        }
    }

    /// Takes a para out of the ones with its hash.
    fn unlink(&mut self, p: u32) {
        let Para { key, next_same: next, .. } = self.paras[p as usize];
        let mut at = self.first_with(key);
        if at == p {
            if next == NIL {
                self.index.remove(&key);
            } else {
                self.index.insert(key, next);
            }
            return;
        }
        while at != NIL {
            let other = &mut self.paras[at as usize];
            if other.next_same == p {
                other.next_same = next;
                return;
            }
            at = other.next_same;
        }
    }
}

#[cfg(test)]
mod tests;
