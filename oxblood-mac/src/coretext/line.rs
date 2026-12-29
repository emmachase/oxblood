//! The way into and out of Core Text's lines, without Core Text.

use oxblood_core::{Glyph, Shaped, TextRun, next_grapheme};

use crate::geometry::Pair;

/// Text in UTF-16, and for every unit the byte its character starts at and the one its grapheme cluster does.
#[derive(Debug, Default)]
pub struct Units {
    pub text: Vec<u16>,
    pub bytes: Vec<u32>,
    pub clusters: Vec<u32>,
    /// The first letter is written from right to left, and so the whole
    pub rtl: bool,
}

/// Glyphs of one CTRun, from the left
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub font: u32,
    /// Range in the lists of [`Line`]
    pub first: usize,
    pub count: usize,
    /// The first unit of its text
    pub start: usize,
    pub rtl: bool,
}

/// What Core Text says about a line. Pieces are in the order they're seen, from the left.
#[derive(Debug, Default)]
pub struct Line {
    pub pieces: Vec<Piece>,
    pub ids: Vec<u16>,
    /// From the line's origin, y goes up
    pub places: Vec<Pair>,
    pub advances: Vec<Pair>,
    /// The unit of the text each glyph is for
    pub units: Vec<isize>,
}

impl Line {
    pub fn clear(&mut self) {
        self.pieces.clear();
        self.ids.clear();
        self.places.clear();
        self.advances.clear();
        self.units.clear();
    }
}

impl Units {
    /// Control characters become spaces.
    pub fn load(&mut self, text: &str) {
        self.text.clear();
        self.bytes.clear();
        self.clusters.clear();
        self.rtl = false;
        let (mut cluster, mut next) = (0, 0);
        let mut decided = false;
        for (at, c) in text.char_indices() {
            if at >= next {
                cluster = at;
                next = next_grapheme(text, at);
            }
            if !decided && (is_rtl(c) || c.is_alphabetic()) {
                decided = true;
                self.rtl = is_rtl(c);
            }
            let shown = if c.is_ascii_control() { ' ' } else { c };
            for unit in shown.encode_utf16(&mut [0; 2]) {
                self.text.push(*unit);
                self.bytes.push(at as u32);
                self.clusters.push(cluster as u32);
            }
        }
    }
}

/// Letters of scripts written from right to left. The first letter gives the text its direction.
fn is_rtl(c: char) -> bool {
    let digit = matches!(c, '\u{660}'..='\u{669}' | '\u{6f0}'..='\u{6f9}');
    let mark = matches!(c, '\u{591}'..='\u{5bd}' | '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}');
    !digit
        && !mark
        && matches!(
            c,
            '\u{590}'..='\u{8ff}'
                | '\u{200f}'
                | '\u{fb1d}'..='\u{fdff}'
                | '\u{fe70}'..='\u{fefc}'
                | '\u{10800}'..='\u{10fff}'
                | '\u{1e800}'..='\u{1efff}'
        )
}

/// The bidi level of every piece, in the order of the text. Core Text only says which way a piece goes, the rest follows
/// from where it is: `seen` has the place from the left of each piece and whether it goes from right to left.
///
/// Without embeddings there are only levels 0 to 2. In a line from left to right, a piece that goes that way too has level
/// 0 if everything before it is to its left. Otherwise it's a number among right to left text, which has level 2.
fn levels_of(seen: impl IntoIterator<Item = (usize, bool)>, line_rtl: bool) -> impl Iterator<Item = u8> {
    let mut furthest = 0;
    seen.into_iter().enumerate().map(move |(i, (at, rtl))| {
        let level = if rtl {
            1
        } else if line_rtl {
            2
        } else if at == i && (i == 0 || furthest < i) {
            0
        } else {
            2
        };
        furthest = furthest.max(at);
        level
    })
}

/// Makes clusters go only one way, so that glyphs that changed places are in one.
fn order_clusters(glyphs: &mut [Glyph], rtl: bool) {
    let mut least = u32::MAX;
    let mut lower = |g: &mut Glyph| {
        least = least.min(g.cluster);
        g.cluster = least;
    };
    if rtl { glyphs.iter_mut().for_each(&mut lower) } else { glyphs.iter_mut().rev().for_each(&mut lower) }
}

/// Fills `out` with runs in the order of the text. Their heights aren't set.
pub fn give_runs(line: &Line, units: &Units, length: usize, out: &mut Shaped) {
    // Where the pen is at the start of each piece
    let mut pen = 0.0;
    let mut pens = Vec::with_capacity(line.pieces.len());
    for p in &line.pieces {
        pens.push(pen);
        for advance in &line.advances[p.first..p.first + p.count] {
            pen += advance.x;
        }
    }
    let mut seen: Vec<usize> = (0..line.pieces.len()).collect();
    seen.sort_by_key(|at| line.pieces[*at].start);
    let levels = levels_of(seen.iter().map(|at| (*at, line.pieces[*at].rtl)), units.rtl);
    for (i, (&at, level)) in seen.iter().zip(levels).enumerate() {
        let p = line.pieces[at];
        // Runs have to cover all of the text
        let start = if i == 0 { 0 } else { units.bytes[p.start] };
        let end = seen.get(i + 1).map_or(length as u32, |next| units.bytes[line.pieces[*next].start]);
        let first = out.glyphs.len();
        let mut pen = pens[at];
        for k in p.first..p.first + p.count {
            let unit = (line.units[k].max(0) as usize).min(units.clusters.len() - 1);
            out.glyphs.push(Glyph {
                id: line.ids[k].into(),
                advance: line.advances[k].x as f32,
                dx: offset(line.places[k].x - pen),
                dy: offset(0.0 - line.places[k].y),
                cluster: units.clusters[unit].max(start),
            });
            pen += line.advances[k].x;
        }
        order_clusters(&mut out.glyphs[first..], p.rtl);
        out.runs
            .push(TextRun { level, ..TextRun::new(p.font, first as u32, p.count as u32, start, end, 0.0, 0.0, 0.0) });
    }
}

/// Without what comes from adding up
fn offset(x: f64) -> f32 {
    if x.abs() < 0.001 { 0.0 } else { x as f32 }
}

#[cfg(test)]
mod tests;
