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
    // From what's before it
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
        pub(crate) text: String = String::new(),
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
        if !self.parts.is_empty() && self.text == text {
            return false;
        }
        let (old, new) = (self.text.as_bytes(), text.as_bytes());
        let start = common_prefix_len(old, new);
        let same = common_suffix_len(&old[start..], &new[start..]);
        let old_len = old.len();
        let old_end = old_len - same;

        // Parts `first` to `last` are looked at again. A newline can have three bytes, or change with what's next to it.
        let count = self.parts.len();
        let mut first = self.part_at_byte(start);
        while first > 0 && self.parts[first].from >= start {
            first -= 1;
        }
        let mut last = (first + 1).min(count);
        if count > 0 {
            last = last.max(self.part_at_byte(old_end));
        }
        while last < count && self.parts[last].from < old_end + 3 {
            last += 1;
        }

        let from = if count == 0 { 0 } else { self.parts[first].from };
        let until = self.parts.get(last).map_or(text.len() + 1, |p| p.from + text.len() - old_len);
        let mut made = split_lines(text, from, until);
        for (i, part) in made.iter_mut().enumerate() {
            // Most likely about as high as what was there
            if first + i < last {
                let was = self.parts[first + i];
                *part = AreaPart { lines: was.lines, h: was.h, natural: was.natural, ..*part };
            } else {
                self.guess(part);
            }
        }
        for p in &mut self.parts[last..] {
            p.from = p.from + text.len() - old_len;
            p.to = p.to + text.len() - old_len;
        }
        for s in &mut self.shown {
            if s.part >= last {
                s.part = s.part + made.len() - (last - first);
            }
        }
        self.parts.splice(first..last, made);
        self.text.clear();
        self.text.push_str(text);
        self.add_up();
        true
    }

    /// How wide a byte is, on average.
    fn byte_w(&self) -> f32 {
        if self.seen_len > 0 { self.seen_w / self.seen_len as f32 } else { self.line_h * 0.4 }
    }

    /// Guesses the height of a part.
    fn guess(&self, p: &mut AreaPart) {
        let w = or_else(p.natural, (p.to - p.from) as f32 * self.byte_w());
        p.lines = if self.w > 0.0 { ((w / self.w - 0.001).ceil() as usize).max(1) } else { 1 };
        p.h = p.lines as f32 * self.line_h;
    }

    /// Guesses again when there's something new to go by. `line_h` counts until a line was seen.
    pub(crate) fn fit(&mut self, w: f32, line_h: f32) {
        if self.line_h <= 0.0 {
            self.line_h = line_h;
        }
        let known = self.seen_len > 0;
        if w == self.w && self.line_h == self.guess_h && known == self.guess_known {
            return;
        }
        self.w = w;
        self.guess_h = self.line_h;
        self.guess_known = known;
        for i in 0..self.parts.len() {
            let mut p = self.parts[i];
            if p.para == NIL {
                self.guess(&mut p);
                self.parts[i] = p;
            }
        }
        self.add_up();
    }

    /// Takes over what the last layout made of the parts that were declared.
    pub(crate) fn learn(&mut self, ui: &Ui) {
        let mut changed = false;
        for s in &self.shown {
            let Some(p) = self.parts.get_mut(s.part) else { continue };
            let para = ui.para_seen(s.id, &self.text[p.from..p.to]);
            if para == NIL {
                continue;
            }
            let l = &ui.texts.paras[para as usize];
            if !is_set(p.natural) {
                self.seen_w += l.natural_w;
                self.seen_len += p.to - p.from;
            }
            self.line_h = l.lines[0].h;
            changed |= p.h != l.h || p.lines != l.lines.len();
            p.para = para;
            p.h = l.h;
            p.lines = l.lines.len();
            p.natural = l.natural_w;
        }
        if changed {
            self.add_up();
        }
    }

    fn add_up(&mut self) {
        let mut y = 0.0;
        let mut line = 0;
        for p in &mut self.parts {
            p.y = y as f32;
            p.first = line;
            y += f64::from(p.h);
            line += p.lines;
        }
    }

    pub(crate) fn height(&self) -> f32 {
        self.parts.last().map_or(0.0, |p| p.y + p.h)
    }

    /// The part that byte `at` is in, or whose newline it's at.
    pub(crate) fn part_at_byte(&self, at: usize) -> usize {
        self.last_part(|p| p.from <= at)
    }

    /// The part at a height, the first or last when it's outside.
    pub(crate) fn part_at(&self, y: f32) -> usize {
        self.last_part(|p| p.y <= y)
    }

    fn part_of_line(&self, line: usize) -> usize {
        self.last_part(|p| p.first <= line)
    }

    /// The last part for which something holds that's true up to some part, or the first.
    #[inline]
    fn last_part(&self, holds: impl FnMut(&AreaPart) -> bool) -> usize {
        self.parts.partition_point(holds).saturating_sub(1)
    }
}

/// Compared at once, which is a lot faster than byte by byte.
const BLOCK: usize = 32;

/// How many bytes at the start are the same.
fn common_prefix_len(a: &[u8], b: &[u8]) -> usize {
    let blocks = a.as_chunks::<BLOCK>().0.iter().zip(b.as_chunks().0).take_while(|(a, b)| a == b).count() * BLOCK;
    blocks + a[blocks..].iter().zip(&b[blocks..]).take_while(|(a, b)| a == b).count()
}

/// How many bytes at the end are the same.
fn common_suffix_len(a: &[u8], b: &[u8]) -> usize {
    let blocks = a.rchunks_exact(BLOCK).zip(b.rchunks_exact(BLOCK)).take_while(|(a, b)| a == b).count() * BLOCK;
    let (a, b) = (&a[..a.len() - blocks], &b[..b.len() - blocks]);
    blocks + a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a == b).count()
}

/// Lines from byte `from` on, up to the one that starts at `until`.
fn split_lines(text: &str, from: usize, until: usize) -> Vec<AreaPart> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut at = from;
    loop {
        let end = line_end(b, at);
        out.push(AreaPart::new(at, end));
        if end >= b.len() {
            return out;
        }
        at = end + newline_len(b, end);
        if at >= until {
            return out;
        }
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
        let p = &self.area.parts[self.area.part_at(y)];
        if let Some(para) = self.para(p) {
            return p.first + para.line_at(y - p.y);
        }
        let nth = if self.area.line_h > 0.0 { ((y - p.y).max(0.0) / self.area.line_h) as usize } else { 0 };
        p.first + nth.min(p.lines - 1)
    }

    /// The part that has a line, and which of its lines that is.
    fn find(&self, line: usize) -> (&AreaPart, usize) {
        let p = &self.area.parts[self.area.part_of_line(line)];
        (p, line - p.first)
    }

    /// The lines of a part, if it was laid out.
    fn para(&self, p: &AreaPart) -> Option<&Para> {
        (p.para != NIL).then(|| &self.texts.paras[p.para as usize])
    }

    /// Where a line of a part that wasn't laid out may start.
    fn guess_start(&self, p: &AreaPart, nth: usize) -> usize {
        if nth >= p.lines {
            return p.to;
        }
        self.area.text.floor_char_boundary(p.from + (p.to - p.from) * nth / p.lines).max(p.from)
    }
}

impl EditLines for AreaLines {
    fn total(&self) -> usize {
        self.area.parts.last().map_or(1, |p| p.first + p.lines)
    }

    fn bytes(&self, line: usize) -> EditRange {
        let (p, nth) = self.find(line);
        match self.para(p) {
            Some(para) => {
                let r = para.bytes(nth);
                EditRange { from: r.from + p.from, to: r.to + p.from }
            }
            None => EditRange { from: self.guess_start(p, nth), to: self.guess_start(p, nth + 1) },
        }
    }

    fn x_at(&self, line: usize, at: usize) -> f32 {
        let (p, nth) = self.find(line);
        match self.para(p) {
            Some(para) => para.x_at(nth, at.saturating_sub(p.from)),
            None => at.saturating_sub(self.guess_start(p, nth)) as f32 * self.area.byte_w(),
        }
    }

    fn at_x(&self, line: usize, x: f32) -> usize {
        let (p, nth) = self.find(line);
        if let Some(para) = self.para(p) {
            return p.from + para.at_x(nth, x);
        }
        let w = self.area.byte_w();
        let along = if w > 0.0 { (x.max(0.0) / w) as usize } else { 0 };
        (self.guess_start(p, nth) + along).min(self.guess_start(p, nth + 1))
    }

    fn under(&self, line: usize, x: f32) -> Option<usize> {
        let (p, nth) = self.find(line);
        Some(p.from + self.para(p)?.under(nth, x)?)
    }
}

#[cfg(test)]
mod tests;
