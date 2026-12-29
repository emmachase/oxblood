//! The Unicode bidirectional algorithm for one line in one paragraph, without embeddings and isolates (the invisible
//! characters U+202A to U+202E and U+2066 to U+2069), which are ignored.

/// What a character does to the direction, with the names the standard has for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::upper_case_acronyms, reason = "the standard writes them like this")]
pub enum Bidi {
    /// Letters from left to right
    L,
    /// Letters from right to left
    R,
    /// The same in Arabic, where numbers behave differently
    AL,
    /// Digits
    EN,
    /// Arabic digits
    AN,
    /// Signs before or between numbers
    ES,
    /// Units like % after numbers
    ET,
    /// Separators in numbers
    CS,
    /// Marks on what's before
    NSM,
    /// Invisible characters
    BN,
    /// Spaces
    WS,
    /// Everything else
    ON,
}

use Bidi::*;

/// The class of characters where it isn't a matter of what script they belong to.
pub fn fixed_class(c: u32) -> Option<Bidi> {
    Some(match c {
        0x30..=0x39 | 0x6f0..=0x6f9 | 0x2070..=0x207e | 0x2080..=0x2089 => EN,
        0x660..=0x669 | 0x66b | 0x66c => AN,
        0x20a0..=0x20cf => ET,
        0x202a..=0x202e | 0x2066..=0x2069 | 0xfe00..=0xfe0f => BN,
        // + -
        0x2b | 0x2d | 0x2212 => ES,
        // # $ %
        0x23 | 0x24 | 0x25 | 0xa2..=0xa5 | 0xb0 | 0xb1 | 0x66a | 0x2030 => ET,
        // , . : /
        0x2c | 0x2e | 0x3a | 0x2f | 0xa0 | 0x60c | 0x202f => CS,
        // Space and tab
        0x20 | 0x09 | 0x2028 | 0x3000 | 0x2000..=0x200a => WS,
        0x200e => L,
        0x200f => R,
        0x61c => AL,
        0x200b..=0x200d | 0xfeff | 0xad => BN,
        _ => return None,
    })
}

/// The level of every character: even is left to right, odd right to left. The first letter decides about the whole.
/// `text` has the characters, for pairs of brackets.
pub fn levels(text: &[u32], classes: &[Bidi]) -> Vec<u8> {
    let first = classes.iter().find(|c| matches!(c, L | R | AL));
    let base = u8::from(matches!(first, Some(R | AL)));
    let outer = if base == 1 { R } else { L };
    let mut c = classes.to_vec();
    weak(&mut c, outer);
    brackets(text, classes, &mut c, outer);
    neutral(&mut c, outer);
    // Rules I1 and I2
    let level = |x: &Bidi| match x {
        R => 1,
        AN | EN => 2,
        _ => base * 2,
    };
    let mut out: Vec<u8> = c.iter().map(level).collect();
    // L1: spaces at the end belong to the paragraph
    let end = classes.iter().rposition(|c| !matches!(c, WS | BN)).map_or(0, |last| last + 1);
    out[end..].fill(base);
    out
}

/// W1 to W7: numbers and what belongs to them.
fn weak(c: &mut [Bidi], outer: Bidi) {
    let mut before = outer;
    for x in c.iter_mut() {
        // Invisible ones and marks are what they follow
        if matches!(x, NSM | BN) {
            *x = before;
        }
        before = *x;
    }
    let mut letter = outer;
    for x in c.iter_mut() {
        match x {
            L | R | AL => letter = *x,
            EN if letter == AL => *x = AN,
            _ => {}
        }
    }
    for x in c.iter_mut().filter(|x| **x == AL) {
        *x = R;
    }
    for i in 1..c.len().saturating_sub(1) {
        let around = c[i - 1];
        if around != c[i + 1] {
            continue;
        }
        match (around, c[i]) {
            (EN, ES | CS) => c[i] = EN,
            (AN, CS) => c[i] = AN,
            _ => {}
        }
    }
    let mut i = 0;
    while i < c.len() {
        if c[i] != ET {
            i += 1;
            continue;
        }
        let end = end_of(c, i, |x| x == ET);
        let number = (i > 0 && c[i - 1] == EN) || c.get(end) == Some(&EN);
        c[i..end].fill(if number { EN } else { ON });
        i = end;
    }
    letter = outer;
    for x in c {
        match x {
            ES | CS => *x = ON,
            L | R => letter = *x,
            EN if letter == L => *x = L,
            _ => {}
        }
    }
}

/// Where the ones from `start` on that are `like` this end.
fn end_of(c: &[Bidi], start: usize, like: impl Fn(Bidi) -> bool) -> usize {
    c[start..].iter().position(|x| !like(*x)).map_or(c.len(), |n| start + n)
}

/// Numbers count as right to left for what's around them.
fn strong(c: Bidi) -> Option<Bidi> {
    match c {
        L => Some(L),
        R | EN | AN => Some(R),
        _ => None,
    }
}

fn closing(c: u32) -> Option<u32> {
    match c {
        0x28 | 0x3008 | 0x300a | 0x300c => Some(c + 1),
        // [ and {
        0x5b | 0x7b => Some(c + 2),
        _ => None,
    }
}

/// N0: both brackets of a pair go the same way, that of what's in them.
fn brackets(text: &[u32], given: &[Bidi], c: &mut [Bidi], outer: Bidi) {
    let mut open: Vec<(u32, usize)> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, &x) in text.iter().enumerate() {
        if given[i] != ON {
            continue;
        }
        if let Some(close) = closing(x) {
            open.push((close, i));
        }
        if let Some(at) = open.iter().rposition(|o| o.0 == x) {
            pairs.push((open[at].1, i));
            open.truncate(at);
        }
    }
    pairs.sort_unstable();
    for (from, to) in pairs {
        let (mut same, mut other) = (false, false);
        for s in c[from + 1..to].iter().filter_map(|x| strong(*x)) {
            if s == outer {
                same = true;
            } else {
                other = true;
            }
        }
        if !same && !other {
            continue;
        }
        // With only the other direction inside, that counts when it's also what came before
        let way = if same { outer } else { c[..from].iter().rev().find_map(|x| strong(*x)).unwrap_or(outer) };
        c[from] = way;
        c[to] = way;
    }
}

/// N1 and N2: what's between two of the same direction goes with them, otherwise with the paragraph.
fn neutral(c: &mut [Bidi], outer: Bidi) {
    let mut i = 0;
    while i < c.len() {
        if strong(c[i]).is_some() {
            i += 1;
            continue;
        }
        let end = end_of(c, i, |x| strong(x).is_none());
        let before = if i == 0 { outer } else { strong(c[i - 1]).unwrap_or(outer) };
        let after = c.get(end).and_then(|x| strong(*x)).unwrap_or(outer);
        c[i..end].fill(if before == after { before } else { outer });
        i = end;
    }
}

#[cfg(test)]
mod tests;
