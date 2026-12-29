//! Which font draws what.

use std::{
    ffi::{CStr, c_int, c_long},
    ptr,
};

use oxblood_core::{MONO, SERIF, TextSpec, eq_fold};

use super::{
    FontsError,
    api::{
        FC_FOR_PATTERN, FC_FOUND, FC_ITALIC, FcPattern, Fontconfig, HarfBuzz, HbAxis, HbExtents, HbFace, Owned, c_text,
        list,
    },
    engine::{Candidate, Choice, Engine, Face, Opened},
};

/// Null only comes from fontconfig when there's no memory, and never from HarfBuzz.
const NO_MEMORY: &str = "the system has memory for a font";

impl Fontconfig {
    /// The `n`th text a pattern has for `name`.
    ///
    /// # Safety
    ///
    /// The pattern has to exist, unchanged, for `'a`.
    unsafe fn text<'a>(&self, pattern: *const FcPattern, name: &CStr, n: c_int) -> Option<&'a CStr> {
        let mut at = ptr::null_mut();
        // SAFETY: the pattern exists, and when there is such a text, `at` becomes one inside of it that ends with a zero
        unsafe {
            let found = (self.get_text)(pattern, name.as_ptr(), n, &mut at) == FC_FOUND;
            found.then(|| CStr::from_ptr(at))
        }
    }

    /// The number a pattern has for `name`, otherwise 0.
    ///
    /// # Safety
    ///
    /// The pattern has to exist.
    unsafe fn int(&self, pattern: *const FcPattern, name: &CStr) -> c_int {
        let mut value = 0;
        // SAFETY: the pattern exists, and `value` is only written during the call
        unsafe { (self.get_int)(pattern, name.as_ptr(), 0, &mut value) };
        value
    }

    /// Whether a pattern says yes for `name`.
    ///
    /// # Safety
    ///
    /// The pattern has to exist.
    unsafe fn is(&self, pattern: *const FcPattern, name: &CStr) -> bool {
        let mut value = 0;
        // SAFETY: the pattern exists, and `value` is only written during the call
        unsafe { (self.get_bool)(pattern, name.as_ptr(), 0, &mut value) };
        value == 1
    }
}

/// Names for whatever font there is of a kind, as in CSS
fn is_generic(font: &str) -> bool {
    font.is_empty() || font == MONO || font == SERIF || font == "sans-serif" || font == "system-ui"
}

impl Engine {
    /// The place in `choices` for a family, weight and so on.
    pub fn choose(&mut self, spec: &TextSpec) -> Result<usize, FontsError> {
        let same = |c: &Choice| {
            c.weight == spec.weight && c.italic == spec.italic && c.family == spec.font && c.axes == spec.features
        };
        if let Some(at) = (0..self.choices.len()).find(|i| self.emoji != Some(*i) && same(&self.choices[*i])) {
            return Ok(at);
        }
        let mut c = if spec.font.is_empty() {
            self.look_up(&["system-ui", "sans-serif"], spec, false)?
        } else {
            self.look_up(&[&spec.font], spec, false)?
        };
        let first = c.fonts[0];
        c.ascii = (32..127).all(|ch| self.covers(first, ch));
        c.missing = !is_generic(&spec.font) && !self.is_family(first, &spec.font);
        self.choices.push(c);
        Ok(self.choices.len() - 1)
    }

    /// Whether the font has this name. Fontconfig always has some font to propose.
    fn is_family(&self, c: Candidate, name: &str) -> bool {
        // SAFETY: candidates come with the set that has their pattern, and the text isn't used any longer than here
        let family = |n| unsafe { self.fc.text(c.pattern, c"family", n) };
        (0..).map_while(family).any(|f| eq_fold(&f.to_string_lossy(), name))
    }

    /// The place of the fonts for emoji, which don't depend on the text around them.
    pub fn choose_emoji(&mut self) -> Result<usize, FontsError> {
        if let Some(at) = self.emoji {
            return Ok(at);
        }
        let mut c = self.look_up(&["emoji"], &TextSpec::DEFAULT, true)?;
        // Without a font in color the usual ones do
        c.fonts.retain(|f| f.color);
        self.choices.push(c);
        let at = self.choices.len() - 1;
        self.emoji = Some(at);
        Ok(at)
    }

    fn look_up(&self, families: &[&str], spec: &TextSpec, color: bool) -> Result<Choice, FontsError> {
        let fc = &self.fc;
        // SAFETY: a new pattern is for the caller to destroy
        let asked = unsafe { Owned::new((fc.pattern_new)(), fc.pattern_destroy) }.expect(NO_MEMORY);
        let p = asked.at();
        let mut result = 0;
        // SAFETY: the pattern and the configuration exist, the pattern copies the texts, and the set is for the caller to
        // destroy
        let set = unsafe {
            for family in families {
                (fc.add_text)(p, c"family".as_ptr(), c_text(family).as_ptr());
            }
            (fc.add_real)(p, c"weight".as_ptr(), (fc.weight)(spec.weight.into()));
            if spec.italic {
                (fc.add_int)(p, c"slant".as_ptr(), FC_ITALIC);
            }
            if color {
                (fc.add_bool)(p, c"color".as_ptr(), 1);
            }
            // The user's rules for matching
            (fc.substitute)(self.config.at(), p, FC_FOR_PATTERN);
            (fc.defaults)(p);
            // Without those that have nothing the ones before don't
            Owned::new((fc.sort)(self.config.at(), p, 1, ptr::null_mut(), &mut result), fc.set_destroy)
        };
        let mut fonts = Vec::new();
        if let Some(set) = &set {
            // SAFETY: a set has `count` patterns, and nothing changes it
            let patterns = unsafe { list((*set.at()).fonts, (*set.at()).count as usize) };
            for &pattern in patterns {
                let mut coverage = ptr::null_mut();
                // SAFETY: the pattern is in the set, and `coverage` becomes one that belongs to the pattern or stays null
                let color = unsafe {
                    (fc.get_coverage)(pattern, c"charset".as_ptr(), 0, &mut coverage);
                    fc.is(pattern, c"color")
                };
                if !coverage.is_null() {
                    fonts.push(Candidate { pattern, coverage, color });
                }
            }
        }
        if fonts.is_empty() && !color {
            return Err(FontsError::new("No fonts are installed"));
        }
        Ok(Choice {
            family: spec.font.clone(),
            weight: spec.weight,
            italic: spec.italic,
            axes: spec.features.clone(),
            _set: set,
            asked,
            fonts,
            opened: Vec::new(),
            ascii: false,
            missing: false,
        })
    }

    pub fn covers(&self, c: Candidate, ch: u32) -> bool {
        // SAFETY: candidates come with the set that has their coverage
        unsafe { (self.fc.covers)(c.coverage, ch) == 1 }
    }

    /// The number of the font for candidate `i`, opened the first time.
    pub fn candidate_face(&mut self, choice: usize, i: usize, spec: &TextSpec) -> Result<u32, FontsError> {
        // Fonts with an axis for the size change with it, others are the same font every time
        let size = (spec.size + 0.5) as u32;
        let c = &self.choices[choice];
        if let Some(o) = c.opened.iter().find(|o| o.candidate == i && (o.size == 0 || o.size == size)) {
            return Ok(o.face);
        }
        let fc = &self.fc;
        // Adds what fontconfig wants done to it, like its weight on an axis
        // SAFETY: all three exist, and the new pattern is for the caller to destroy
        let prepared =
            unsafe { Owned::new((fc.prepare)(self.config.at(), c.asked.at(), c.fonts[i].pattern), fc.pattern_destroy) }
                .expect(NO_MEMORY);
        let p = prepared.at();
        let mut matrix = ptr::null_mut();
        // SAFETY: `prepared` lives until the end of this function, and so do the texts and the matrix in it
        let (wanted, variations) = unsafe {
            let wanted = Wanted {
                file: fc.text(p, c"file", 0).unwrap_or_default(),
                index: fc.int(p, c"index") as u32,
                bold: fc.is(p, c"embolden"),
                // A slant is in `xy`
                slanted: (fc.get_matrix)(p, c"matrix".as_ptr(), 0, &mut matrix) == FC_FOUND && (*matrix).xy != 0.0,
            };
            (wanted, fc.text(p, c"fontvariations", 0).unwrap_or_default().to_string_lossy())
        };
        let face = self.open_face(wanted, &variations, spec)?;
        let size = if self.faces[face as usize].sized { size } else { 0 };
        self.choices[choice].opened.push(Opened { candidate: i, size, face });
        Ok(face)
    }

    /// The number of a font, the same one for the same file and shape.
    fn open_face(&mut self, wanted: Wanted, variations: &str, spec: &TextSpec) -> Result<u32, FontsError> {
        let Wanted { file, index, .. } = wanted;
        let hb = &self.hb;
        // The upper half is the named instance
        let place = index & 0xffff;
        // SAFETY: the path is only read during the call, and the face keeps the file's bytes for itself
        let face = unsafe {
            let blob = Owned::new((hb.blob_file)(file.as_ptr()), hb.blob_destroy).expect(NO_MEMORY);
            Owned::new((hb.face_new)(blob.at(), place), hb.face_destroy).expect(NO_MEMORY)
        };
        // Where the weight is an axis it's enough
        let bold = wanted.bold && !hb.has_axis(&face, tag_of(*b"wght"));
        let sized = hb.has_axis(&face, tag_of(*b"opsz"));
        let coords = hb.axis_values(&face, index >> 16, variations, spec);
        let same = |f: &Face| {
            f.index == index && f.bold == bold && f.slanted == wanted.slanted && *f.file == *file && f.coords == coords
        };
        if let Some(at) = self.faces.iter().position(same) {
            return Ok(at as u32);
        }
        let mut x = HbExtents::default();
        // SAFETY: the face exists and the font keeps it for itself, `coords` and `x` are only used during the calls
        let (font, units) = unsafe {
            let font = Owned::new((hb.font_new)(face.at()), hb.font_destroy).expect(NO_MEMORY);
            // Finer than the font's own units, so advances of variable fonts keep their fractions
            let units = (hb.upem)(face.at()) as c_int * 64;
            (hb.set_scale)(font.at(), units, units);
            if !coords.is_empty() {
                (hb.set_axes)(font.at(), coords.as_ptr(), coords.len() as u32);
            }
            (hb.extents)(font.at(), &mut x);
            (font, units)
        };

        let mut ft = ptr::null_mut();
        // SAFETY: the library exists, the path is only read during the call, and the new face is for the caller to end
        let ft = unsafe {
            (self.ft.face_new)(self.library.at(), file.as_ptr(), place.into(), &mut ft);
            Owned::new(ft, self.ft.face_done)
        }
        .ok_or_else(|| FontsError::new(format!("{} can't be read", file.to_string_lossy())))?;
        if !coords.is_empty() {
            let mut fixed: Vec<c_long> = coords.iter().map(|c| (c * 65536.0).round() as c_long).collect();
            // SAFETY: the face exists, and the list is only read during the call
            unsafe { (self.ft.set_axes)(ft.at(), fixed.len() as u32, fixed.as_mut_ptr()) };
        }
        let em = units as f32;
        self.faces.push(Face {
            file: file.into(),
            index,
            coords,
            bold,
            slanted: wanted.slanted,
            sized,
            ft,
            hb: font,
            em,
            ascent: x.ascent as f32 / em,
            descent: 0.0 - x.descent as f32 / em,
            line_gap: x.line_gap as f32 / em,
            px: 0,
        });
        Ok(self.faces.len() as u32 - 1)
    }
}

/// What fontconfig says about how to open a font.
#[derive(Clone, Copy)]
struct Wanted<'a> {
    file: &'a CStr,
    index: u32,
    bold: bool,
    slanted: bool,
}

impl HarfBuzz {
    fn has_axis(&self, face: &Owned<HbFace>, tag: u32) -> bool {
        let mut info = HbAxis::default();
        // SAFETY: the face exists, and `info` is only written during the call
        unsafe { (self.find_axis)(face.at(), tag, &mut info) != 0 }
    }

    /// A value for every axis: the usual one, the named instance's, fontconfig's, the weight and size of the text, then
    /// what the app says. Fontconfig likes named instances best, so it gives 400 for 450.
    fn axis_values(&self, face: &Owned<HbFace>, instance: u32, variations: &str, spec: &TextSpec) -> Vec<f32> {
        let mut axes = [HbAxis::default(); 16];
        let mut n = axes.len() as u32;
        // SAFETY: the face exists, and at most `n` axes are written, which then says how many
        unsafe { (self.axes)(face.at(), 0, &mut n, axes.as_mut_ptr()) };
        let axes = &axes[..n as usize];
        let mut out: Vec<f32> = axes.iter().map(|x| x.usual).collect();
        if axes.is_empty() {
            return out;
        }
        // 0x8000 is the font as a whole
        if instance > 0 && instance < 0x8000 {
            // SAFETY: the face exists, and `out` has room for `n`
            unsafe { (self.instance)(face.at(), instance - 1, &mut n, out.as_mut_ptr()) };
        }
        let text = [
            Setting { tag: tag_of(*b"wght"), value: spec.weight as f32 },
            Setting { tag: tag_of(*b"opsz"), value: spec.size },
        ];
        for s in settings(variations).chain(text).chain(settings(&spec.features)) {
            for (axis, value) in axes.iter().zip(&mut out).filter(|(axis, _)| axis.tag == s.tag) {
                *value = s.value.max(axis.least).min(axis.most);
            }
        }
        out
    }
}

pub fn tag_of(name: [u8; 4]) -> u32 {
    u32::from_be_bytes(name)
}

/// One entry of `"tnum, ss01 2, wdth 90"` or of fontconfig's `"wght=450,wdth=100"`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub tag: u32,
    pub value: f32,
}

pub fn settings(list: &str) -> impl Iterator<Item = Setting> {
    list.split(',').filter_map(|part| {
        let mut words = part.split(|c: char| c == '=' || c.is_whitespace()).filter(|w| !w.is_empty());
        let mut name = words.next()?.bytes().filter(|b| !matches!(b, b'"' | b'\''));
        let tag = tag_of([name.next()?, name.next()?, name.next()?, name.next()?]);
        if name.next().is_some() {
            return None;
        }
        // CSS says on and off too
        let value = match words.next() {
            None | Some("on") => 1.0,
            Some("off") => 0.0,
            Some(number) => number.parse::<f64>().unwrap_or(1.0) as f32,
        };
        Some(Setting { tag, value })
    })
}
