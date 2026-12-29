//! From text to runs of glyphs.

use std::borrow::Cow;

use oxblood_core::{Glyph, Shaped, TextRun, TextSpec, next_grapheme};

use super::{
    FontsError,
    api::{HB_LEFT_TO_RIGHT, HB_RIGHT_TO_LEFT, HbFeature, list},
    bidi::{Bidi, fixed_class, levels},
    choose::{settings, tag_of},
    engine::{Engine, Face},
};

/// One character on its way to a run.
#[derive(Clone, Copy)]
struct Letter {
    byte: u32,
    c: u32,
    level: u8,
    script: u32,
    font: u32,
}

/// What all runs of a text have in common.
struct Line<'a> {
    text: &'a [u8],
    size: f32,
    features: &'a [HbFeature],
}

impl Engine {
    pub fn shape(&mut self, text: &str, spec: &TextSpec, out: &mut Shaped) -> Result<(), FontsError> {
        let choice = self.choose(spec)?;
        out.missing = self.choices[choice].missing;
        let base = self.candidate_face(choice, 0, spec)?;
        if text.is_empty() {
            out.runs.push(empty_run(&self.faces[base as usize], base, spec.size));
            return Ok(());
        }
        // Control characters are spaces, a tab too
        let bytes = if text.bytes().any(|b| b.is_ascii_control()) {
            Cow::Owned(text.bytes().map(|b| if b.is_ascii_control() { b' ' } else { b }).collect())
        } else {
            Cow::Borrowed(text.as_bytes())
        };
        // Axes are among them too, which HarfBuzz doesn't mind
        let features: Vec<HbFeature> = settings(&spec.features)
            .map(|s| HbFeature { tag: s.tag, value: s.value as u32, start: 0, end: u32::MAX })
            .collect();
        let line = Line { text: &bytes, size: spec.size, features: &features };
        if self.choices[choice].ascii && text.is_ascii() {
            let first = Letter { byte: 0, c: 0, level: 0, script: 0, font: base };
            self.shape_run(&line, first, text.len() as u32, out);
            return Ok(());
        }
        let mut letters: Vec<Letter> = text
            .char_indices()
            .map(|(at, c)| {
                let c = if c.is_ascii_control() { ' ' } else { c };
                Letter { byte: at as u32, c: c.into(), level: 0, script: 0, font: 0 }
            })
            .collect();
        self.find_scripts(&mut letters);
        self.find_levels(&mut letters);
        self.find_fonts(choice, text, spec, &mut letters)?;
        let mut start = 0;
        let alike = |a: &Letter, b: &Letter| a.level == b.level && a.font == b.font && a.script == b.script;
        for run in letters.chunk_by(alike) {
            start += run.len();
            let end = letters.get(start).map_or(text.len() as u32, |next| next.byte);
            self.shape_run(&line, run[0], end, out);
        }
        Ok(())
    }

    fn script_of(&self, c: u32) -> u32 {
        // SAFETY: HarfBuzz's own functions exist as long as it's loaded, and any number will do for a character
        unsafe { (self.hb.script)(self.unicode, c) }
    }

    /// Punctuation, spaces and marks belong to the script before them, at the start to the one after.
    fn find_scripts(&self, letters: &mut [Letter]) {
        let common = tag_of(*b"Zyyy");
        let (inherited, unknown) = (tag_of(*b"Zinh"), tag_of(*b"Zzzz"));
        let mut before = common;
        for i in 0..letters.len() {
            let s = self.script_of(letters[i].c);
            if s != common && s != inherited && s != unknown {
                if before == common {
                    for l in &mut letters[..i] {
                        l.script = s;
                    }
                }
                before = s;
            }
            letters[i].script = before;
        }
    }

    fn find_levels(&self, letters: &mut [Letter]) {
        let classes: Vec<Bidi> = letters.iter().map(|l| self.class_of(l.c)).collect();
        if !classes.iter().any(|c| matches!(c, Bidi::R | Bidi::AL | Bidi::AN)) {
            return;
        }
        let text: Vec<u32> = letters.iter().map(|l| l.c).collect();
        for (l, level) in letters.iter_mut().zip(levels(&text, &classes)) {
            l.level = level;
        }
    }

    fn class_of(&self, c: u32) -> Bidi {
        if let Some(class) = fixed_class(c) {
            return class;
        }
        // SAFETY: HarfBuzz's own functions exist as long as it's loaded, and any number will do for a character
        match unsafe { (self.hb.category)(self.unicode, c) } {
            // Marks that take no room
            11 | 12 => return Bidi::NSM,
            // Punctuation and symbols
            15..=29 => return Bidi::ON,
            _ => {}
        }
        // SAFETY: takes any number
        if unsafe { (self.hb.script_direction)(self.script_of(c)) } != HB_RIGHT_TO_LEFT {
            return Bidi::L;
        }
        // Arabic, Syriac, Thaana
        if matches!(c, 0x600..0x7c0 | 0x860..0x900 | 0xfb50..0xff00) { Bidi::AL } else { Bidi::R }
    }

    /// Every cluster goes to the first font that has all of it, so letters stay with their accents.
    fn find_fonts(
        &mut self,
        choice: usize,
        text: &str,
        spec: &TextSpec,
        letters: &mut [Letter],
    ) -> Result<(), FontsError> {
        let mut i = 0;
        while i < letters.len() {
            let stop = next_grapheme(text, letters[i].byte as usize);
            let count = letters[i..].iter().skip(1).take_while(|l| (l.byte as usize) < stop).count() + 1;
            let cluster = &mut letters[i..i + count];
            let font = self.cluster_font(choice, cluster, spec)?;
            let Letter { script, level, .. } = cluster[0];
            for l in cluster {
                l.font = font;
                // A cluster is never cut
                l.script = script;
                l.level = level;
            }
            i += count;
        }
        Ok(())
    }

    fn cluster_font(&mut self, choice: usize, cluster: &[Letter], spec: &TextSpec) -> Result<u32, FontsError> {
        if wants_color(cluster) {
            let emoji = self.choose_emoji()?;
            if let Some(i) = self.first_with(emoji, cluster) {
                return self.candidate_face(emoji, i, &TextSpec::DEFAULT);
            }
        }
        // When nobody has all of it, the letter without its marks, or the family's own box for missing characters
        let i = self.first_with(choice, cluster).or_else(|| self.first_with(choice, &cluster[..1])).unwrap_or(0);
        self.candidate_face(choice, i, spec)
    }

    fn first_with(&self, choice: usize, cluster: &[Letter]) -> Option<usize> {
        let has_all = |f| cluster.iter().all(|l| is_invisible(l.c) || self.covers(f, l.c));
        self.choices[choice].fonts.iter().position(|f| has_all(*f))
    }

    /// Shapes from `first` to the byte `end`. HarfBuzz sees the text around it too, because letters join.
    fn shape_run(&self, line: &Line, first: Letter, end: u32, out: &mut Shaped) {
        let hb = &self.hb;
        let face = &self.faces[first.font as usize];
        let buffer = self.buffer.at();
        let right_to_left = first.level % 2 == 1;
        let mut count = 0;
        // SAFETY: the font and the buffer exist, the text and the features are only read during the calls and come with
        // their lengths, and both lists stay as they are until the buffer is used again, which is after this
        let (infos, places) = unsafe {
            (hb.buffer_reset)(buffer);
            let (text, length) = (line.text.as_ptr().cast(), line.text.len() as i32);
            (hb.buffer_text)(buffer, text, length, first.byte, (end - first.byte) as i32);
            // The script and language, and a direction that the level knows better
            (hb.buffer_guess)(buffer);
            (hb.buffer_direction)(buffer, if right_to_left { HB_RIGHT_TO_LEFT } else { HB_LEFT_TO_RIGHT });
            (hb.shape)(face.hb.at(), buffer, line.features.as_ptr(), line.features.len() as u32);
            let infos = (hb.infos)(buffer, &mut count);
            let places = (hb.places)(buffer, &mut count);
            (list(infos, count as usize), list(places, count as usize))
        };
        let k = line.size / face.em;
        let from = out.glyphs.len() as u32;
        out.glyphs.extend(infos.iter().zip(places).map(|(info, place)| Glyph {
            id: info.id,
            advance: place.advance as f32 * k,
            dx: place.dx as f32 * k,
            dy: 0.0 - place.dy as f32 * k,
            cluster: info.cluster,
        }));
        out.runs.push(TextRun {
            first: from,
            count,
            start: first.byte,
            end,
            level: first.level,
            ..empty_run(face, first.font, line.size)
        });
    }
}

/// Joiners, variation selectors and tags, which fonts needn't have.
fn is_invisible(c: u32) -> bool {
    matches!(c, 0x200b..=0x200f | 0xfe00..=0xfe0f | 0xe0000..=0xe0fff | 0x2060 | 0xfeff)
}

/// Emoji, unless U+FE0E says they should look like text. Older symbols need U+FE0F for color.
fn wants_color(cluster: &[Letter]) -> bool {
    let told = cluster.iter().find_map(|l| match l.c {
        0xfe0f | 0x20e3 => Some(true),
        0xfe0e => Some(false),
        _ => None,
    });
    told.unwrap_or_else(|| is_emoji(cluster[0].c))
}

/// Unicode's Emoji_Presentation, with all of the blocks that are nearly nothing else.
#[rustfmt::skip]
pub fn is_emoji(c: u32) -> bool {
    matches!(
        c,
        0x231a | 0x231b | 0x23e9..=0x23ec | 0x23f0 | 0x23f3 | 0x25fd | 0x25fe | 0x2614 | 0x2615 | 0x2648..=0x2653 | 0x267f
            | 0x2693 | 0x26a1 | 0x26aa | 0x26ab | 0x26bd | 0x26be | 0x26c4 | 0x26c5 | 0x26ce | 0x26d4 | 0x26ea | 0x26f2
            | 0x26f3 | 0x26f5 | 0x26fa | 0x26fd | 0x2705 | 0x270a | 0x270b | 0x2728 | 0x274c | 0x274e | 0x2753..=0x2755
            | 0x2757 | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b | 0x2b1c | 0x2b50 | 0x2b55 | 0x1f004 | 0x1f0cf
            | 0x1f18e | 0x1f191..=0x1f19a | 0x1f1e6..=0x1f1ff | 0x1f201 | 0x1f21a | 0x1f22f | 0x1f232..=0x1f23a | 0x1f250
            | 0x1f251 | 0x1f300..=0x1faff
    )
}

/// A run without glyphs yet
fn empty_run(face: &Face, font: u32, size: f32) -> TextRun {
    TextRun {
        font,
        first: 0,
        count: 0,
        start: 0,
        end: 0,
        ascent: face.ascent * size,
        descent: face.descent * size,
        line_gap: face.line_gap * size,
        level: 0,
    }
}
