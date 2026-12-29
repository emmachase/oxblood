//! Where things are in a wrapped text, for painting and editing. All positions are from the text's top left, which is
//! the node's top left plus its padding.

use crate::*;

/// A glyph with its origin on the baseline.
#[derive(Clone, Copy, Debug)]
pub struct PlacedGlyph {
    /// For [`Fonts::raster`]
    pub font: u32,
    pub id: u32,
    /// In points
    pub size: f32,
    pub x: f32,
    pub y: f32,
    pub advance: f32,
    /// The byte its cluster starts at
    pub cluster: u32,
}

/// Where a caret is drawn.
#[derive(Clone, Copy, Debug)]
pub struct CaretPos {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub line: u32,
}

/// A place between two characters. Where a line was broken without a space, one offset is both the end of a line and
/// the start of the next: `upstream` means the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSpot {
    pub at: u32,
    pub upstream: bool,
}

impl TextSpot {
    pub fn new(at: u32) -> Self {
        Self { at, upstream: false }
    }
}

/// A grapheme on its line.
#[derive(Clone, Copy, Debug)]
struct TextCell {
    from: u32,
    to: u32,
    x: f32,
    w: f32,
    rtl: bool,
}

impl TextCell {
    /// Takes in a cluster that belongs to the same grapheme.
    fn grow(&mut self, b: TextCell) {
        let right = (self.x + self.w).max(b.x + b.w);
        self.x = self.x.min(b.x);
        self.w = right - self.x;
    }
}

/// The part of a run that's on a line. Its glyphs are the wrong way around when `flip`.
#[derive(Clone, Copy, Debug)]
struct LinePart {
    run: usize,
    first: u32,
    last: u32,
    to: u32,
    level: u8,
    flip: bool,
}

impl LinePart {
    /// Its glyph number `i` from the left.
    fn glyph(self, i: u32) -> usize {
        (if self.flip { self.last - 1 - i } else { self.first + i }) as usize
    }
}

/// How glyphs are placed. Without a `cluster` they keep their own.
#[derive(Clone, Copy, Debug)]
struct GlyphLook {
    font: u32,
    size: f32,
    cluster: Option<u32>,
}

/// The first glyph of `run` whose cluster is at `byte` or after it, going the way the text reads.
fn glyph_from(s: &Shaped, run: &TextRun, byte: u32) -> u32 {
    let glyphs = &s.glyphs[run.first as usize..(run.first + run.count) as usize];
    if run.level % 2 == 1 {
        run.count - glyphs.partition_point(|g| g.cluster >= byte) as u32
    } else {
        glyphs.partition_point(|g| g.cluster < byte) as u32
    }
}

/// From the order of the text to the one from left to right.
fn put_in_order(parts: &mut [LinePart]) {
    let top = parts.iter().map(|part| part.level).max().unwrap_or(0);
    let Some(low_odd) = parts.iter().map(|part| part.level).filter(|level| level % 2 == 1).min() else { return };
    for level in (low_odd..=top).rev() {
        for same in parts.chunk_by_mut(|a, b| (a.level >= level) == (b.level >= level)) {
            if same[0].level >= level {
                same.reverse();
            }
        }
    }
}

/// Places glyphs from `x` on, and returns where the next one goes.
fn place_glyphs(glyphs: &[Glyph], look: GlyphLook, x: f32, y: f32, out: &mut Vec<PlacedGlyph>) -> f32 {
    let mut pen = x;
    out.extend(glyphs.iter().map(|g| {
        let placed = PlacedGlyph {
            font: look.font,
            id: g.id,
            size: look.size,
            x: pen + g.dx,
            y: y + g.dy,
            advance: g.advance,
            cluster: look.cluster.unwrap_or(g.cluster),
        };
        pen += g.advance;
        placed
    }));
    pen
}

impl Para {
    /// The runs of a line from left to right, by rules L1 and L2 of UAX #9.
    fn line_parts(&self, line: ParaLine) -> Vec<LinePart> {
        let mut parts = Vec::new();
        // Spaces at the end go the way of the paragraph
        let mut end = line.end;
        while self.bidi && end > line.start {
            let before = prev_grapheme(&self.text, end as usize);
            if !is_break_space(char_at(&self.text, before)) {
                break;
            }
            end = before as u32;
        }
        self.add_parts(line.start, end, None, &mut parts);
        self.add_parts(end, line.end, Some(line.rtl.into()), &mut parts);
        if self.bidi {
            put_in_order(&mut parts);
        }
        parts
    }

    /// The runs between two bytes, at a level of their own or at `level`.
    fn add_parts(&self, from: u32, to: u32, level: Option<u8>, parts: &mut Vec<LinePart>) {
        if from >= to {
            return;
        }
        let runs = &self.shaped.runs;
        // The runs before the line, without looking at all of them
        let before = runs.partition_point(|run| run.end <= from);
        for (r, run) in runs.iter().enumerate().skip(before).take_while(|(_, run)| run.start < to) {
            let a = glyph_from(&self.shaped, run, from);
            let b = glyph_from(&self.shaped, run, to);
            let rtl = run.level % 2 == 1;
            let level = level.unwrap_or(run.level);
            parts.push(LinePart {
                run: r,
                first: if rtl { run.first + run.count - b } else { run.first + a },
                last: if rtl { run.first + run.count - a } else { run.first + b },
                to: run.end.min(to),
                level,
                flip: level % 2 != run.level % 2,
            });
        }
    }

    /// Adds the glyphs of a line to `out` from left to right.
    pub fn glyphs(&self, line: usize, out: &mut Vec<PlacedGlyph>) {
        let l = self.lines[line];
        let mut x = l.x;
        if l.dots && l.rtl {
            x = self.place_dots(l, x, out);
        }
        let mut place = |run: usize, first: u32, last: u32| {
            let look = GlyphLook { font: self.shaped.runs[run].font, size: self.sizes[run], cluster: None };
            x = place_glyphs(&self.shaped.glyphs[first as usize..last as usize], look, x, l.base, out);
        };
        if let [run] = self.shaped.runs.as_slice()
            && !self.bidi
        {
            let a = glyph_from(&self.shaped, run, l.start);
            let b = glyph_from(&self.shaped, run, l.end);
            place(0, run.first + a, run.first + b);
        } else {
            for part in self.line_parts(l) {
                place(part.run, part.first, part.last);
            }
        }
        if l.dots && !l.rtl {
            self.place_dots(l, x, out);
        }
    }

    /// The ellipsis belongs to the character that comes after what's shown.
    fn place_dots(&self, line: ParaLine, x: f32, out: &mut Vec<PlacedGlyph>) -> f32 {
        let Some(run) = self.dots.runs.first() else { return x };
        let look = GlyphLook { font: run.font, size: self.spec.size, cluster: Some(line.end) };
        place_glyphs(&self.dots.glyphs, look, x, line.base, out)
    }

    /// The graphemes of a line in the order of the text, with the spaces it was broken at.
    fn cells(&self, line: usize) -> Vec<TextCell> {
        let text = self.text.as_str();
        let glyphs = &self.shaped.glyphs;
        let l = self.lines[line];
        // Clusters from left to right, then sorted
        let mut clusters: Vec<TextCell> = Vec::new();
        let mut x = l.x;
        if l.dots && l.rtl {
            for g in &self.dots.glyphs {
                x += g.advance;
            }
        }
        for part in self.line_parts(l) {
            let rtl = part.level % 2 == 1;
            let count = part.last - part.first;
            let mut right_of = part.to;
            let mut i = 0;
            while i < count {
                let from = glyphs[part.glyph(i)].cluster;
                let mut w = 0.0;
                while i < count && glyphs[part.glyph(i)].cluster == from {
                    w += glyphs[part.glyph(i)].advance;
                    i += 1;
                }
                let to = if rtl {
                    right_of
                } else if i < count {
                    glyphs[part.glyph(i)].cluster
                } else {
                    part.to
                };
                clusters.push(TextCell { from, to, x, w, rtl });
                right_of = from;
                x += w;
            }
        }
        if self.bidi {
            clusters.sort_by_key(|c| c.from);
        }

        let mut cells: Vec<TextCell> = Vec::with_capacity(clusters.len());
        let mut next = l.start as usize;
        for c in clusters {
            // The graphemes that start in this cluster share its width
            let mut at = next;
            let mut count = 0;
            while next < c.to as usize {
                next = next_grapheme(text, next);
                count += 1;
            }
            if count == 0 {
                if let Some(cell) = cells.last_mut() {
                    cell.grow(c);
                }
                continue;
            }
            let w = c.w / count as f32;
            for i in 0..count {
                let to = next_grapheme(text, at);
                let nth = if c.rtl { count - 1 - i } else { i };
                cells.push(TextCell { from: at as u32, to: to as u32, x: c.x + w * nth as f32, w, rtl: c.rtl });
                at = to;
            }
        }
        // The spaces are outside of the line
        let mut at = l.end as usize;
        let mut edge = if l.rtl { l.x } else { l.x + l.w };
        while at < l.tail as usize {
            let to = after_char(text, at);
            let w = adv_sum(&self.adv, at, to);
            if l.rtl {
                edge -= w;
            }
            cells.push(TextCell { from: at as u32, to: to as u32, x: edge, w, rtl: l.rtl });
            if !l.rtl {
                edge += w;
            }
            at = to;
        }
        cells
    }

    /// The line `spot` is on.
    pub fn line_of(&self, spot: TextSpot) -> usize {
        let line = self.lines.partition_point(|l| l.start <= spot.at).saturating_sub(1);
        if spot.upstream && line > 0 && self.lines[line].start == spot.at && self.lines[line - 1].tail == spot.at {
            line - 1
        } else {
            line
        }
    }

    /// Where the caret is at `spot`. Inside a grapheme it's before it, inside cut off text at the end.
    pub fn caret(&self, spot: TextSpot) -> CaretPos {
        let line = self.line_of(spot);
        let l = self.lines[line];
        let cells = self.cells(line);
        let x = if let Some(c) = cells.iter().find(|c| spot.at < c.to) {
            if c.rtl { c.x + c.w } else { c.x }
        } else if let Some(c) = cells.last() {
            if c.rtl { c.x } else { c.x + c.w }
        } else {
            l.x
        };
        CaretPos { x, y: l.y, h: l.h, line: line as u32 }
    }

    /// The line at height `y`, the first or last when it's outside.
    pub fn line_at(&self, y: f32) -> usize {
        self.lines.partition_point(|l| l.y <= y).saturating_sub(1)
    }

    /// The place between characters that's nearest to a point.
    pub fn hit(&self, at: Vec2) -> TextSpot {
        self.hit_line(self.line_at(at.y), at.x)
    }

    /// The same on a certain line, to move a caret up and down.
    pub fn hit_line(&self, line: usize, x: f32) -> TextSpot {
        let mut best = TextSpot::new(self.lines[line].start);
        let mut far = f32::INFINITY;
        for c in self.cells(line) {
            let left = (x - c.x).abs();
            let right = (x - c.x - c.w).abs();
            let near = left.min(right);
            // The same edge belongs to two graphemes, the first one is as good
            if near < far {
                far = near;
                best.at = if (left <= right) != c.rtl { c.from } else { c.to };
            }
        }
        best.upstream = self.lines.get(line + 1).is_some_and(|next| next.start == best.at);
        best
    }

    /// Where the character at `x` in a line starts.
    pub(crate) fn char_under(&self, line: usize, x: f32) -> Option<usize> {
        self.cells(line).iter().find(|c| x >= c.x && x < c.x + c.w).map(|c| c.from as usize)
    }

    /// Adds rectangles as high as their lines that cover bytes `from` to `to`, for a selection. A newline is a narrow one,
    /// also after the last line when `to` is past the end.
    pub fn rects(&self, from: u32, to: u32, out: &mut Vec<Rect>) {
        if from >= to {
            return;
        }
        for i in self.line_of(TextSpot::new(from))..self.lines.len() {
            let l = self.lines[i];
            if l.start >= to {
                break;
            }
            let first = out.len();
            let mut cells = self.cells(i);
            if self.bidi {
                cells.sort_by(|a, b| a.x.total_cmp(&b.x));
            }
            for c in cells.iter().filter(|c| c.from < to && c.to > from) {
                match out[first..].last_mut() {
                    Some(last) if (last.right() - c.x).abs() < 0.01 => last.w = c.x + c.w - last.x,
                    _ => out.push(rect(c.x, l.y, c.w, l.h)),
                }
            }
            let newline = match self.lines.get(i + 1) {
                Some(next) => next.start > l.tail,
                None => to as usize > self.text.len(),
            };
            if newline && from <= l.tail && to > l.tail {
                let w = l.h * 0.25;
                match out[first..].last_mut() {
                    Some(last) if !l.rtl => last.w += w,
                    _ if l.rtl => out.push(rect(l.x - w, l.y, w, l.h)),
                    _ => out.push(rect(cells.last().map_or(l.x, |c| c.x + c.w), l.y, w, l.h)),
                }
            }
        }
    }
}
