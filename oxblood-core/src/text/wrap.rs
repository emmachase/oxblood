//! Shaping a text once, finding where it may be broken, and breaking it. The rules are the ones of UAX #14 that matter
//! in an interface: at spaces, after hyphens, and around Chinese, Japanese and Korean characters.

use crate::*;

/// How much wider than the box a line may be, so that rounding never breaks a text in the box made for it.
pub(crate) const WRAP_SLACK: f32 = 0.02;

/// The character at `at`, which is before the end.
#[inline]
pub(crate) fn char_at(text: &str, at: usize) -> char {
    let b = text.as_bytes()[at];
    if b < 128 { b.into() } else { text[at..].chars().next().unwrap_or_default() }
}

/// Where the grapheme at `at` ends.
#[inline]
pub(crate) fn after_char(text: &str, at: usize) -> usize {
    let b = text.as_bytes();
    if b[at] < 128 && b[at] != b'\r' && b.get(at + 1).is_none_or(|&next| next < 128) {
        return at + 1;
    }
    next_grapheme(text, at)
}

/// How many bytes the newline at `at` has, 0 when there's none.
#[inline]
pub(crate) fn newline_len(b: &[u8], at: usize) -> usize {
    match b[at] {
        b'\n' => 1,
        b'\r' if b.get(at + 1) == Some(&b'\n') => 2,
        b'\r' => 1,
        // U+2028 and U+2029
        0xe2 if matches!(b.get(at + 1..at + 3), Some([0x80, 0xa8 | 0xa9])) => 3,
        _ => 0,
    }
}

/// Fills in everything about `p` that doesn't depend on a width. `parts` have a style of their own.
pub(crate) fn shape_para(fonts: &dyn Fonts, p: &mut Para, parts: &[TextPart]) {
    p.adv = vec![0.0; p.text.len()];
    if parts.is_empty() && !p.text.is_empty() && is_plain(p.text.as_bytes()) {
        fonts.shape(&p.text, &p.spec, &mut p.shaped);
        p.sizes.resize(p.shaped.runs.len(), p.spec.size);
    } else {
        shape_pieces(fonts, p, parts);
    }
    p.ascent = p.spec.size * 0.8;
    p.descent = p.spec.size * 0.2;
    if parts.is_empty() && !p.shaped.runs.is_empty() {
        p.set_metrics(p.shaped.runs[0]);
    } else {
        let mut blank = Shaped::DEFAULT;
        fonts.shape(" ", &p.spec, &mut blank);
        if let Some(&run) = blank.runs.first() {
            p.set_metrics(run);
        }
    }
    if p.spacing != 0.0 {
        space_out(&mut p.shaped, p.spacing);
    }
    p.bidi = p.shaped.runs.iter().any(|run| run.level > 0);
    if p.bidi {
        find_ways(p);
    }
    for g in &p.shaped.glyphs {
        p.adv[g.cluster as usize] += g.advance;
    }
    find_words(p);
}

/// The lowest level on a line of the text is the one of its direction.
fn find_ways(p: &mut Para) {
    let text = p.text.as_bytes();
    let mut runs = p.shaped.runs.iter().peekable();
    let mut start = 0;
    loop {
        let end = line_end(text, start);
        let mut level = None;
        while let Some(run) = runs.next_if(|run| (run.start as usize) < end) {
            level = Some(level.map_or(run.level, |low: u8| low.min(run.level)));
        }
        p.ways.push(TextWay { end: end as u32, rtl: level.is_some_and(|level| level % 2 == 1) });
        if end >= text.len() {
            return;
        }
        start = end + newline_len(text, end);
    }
}

/// Where the line of the text that `from` is on ends, before its newline.
pub(crate) fn line_end(text: &[u8], from: usize) -> usize {
    (from..text.len()).find(|&at| newline_len(text, at) > 0).unwrap_or(text.len())
}

/// Has no newlines or tabs.
fn is_plain(text: &[u8]) -> bool {
    !text.iter().enumerate().any(|(i, &c)| (c < 32 || c == 0xe2) && (c == b'\t' || newline_len(text, i) > 0))
}

/// Has letters that go from right to left, or something close to them.
fn has_rtl(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c, '\u{580}'..='\u{8ff}' | '\u{fb00}'..='\u{feff}' | '\u{10000}'..='\u{10fff}' | '\u{1e000}'..='\u{1efff}')
    })
}

/// Shapes line by line and part by part, as [`Fonts::shape`] knows no newlines and one style.
fn shape_pieces(fonts: &dyn Fonts, p: &mut Para, parts: &[TextPart]) {
    let text = p.text.clone();
    let text = text.as_str();
    let mut from = 0;
    let mut part = 0;
    while from < text.len() {
        let to = line_end(text.as_bytes(), from);
        if to > from {
            let line = text[from..to].replace('\t', " ");
            // Directions depend on the whole line, so then it's shaped in every style, and each part is taken from its own
            let whole = !parts.is_empty() && has_rtl(&line);
            while part < parts.len() && parts[part].to as usize <= from {
                part += 1;
            }
            let mut i = part;
            let mut a = from;
            while a < to {
                let own = parts.get(i);
                let b = own.map_or(to, |part| to.min(part.to as usize));
                let (base, end) = if whole { (from, to) } else { (a, b) };
                let spec = own.map_or(&p.spec, |part| &part.spec);
                let mut shaped = Shaped::DEFAULT;
                fonts.shape(&line[base - from..end - from], spec, &mut shaped);
                p.shaped.missing |= shaped.missing;
                let size = spec.size;
                take_part(p, &shaped, base as u32, a as u32, b as u32, size);
                a = b;
                i += 1;
            }
        }
        from = to;
        if to < text.len() {
            from += newline_len(text.as_bytes(), to);
        }
    }
}

/// Adds what's between bytes `from` and `to` of a piece that starts at `base`.
fn take_part(p: &mut Para, piece: &Shaped, base: u32, from: u32, to: u32, size: f32) {
    let text = p.text.as_bytes();
    for r in &piece.runs {
        let start = from.max(r.start + base);
        let end = to.min(r.end + base);
        if start >= end {
            continue;
        }
        let first = p.shaped.glyphs.len() as u32;
        for g in &piece.glyphs[r.first as usize..(r.first + r.count) as usize] {
            let cluster = g.cluster + base;
            if cluster < start || cluster >= end {
                continue;
            }
            let tab = text[cluster as usize] == b'\t';
            p.shaped.glyphs.push(Glyph { cluster, advance: if tab { g.advance * 4.0 } else { g.advance }, ..*g });
        }
        p.shaped.runs.push(TextRun { first, count: p.shaped.glyphs.len() as u32 - first, start, end, ..*r });
        p.sizes.push(size);
    }
}

/// Adds `spacing` after every cluster.
pub(crate) fn space_out(s: &mut Shaped, spacing: f32) {
    for run in &s.runs {
        let glyphs = &mut s.glyphs[run.first as usize..(run.first + run.count) as usize];
        for i in 0..glyphs.len() {
            if glyphs.get(i + 1).is_none_or(|next| next.cluster != glyphs[i].cluster) {
                glyphs[i].advance += spacing;
            }
        }
    }
}

#[inline]
pub(crate) fn is_break_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200b}' | '\u{3000}' | '\u{1680}' | '\u{205f}'
    )
}

/// Characters of Chinese, Japanese and Korean, which may be broken between.
fn is_cjk(c: char) -> bool {
    matches!(
        c,
        '\u{2e80}'..='\u{2fff}'
            | '\u{3001}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7a3}'
            | '\u{f900}'..='\u{faff}'
            | '\u{ff01}'..='\u{ffef}'
            | '\u{20000}'..='\u{3ffff}'
    )
}

/// Doesn't go to the start of a line: closing brackets, punctuation, small kana.
fn no_line_start(c: char) -> bool {
    matches!(
        c,
        '!' | ')' | ',' | '.' | ':' | ';' | '?' | ']' | '}' | '%' | '"' | '\''
            | '\u{2019}' | '\u{201d}' | '\u{2025}' | '\u{2026}'
            | '\u{3001}' | '\u{3002}' | '\u{3005}' | '\u{3009}' | '\u{300b}' | '\u{300d}' | '\u{300f}' | '\u{3011}'
            | '\u{3015}' | '\u{3017}' | '\u{301c}'
            | '\u{3041}' | '\u{3043}' | '\u{3045}' | '\u{3047}' | '\u{3049}' | '\u{3063}' | '\u{3083}' | '\u{3085}'
            | '\u{3087}' | '\u{308e}' | '\u{3099}'..='\u{309e}'
            | '\u{30a1}' | '\u{30a3}' | '\u{30a5}' | '\u{30a7}' | '\u{30a9}' | '\u{30c3}' | '\u{30e3}' | '\u{30e5}'
            | '\u{30e7}' | '\u{30ee}' | '\u{30f5}' | '\u{30f6}' | '\u{30fb}'..='\u{30fe}'
            | '\u{ff01}' | '\u{ff05}' | '\u{ff09}' | '\u{ff0c}' | '\u{ff0e}' | '\u{ff1a}' | '\u{ff1b}' | '\u{ff1f}'
            | '\u{ff3d}' | '\u{ff5d}'
    )
}

/// Doesn't go to the end of a line: opening brackets.
fn no_line_end(c: char) -> bool {
    matches!(
        c,
        '(' | '['
            | '{'
            | '"'
            | '\''
            | '\u{2018}'
            | '\u{201c}'
            | '\u{3008}'
            | '\u{300a}'
            | '\u{300c}'
            | '\u{300e}'
            | '\u{3010}'
            | '\u{3014}'
            | '\u{3016}'
            | '\u{ff08}'
            | '\u{ff3b}'
            | '\u{ff5b}'
    )
}

#[inline]
fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c >= '\u{a0}'
}

/// Whether a line may end between `b` and `c`, with `a` before them. None is a space.
#[inline]
fn may_break(a: char, b: char, c: char) -> bool {
    if b.is_ascii() && c.is_ascii() && b != '-' {
        return false;
    }
    match b {
        // Not after "--" and a minus, and not in dates
        '-' | '\u{2010}' | '\u{2013}' => is_word_char(a) && is_word_char(c) && !c.is_ascii_digit(),
        '\u{2014}' => !no_line_start(c),
        _ => (is_cjk(b) || is_cjk(c)) && !no_line_start(c) && !no_line_end(b),
    }
}

/// How wide bytes `from` to `to` are.
pub(crate) fn adv_sum(adv: &[f32], from: usize, to: usize) -> f32 {
    // `sum` would start from -0.0
    adv[from..to].iter().fold(0.0, |w, more| w + more)
}

/// Splits the text into [`TextWord`]s. Every line of the text has one, also when it's empty.
fn find_words(p: &mut Para) {
    let text = p.text.clone();
    let text = text.as_str();
    let len = text.len();
    p.words.clear();
    p.hard_lines = 1;
    let mut at = 0;
    let mut start = 0;
    let mut line_w = 0.0;
    // The two characters before
    let (mut a, mut b) = ('\0', '\0');
    while at < len {
        let c = char_at(text, at);
        let brk = if c < ' ' || matches!(c, '\u{2028}' | '\u{2029}') { newline_len(text.as_bytes(), at) } else { 0 };
        if brk > 0 {
            // A line that ends with a space has its last word already
            if start < at || !p.at_line_end(at) {
                line_w += p.push_word(start, at, at);
            }
            p.end_line(line_w);
            at += brk;
            start = at;
            line_w = 0.0;
            p.hard_lines += 1;
            (a, b) = ('\0', '\0');
            continue;
        }
        if is_break_space(c) {
            let end = at;
            while at < len && is_break_space(char_at(text, at)) {
                at = after_char(text, at);
            }
            line_w += p.push_word(start, end, at);
            start = at;
            (a, b) = ('\0', '\0');
            continue;
        }
        if at > start && may_break(a, b, c) {
            line_w += p.push_word(start, at, at);
            start = at;
        }
        (a, b) = (b, c);
        at = after_char(text, at);
    }
    if start < len || !p.at_line_end(len) {
        line_w += p.push_word(start, len, len);
    }
    p.end_line(line_w);
}

/// Breaks the text into lines and places them.
pub(crate) fn wrap_para(fonts: &dyn Fonts, p: &mut Para, fit: ParaFit) {
    let text = p.text.clone();
    let text = text.as_str();
    p.fit = fit;
    p.cut = false;
    p.lines.clear();
    let limit = if fit.nowrap { f32::INFINITY } else { fit.w + WRAP_SLACK };
    let most = if fit.lines == 0 { usize::MAX } else { fit.lines as usize };
    let mut cut = false;
    let mut start = p.words[0].start;
    let mut w = 0.0;
    let mut gap = 0.0;
    let mut empty = true;
    for i in 0..p.words.len() {
        if p.lines.len() == most {
            cut = true;
            break;
        }
        let word = p.words[i];
        if !empty && w + gap + word.w > limit {
            let before = p.words[i - 1];
            p.push_line(start, before.end, before.next, w);
            start = word.start;
            w = 0.0;
            gap = 0.0;
            empty = true;
        }
        if empty && word.w > limit {
            // Doesn't fit on a line of its own
            let mut at = word.start;
            while at < word.end {
                let next = after_char(text, at as usize);
                let more = adv_sum(&p.adv, at as usize, next);
                if at > start && w + more > limit {
                    p.push_line(start, at, at, w);
                    start = at;
                    w = 0.0;
                }
                w += more;
                at = next as u32;
            }
        } else {
            w += gap + word.w;
        }
        gap = word.gap;
        empty = false;
        if word.hard {
            // Spaces stay when nothing pushed them off the line
            p.push_line(start, word.next, word.next, (w + gap).min(limit.max(w)));
            if let Some(next) = p.words.get(i + 1) {
                start = next.start;
            }
            w = 0.0;
            gap = 0.0;
            empty = true;
        }
    }
    if p.lines.len() > most {
        cut = true;
    }
    p.lines.truncate(most);
    if fit.lines > 0 {
        for i in 0..p.lines.len() {
            let last = cut && i + 1 == p.lines.len();
            if last || (fit.nowrap && p.lines[i].w > fit.w + WRAP_SLACK) {
                end_with_dots(fonts, p, i);
            }
        }
    }
    p.place_lines();
}

/// Puts as much of the text as fits before an ellipsis on line `i`.
fn end_with_dots(fonts: &dyn Fonts, p: &mut Para, i: usize) {
    if p.dots.glyphs.is_empty() {
        fonts.shape("…", &p.spec, &mut p.dots);
        if p.spacing != 0.0 {
            space_out(&mut p.dots, p.spacing);
        }
    }
    let dots_w = p.dots.glyphs.iter().fold(0.0, |w, g| w + g.advance);
    let text = p.text.as_str();
    let line = &mut p.lines[i];
    let start = line.start as usize;
    let mut at = start;
    let mut w = 0.0;
    while at < text.len() && newline_len(text.as_bytes(), at) == 0 {
        let next = after_char(text, at);
        let more = adv_sum(&p.adv, at, next);
        if w + more + dots_w > p.fit.w + WRAP_SLACK {
            break;
        }
        w += more;
        at = next;
    }
    // No space before the dots
    while at > start {
        let before = prev_grapheme(text, at);
        if !is_break_space(char_at(text, before)) {
            break;
        }
        w -= adv_sum(&p.adv, before, at);
        at = before;
    }
    line.end = at as u32;
    line.tail = at as u32;
    line.w = w + dots_w;
    line.dots = true;
    p.cut = true;
}

impl Para {
    fn set_metrics(&mut self, run: TextRun) {
        self.ascent = run.ascent;
        self.descent = run.descent;
        self.line_gap = run.line_gap;
    }

    /// The last word ends at `at`, on the line `at` is on.
    fn at_line_end(&self, at: usize) -> bool {
        self.words.last().is_some_and(|word| !word.hard && word.next as usize == at)
    }

    /// Returns how wide it is with the spaces after it.
    fn push_word(&mut self, start: usize, end: usize, next: usize) -> f32 {
        let w = adv_sum(&self.adv, start, end);
        let gap = adv_sum(&self.adv, end, next);
        self.words.push(TextWord { start: start as u32, end: end as u32, next: next as u32, w, gap, hard: false });
        self.word_w = self.word_w.max(w);
        w + gap
    }

    fn end_line(&mut self, w: f32) {
        if let Some(word) = self.words.last_mut() {
            word.hard = true;
        }
        self.natural_w = self.natural_w.max(w);
    }

    fn push_line(&mut self, start: u32, end: u32, tail: u32, w: f32) {
        self.lines.push(ParaLine { start, end, y: 0.0, base: 0.0, h: 0.0, x: 0.0, w, tail, dots: false, rtl: false });
    }

    /// Fills in where lines go, and the size of all of them.
    fn place_lines(&mut self) {
        let runs = &self.shaped.runs;
        let mut y = 0.0;
        let mut widest: f32 = 0.0;
        let mut run = 0;
        let mut way = 0;
        for line in &mut self.lines {
            let mut ascent = self.ascent;
            let mut descent = self.descent;
            let mut line_gap = self.line_gap;
            let mut size = self.spec.size;
            if runs.len() > 1 {
                // Runs can come from different fonts
                while run < runs.len() && runs[run].end <= line.start {
                    run += 1;
                }
                for (r, own) in runs[run..].iter().zip(&self.sizes[run..]).take_while(|(r, _)| r.start < line.end) {
                    ascent = ascent.max(r.ascent);
                    descent = descent.max(r.descent);
                    line_gap = line_gap.max(r.line_gap);
                    size = size.max(*own);
                }
            }
            if self.bidi {
                while self.ways[way].end < line.start {
                    way += 1;
                }
                line.rtl = self.ways[way].rtl;
            }
            let h = or_else(self.line_height * size, ascent + descent + line_gap);
            let free = if self.fit.w == f32::INFINITY { 0.0 } else { (self.fit.w - line.w).max(0.0) };
            line.x = match self.fit.align {
                Align::Center => free * 0.5,
                Align::End => free,
                // Text from right to left starts at the right
                _ if line.rtl => free,
                _ => 0.0,
            };
            line.y = y;
            line.h = h;
            line.base = y + (h - ascent - descent) * 0.5 + ascent;
            y += h;
            widest = widest.max(line.w);
        }
        self.w = widest;
        self.h = y;
    }
}
