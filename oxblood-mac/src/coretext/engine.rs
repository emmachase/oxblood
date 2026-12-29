//! What's kept between calls: fonts in use and memory for one line of text.

use std::ptr::null;

use oxblood_core::{Str, font_names};

use super::{
    FontsError,
    api::{
        CTFontCreateCopyWithAttributes, CTFontDescriptorCopyAttribute, CTFontGetAscent, CTFontGetDescent,
        CTFontGetLeading, CTFontGetMatrix, CTFontGetSize, CTFontGetSymbolicTraits,
        CTFontManagerCreateFontDescriptorsFromData, Ref, equal, items, kCTFontFamilyNameAttribute, make_data,
        read_string, ref_of,
    },
    choose::axes_of,
    line::{Line, Units},
    settings::OPTICAL_AXIS,
    style::own_names,
};
use crate::objc::Cf;

/// `kCTFontTraitColorGlyphs`
const COLOR_GLYPHS: u32 = 0x2000;

/// More than an app needs at once
const MOST_CHOICES: usize = 128;
const MOST_KNOWN: usize = 512;

/// What runs call `font`: a font of Core Text at one size, from which the others are made.
pub struct Face {
    pub font: Cf,
    pub size: f64,
    /// Looks different at other sizes, so those have to be this one drawn larger or smaller
    pub optical: bool,
    /// May have glyphs in color
    pub color: bool,
    /// How much further right a point is for every point it's higher, when the slant isn't the font's own
    pub lean: f64,
    // In em
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
}

/// The font for a [`oxblood_core::TextSpec`], with everything a line needs to know.
pub struct Choice {
    pub family: Str,
    pub weight: u32,
    pub italic: bool,
    pub features: Str,
    pub size: f32,
    pub font: Cf,
    /// Nobody has `family`, so this is the system's font
    pub missing: bool,
    /// Attributes for text that starts from left to right, and from right to left
    pub plain: Cf,
    pub rtl: Cf,
}

/// A font of the app's own, with all names of its family
pub struct Added {
    pub names: Vec<String>,
    /// Its descriptor
    pub desc: Cf,
}

/// A font as a line had it, held so that nothing else gets its address, and its place in `faces`
struct KnownFont {
    font: Cf,
    face: u32,
}

/// A font in the size it's drawn at
pub struct Sized {
    pub font: Cf,
    pub face: u32,
    pub px: f32,
}

#[derive(Default)]
pub struct Engine {
    pub choices: Vec<Choice>,
    pub added: Vec<Added>,
    pub faces: Vec<Face>,
    known: Vec<KnownFont>,
    pub units: Units,
    pub line: Line,
    /// The font that was made last for drawing
    pub sized: Option<Sized>,
    pub failure: String,
}

impl Engine {
    pub fn keep_choice(&mut self, choice: Choice) -> usize {
        self.choices.push(choice);
        self.choices.len() - 1
    }

    /// Makes room for another choice.
    pub fn forget_old_choices(&mut self) {
        if self.choices.len() >= MOST_CHOICES {
            self.choices.clear();
        }
    }

    /// The number of a font a line used, however large it is there.
    ///
    /// # Safety
    ///
    /// It has to be a CTFont.
    pub unsafe fn face_number(&mut self, font: Ref) -> Result<u32, FontsError> {
        if let Some(known) = self.known.iter().find(|k| k.font.as_ptr() == font) {
            return Ok(known.face);
        }
        // SAFETY: the caller says that it's a font
        let (axes, usual_size) = unsafe { (axes_of(font), CTFontGetSize(font)) };
        let optical = axes.iter().find(|a| a.tag == OPTICAL_AXIS);
        // Any size does when they all look the same
        let size = optical.map_or(64.0, |axis| usual_size.max(axis.low).min(axis.high));
        // SAFETY: it's a font, and what's returned is ours
        let own = unsafe { CTFontCreateCopyWithAttributes(font, size, null(), null()) }
            .ok_or_else(|| FontsError::new("CTFontCreateCopyWithAttributes"))?;
        let face = self.faces.iter().position(|f| equal(&f.font, &own)).unwrap_or_else(|| {
            let at = own.as_ptr();
            // SAFETY: `own` is a font
            let face = unsafe {
                Face {
                    size,
                    optical: optical.is_some(),
                    color: CTFontGetSymbolicTraits(at) & COLOR_GLYPHS != 0,
                    lean: CTFontGetMatrix(at).c.abs(),
                    ascent: (CTFontGetAscent(at) / size) as f32,
                    descent: (CTFontGetDescent(at) / size) as f32,
                    line_gap: (CTFontGetLeading(at) / size) as f32,
                    font: own,
                }
            };
            self.faces.push(face);
            self.faces.len() - 1
        }) as u32;
        if self.known.len() >= MOST_KNOWN {
            self.known.clear();
        }
        // SAFETY: it exists
        if let Some(font) = unsafe { Cf::keep(font) } {
            self.known.push(KnownFont { font, face });
        }
        Ok(face)
    }

    /// Makes the fonts in a file known and returns the names of their families. Nobody but this engine sees them.
    pub fn add(&mut self, file: &[u8]) -> Vec<String> {
        // SAFETY: it's data, and the array is ours
        let found = unsafe { CTFontManagerCreateFontDescriptorsFromData(make_data(file).as_ptr()) };
        let Some(found) = found else { return Vec::new() };
        // Core Text only tells the first name. A variable font has one entry for each of its named styles.
        let written = font_names(file);
        let mut out: Vec<String> = Vec::new();
        // SAFETY: `found` is an array until the end of this function
        let all = unsafe { items(found.as_ptr()) };
        let count = all.len();
        for (i, desc) in all.enumerate() {
            // SAFETY: the array has font descriptors, whose family is a string
            let (desc, told) = unsafe {
                let name = CTFontDescriptorCopyAttribute(desc, kCTFontFamilyNameAttribute);
                (Cf::keep(desc), read_string(ref_of(&name)))
            };
            let Some(desc) = desc else { continue };
            let names = own_names(told, &written, i, count);
            for name in &names {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
            self.added.push(Added { names, desc });
        }
        // Families that were missing until now may be in it
        self.choices.clear();
        out
    }
}
