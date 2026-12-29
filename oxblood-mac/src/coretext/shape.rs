//! From text to runs of glyphs.

use std::ptr::null;

use oxblood_core::{Shaped, TextRun, TextSpec};

use super::{
    FontsError,
    api::{
        ALL, CFAttributedStringCreate, CFDictionaryGetValue, CTLineCreateWithAttributedString, CTLineGetGlyphRuns,
        CTRunGetAdvances, CTRunGetAttributes, CTRunGetGlyphCount, CTRunGetGlyphs, CTRunGetPositions, CTRunGetStatus,
        CTRunGetStringIndices, CTRunGetStringRange, items, kCTFontAttributeName, make_string_of_units, ref_of,
    },
    choose::real_size,
    engine::Engine,
    line::{Piece, give_runs},
};
use crate::geometry::Pair;
use crate::objc::Cf;

/// `kCTRunStatusRightToLeft`
const RUN_RTL: u32 = 1;

impl Engine {
    pub fn shape(&mut self, text: &str, spec: &TextSpec, out: &mut Shaped) -> Result<(), FontsError> {
        let at = self.choose(spec)?;
        out.missing = self.choices[at].missing;
        let size = real_size(spec.size) as f32;
        if text.is_empty() {
            let font = self.choices[at].font.as_ptr();
            // SAFETY: it's a font, which `choices` keeps
            let font = unsafe { self.face_number(font) }?;
            out.runs.push(TextRun::new(font, 0, 0, 0, 0, 0.0, 0.0, 0.0));
        } else {
            self.units.load(text);
            let choice = &self.choices[at];
            let attributes = if self.units.rtl { &choice.rtl } else { &choice.plain };
            let string = make_string_of_units(&self.units.text);
            // SAFETY: the types are those the functions want, and both objects are ours
            let line = unsafe {
                let attributed = CFAttributedStringCreate(null(), string.as_ptr(), attributes.as_ptr());
                CTLineCreateWithAttributedString(ref_of(&attributed))
            };
            self.read_line(&line.ok_or_else(|| FontsError::new("CTLineCreateWithAttributedString"))?)?;
            give_runs(&self.line, &self.units, text.len(), out);
        }
        for r in &mut out.runs {
            let f = &self.faces[r.font as usize];
            r.ascent = f.ascent * size;
            r.descent = f.descent * size;
            r.line_gap = f.line_gap * size;
        }
        Ok(())
    }

    /// `line` has to be a CTLine.
    fn read_line(&mut self, line: &Cf) -> Result<(), FontsError> {
        self.line.clear();
        // SAFETY: a line has an array of runs that lives as long as it, the attributes of each have a font, and every list
        // has room for as many glyphs as the run has
        unsafe {
            for run in items(CTLineGetGlyphRuns(line.as_ptr())) {
                let font = self.face_number(CFDictionaryGetValue(CTRunGetAttributes(run), kCTFontAttributeName))?;
                let first = self.line.ids.len();
                let count = CTRunGetGlyphCount(run) as usize;
                let lists = &mut self.line;
                lists.ids.resize(first + count, 0);
                CTRunGetGlyphs(run, ALL, lists.ids[first..].as_mut_ptr());
                lists.places.resize(first + count, Pair::default());
                CTRunGetPositions(run, ALL, lists.places[first..].as_mut_ptr());
                lists.advances.resize(first + count, Pair::default());
                CTRunGetAdvances(run, ALL, lists.advances[first..].as_mut_ptr());
                lists.units.resize(first + count, 0);
                CTRunGetStringIndices(run, ALL, lists.units[first..].as_mut_ptr());
                let start = CTRunGetStringRange(run).at as usize;
                let rtl = CTRunGetStatus(run) & RUN_RTL != 0;
                lists.pieces.push(Piece { font, first, count, start, rtl });
            }
        }
        Ok(())
    }
}
