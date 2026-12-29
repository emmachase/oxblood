//! From text to runs of glyphs.

use std::{ffi::c_void, mem, ptr};

use oxblood_core::{Glyph, Shaped, TextRun, TextSpec, next_grapheme};

use crate::com::{Failed, check};

use super::{
    api::{FeatureList, Script},
    engine::{Choice, Engine, Face, Text},
    objects::{Props, Sink, Source},
};

/// Longer runs are cut, because glyphs of a run are counted in 16 bits.
const LONGEST_RUN: usize = 16000;
/// `ERROR_INSUFFICIENT_BUFFER` as an `HRESULT`
const MORE_ROOM: i32 = 0x8007007a_u32 as i32;
/// Clusters remembered for each choice before it starts over
const MOST_CLUSTERS: usize = 5000;

/// What all runs of a text have in common.
struct Line {
    /// The last byte
    end: u32,
    size: f32,
    features: FeatureList,
}

impl Text {
    /// Turns the text into UTF-16 for DirectWrite and says whether it is all ASCII.
    /// Control characters become spaces, a tab one that is as wide as any other.
    pub fn load(&mut self, text: &str) -> bool {
        self.units.clear();
        self.bytes.clear();
        self.units.reserve(text.len());
        self.bytes.reserve(text.len());
        let mut direction = None;
        for (at, c) in text.char_indices() {
            let at = at as u32;
            if direction.is_none() {
                if is_rtl(c.into()) {
                    direction = Some(true);
                } else if c.is_alphabetic() {
                    direction = Some(false);
                }
            }
            let c = if c.is_ascii_control() { ' ' } else { c };
            for unit in c.encode_utf16(&mut [0; 2]) {
                self.units.push(*unit);
                self.bytes.push(at);
            }
        }
        self.rtl = direction.unwrap_or(false);
        text.is_ascii()
    }

    /// Gives the units up to byte `end` a font.
    fn fill_fonts(&mut self, end: usize, font: u32) {
        let from = self.fonts.len();
        let count = self.bytes[from..].iter().take_while(|b| (**b as usize) < end).count();
        self.fonts.resize(from + count, font);
    }
}

/// Letters of scripts written from right to left. The first letter gives the text its direction.
fn is_rtl(c: u32) -> bool {
    let digit = matches!(c, 0x660..=0x669 | 0x6f0..=0x6f9);
    let mark = matches!(c, 0x591..=0x5bd | 0x610..=0x61a | 0x64b..=0x65f);
    !digit
        && !mark
        && matches!(
            c,
            0x590..=0x8ff | 0x200f | 0xfb1d..=0xfdff | 0xfe70..=0xfefc | 0x10800..=0x10fff | 0x1e800..=0x1efff
        )
}

/// Joiners, marks for direction, selectors and the like
fn is_unseen(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
    )
}

impl Engine {
    pub fn shape(&mut self, text: &str, spec: &TextSpec, out: &mut Shaped) -> Result<(), Failed> {
        // They come out of the engine so that one can be in use while the rest of it changes.
        let mut choices = mem::take(&mut self.choices);
        let shaped = self.choose(&mut choices, spec).and_then(|at| {
            out.missing = choices[at].missing;
            self.shape_with(&mut choices[at], text, spec.size, out)
        });
        self.choices = choices;
        shaped
    }

    fn shape_with(&mut self, choice: &mut Choice, text: &str, size: f32, out: &mut Shaped) -> Result<(), Failed> {
        let ascii = self.text.load(text);
        let length = self.text.units.len();
        if length == 0 {
            out.runs.push(empty_run(&self.faces[choice.base as usize], choice.base, size));
            return Ok(());
        }
        self.analyze(ascii)?;
        self.text.fonts.clear();
        if ascii && choice.ascii {
            self.text.fonts.resize(length, choice.base);
        } else {
            self.find_fonts(choice, text)?;
        }
        let features = FeatureList { features: choice.given.as_ptr(), count: choice.given.len() as u32 };
        let line = Line { end: text.len() as u32, size, features };
        let mut start = 0;
        while start < length {
            let Text { props, fonts, units, .. } = &self.text;
            let same = props[start..].iter().zip(&fonts[start..]);
            let mut end = start + same.take_while(|(p, f)| **p == props[start] && **f == fonts[start]).count();
            if end - start > LONGEST_RUN {
                end = start + LONGEST_RUN;
                // Not between two surrogates
                if matches!(units[end], 0xdc00..=0xdfff) {
                    end -= 1;
                }
            }
            self.shape_run(&line, start, end, out)?;
            start = end;
        }
        Ok(())
    }

    /// Fills in script and level of every unit.
    fn analyze(&mut self, ascii: bool) -> Result<(), Failed> {
        let Text { units, props, rtl, .. } = &mut self.text;
        let length = units.len() as u32;
        props.clear();
        props.resize(units.len(), Props::default());
        let source = Source::new(units, &self.locale, *rtl);
        let mut sink = Sink::new(props);
        // SAFETY: both objects live longer than the calls, which are for the units they have
        unsafe {
            check(self.analyzer.scripts(&source, 0, length, &mut sink), "AnalyzeScript")?;
            if !ascii {
                check(self.analyzer.levels(&source, 0, length, &mut sink), "AnalyzeBidi")?;
            }
        }
        Ok(())
    }

    /// Which font draws which unit. DirectWrite decides for each grapheme cluster by itself, so what it said about one is
    /// right wherever that comes up again. The exceptions are characters nobody sees, and spaces and signs when the family
    /// itself lacks some of ASCII, as icon fonts do: both follow what's around them and are asked for each time.
    pub fn find_fonts(&mut self, choice: &mut Choice, text: &str) -> Result<(), Failed> {
        let bytes = text.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            // Nothing in ASCII joins with what's before it, but what follows may join with it.
            let alone = bytes.get(at + 1).is_none_or(u8::is_ascii);
            let end = if bytes[at].is_ascii() && alone { at + 1 } else { next_grapheme(text, at) };
            if choice.ascii && bytes[at].is_ascii() && end == at + 1 {
                self.text.fonts.push(choice.base);
                at = end;
                continue;
            }
            let whole = at == 0 && end == bytes.len();
            if (choice.ascii || whole)
                && let Some(font) = choice.fallback.get(&text[at..end])
            {
                self.text.fill_fonts(end, *font);
                at = end;
                continue;
            }
            at = self.ask_font(choice, text, at)?;
        }
        Ok(())
    }

    /// Has DirectWrite find the font for the text from byte `at` on and remembers it. Returns where to go on.
    fn ask_font(&mut self, choice: &mut Choice, text: &str, at: usize) -> Result<usize, Failed> {
        let start = self.text.fonts.len();
        let (count, font) = self.map_font(start, choice)?;
        let mapped = self.text.bytes.get(start + count).map_or(text.len(), |b| *b as usize);
        if choice.fallback.len() > MOST_CLUSTERS {
            choice.fallback.clear();
        }
        let mut done = at;
        while done < mapped {
            let end = next_grapheme(text, done);
            if end > mapped {
                break;
            }
            let cluster = &text[done..end];
            let whole = cluster.len() == text.len();
            if whole || (choice.ascii && !cluster.starts_with(is_unseen)) {
                choice.fallback.insert(cluster.into(), font);
            }
            done = end;
        }
        if done > at {
            self.text.fill_fonts(done, font);
            return Ok(done);
        }
        // One cluster from several fonts, which isn't remembered
        let end = next_grapheme(text, at);
        self.text.fill_fonts(mapped, font);
        while self.text.bytes.get(self.text.fonts.len()).is_some_and(|b| (*b as usize) < end) {
            let from = self.text.fonts.len();
            let (count, font) = self.map_font(from, choice)?;
            let fonts = &mut self.text.fonts;
            let count = self.text.bytes[from..].iter().take(count).take_while(|b| (**b as usize) < end).count();
            fonts.resize(from + count, font);
        }
        Ok(end)
    }

    fn shape_run(&mut self, line: &Line, start: usize, end: usize, out: &mut Shaped) -> Result<(), Failed> {
        let Self { text, glyphs, faces, locale, analyzer, .. } = self;
        let font = text.fonts[start];
        let face = &faces[font as usize];
        let Props { script, shapes, level } = text.props[start];
        let script = Script { id: script, shapes: shapes.into() };
        let units = &text.units[start..end];
        let length = units.len() as u32;
        // One list of features, which counts for the whole run
        let lists = [&raw const line.features];
        let lengths = [length];
        let (lists, lengths, ranges) =
            if line.features.count > 0 { (lists.as_ptr(), lengths.as_ptr(), 1) } else { (ptr::null(), ptr::null(), 0) };
        let rtl = level % 2 == 1;
        if text.clusters.len() < units.len() {
            text.clusters.resize(units.len(), 0);
            text.shaping.resize(units.len(), 0);
        }
        let no_digits = ptr::null::<c_void>();
        let mut count = 0;
        glyphs.reserve(units.len() * 3 / 2 + 16);
        loop {
            // SAFETY: the text, the locale with its zero and the features are only read during the call. There is room for
            // `length` clusters and properties, and for as many glyphs as it's told.
            let code = unsafe {
                analyzer.glyphs(
                    units.as_ptr(),
                    length,
                    &face.face,
                    0,
                    rtl.into(),
                    &script,
                    locale.as_ptr(),
                    no_digits,
                    lists,
                    lengths,
                    ranges,
                    glyphs.room() as u32,
                    text.clusters.as_mut_ptr(),
                    text.shaping.as_mut_ptr(),
                    glyphs.ids.as_mut_ptr(),
                    glyphs.shaping.as_mut_ptr(),
                    &mut count,
                )
            };
            if code != MORE_ROOM {
                check(code, "GetGlyphs")?;
                break;
            }
            glyphs.reserve(glyphs.room() * 2);
        }
        // SAFETY: as above, and the first `count` glyphs are those the last call wrote, with room for as many places
        let code = unsafe {
            analyzer.placements(
                units.as_ptr(),
                text.clusters.as_ptr(),
                text.shaping.as_mut_ptr(),
                length,
                glyphs.ids.as_ptr(),
                glyphs.shaping.as_ptr(),
                count,
                &face.face,
                line.size * face.scale,
                0,
                rtl.into(),
                &script,
                locale.as_ptr(),
                lists,
                lengths,
                ranges,
                glyphs.advances.as_mut_ptr(),
                glyphs.offsets.as_mut_ptr(),
            )
        };
        check(code, "GetGlyphPlacements")?;
        out.runs.push(TextRun {
            first: out.glyphs.len() as u32,
            count,
            start: text.bytes[start],
            end: text.bytes.get(end).copied().unwrap_or(line.end),
            level,
            ..empty_run(face, font, line.size)
        });
        self.take_glyphs(start, end, count as usize, rtl, &mut out.glyphs);
        Ok(())
    }

    /// Copies the glyphs of a run. DirectWrite has them in the order of the text, so those from right to left turn around,
    /// and it measures their offsets from the pen to the left.
    fn take_glyphs(&self, start: usize, end: usize, count: usize, rtl: bool, out: &mut Vec<Glyph>) {
        let clusters = &self.text.clusters[..end - start];
        let glyphs = &self.glyphs;
        let first = out.len();
        let mut unit = 0;
        let mut cluster = 0;
        for g in 0..count {
            while unit + 1 < clusters.len() && usize::from(clusters[unit + 1]) <= g {
                unit += 1;
                if clusters[unit] != clusters[unit - 1] {
                    cluster = unit;
                }
            }
            let offset = glyphs.offsets[g];
            out.push(Glyph {
                id: glyphs.ids[g].into(),
                advance: glyphs.advances[g],
                dx: if rtl { 0.0 - offset.along } else { offset.along },
                dy: 0.0 - offset.up,
                cluster: self.text.bytes[start + cluster],
            });
        }
        if rtl {
            out[first..].reverse();
        }
    }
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
