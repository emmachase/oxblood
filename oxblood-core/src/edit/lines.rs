//! Where the lines of a laid out text are, for [`Editor`].

use crate::*;

impl EditLines for Para {
    fn total(&self) -> usize {
        self.lines.len()
    }

    fn bytes(&self, line: usize) -> EditRange {
        let l = &self.lines[line];
        EditRange { from: l.start as usize, to: l.end as usize }
    }

    fn x_at(&self, line: usize, at: usize) -> f32 {
        let mut spot = TextSpot::new(at as u32);
        // The end of this line can be the start of the next
        if self.line_of(spot) != line {
            spot.upstream = true;
        }
        self.caret(spot).x
    }

    fn at_x(&self, line: usize, x: f32) -> usize {
        let l = &self.lines[line];
        let at = self.hit_line(line, x).at;
        // After the spaces it was wrapped at, the caret would be on the next line
        let wrapped = self.lines.get(line + 1).is_some_and(|next| next.start == l.tail);
        if wrapped && at == l.tail { l.end as usize } else { at as usize }
    }

    fn under(&self, line: usize, x: f32) -> Option<usize> {
        self.char_under(line, x)
    }
}

impl Para {
    /// [`Para::rects`] for a text whose newline isn't in it: `past` when that is selected too.
    pub(crate) fn selected_rects(&self, s: EditRange, past: bool) -> Vec<Rect> {
        let mut out = Vec::new();
        self.rects(s.from as u32, s.to as u32, &mut out);
        if past && let Some(l) = self.lines.last() {
            let w = l.h * 0.25;
            out.push(rect(if l.rtl { l.x - w } else { l.x + l.w }, l.y, w, l.h));
        }
        out
    }
}
