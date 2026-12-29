//! What's kept between calls: the libraries, the fonts in use and which ones to look in for what.

use std::{
    ffi::{CString, c_int},
    fs::File,
    io::Write,
    os::fd::AsRawFd,
    ptr,
};

use oxblood_core::{Str, font_families};

use super::{
    FontsError,
    api::{
        FcCharSet, FcConfig, FcFontSet, FcPattern, Fontconfig, FreeType, FtFace, FtLibrary, HarfBuzz, HbBuffer, HbFont,
        HbUnicode, Owned, c_text,
    },
};
use crate::sys;

/// A font in one weight and shape, which is what runs call `font`.
pub struct Face {
    // Which one it is
    pub file: CString,
    /// In a collection, and in the upper half the named instance of a variable font
    pub index: u32,
    /// A value for every axis of a variable font
    pub coords: Vec<f32>,
    /// Drawn bolder or slanted because the family has no such font
    pub bold: bool,
    pub slanted: bool,
    /// It has an axis for the size of the text
    pub sized: bool,

    pub ft: Owned<FtFace, c_int>,
    pub hb: Owned<HbFont>,
    /// HarfBuzz's units for one em
    pub em: f32,
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    /// The pixels it's set to in FreeType, times 64
    pub px: i64,
}

/// A font fontconfig proposes. Both belong to the font set of the [`Choice`] it's in.
#[derive(Clone, Copy)]
pub struct Candidate {
    pub pattern: *mut FcPattern,
    pub coverage: *const FcCharSet,
    pub color: bool,
}

/// A candidate in use, and its place in `faces`. `size` is 0 when it's the same for all sizes.
#[derive(Clone, Copy)]
pub struct Opened {
    pub candidate: usize,
    pub size: u32,
    pub face: u32,
}

/// Where to look for the glyphs of a family in a weight, best first.
pub struct Choice {
    pub family: Str,
    pub weight: u32,
    pub italic: bool,
    /// Axes asked for by name
    pub axes: Str,
    /// Keeps what's in `fonts`
    pub _set: Option<Owned<FcFontSet>>,
    pub asked: Owned<FcPattern>,
    pub fonts: Vec<Candidate>,
    pub opened: Vec<Opened>,
    /// It has all of ASCII, which then needs no search
    pub ascii: bool,
    /// Nobody has `family`, so it's what fontconfig gives instead
    pub missing: bool,
}

/// The order of the fields is the one they have to go in: fonts before the libraries they are from.
pub struct Engine {
    pub choices: Vec<Choice>,
    /// The place in `choices` of the fonts for emoji
    pub emoji: Option<usize>,
    pub faces: Vec<Face>,
    pub buffer: Owned<HbBuffer>,
    /// Lives as long as HarfBuzz is loaded
    pub unicode: *mut HbUnicode,
    pub library: Owned<FtLibrary, c_int>,
    pub config: Owned<FcConfig>,
    /// The files of the app's own fonts, which only exist in memory
    added: Vec<File>,
    pub failure: String,
    pub fc: Fontconfig,
    pub hb: HarfBuzz,
    pub ft: FreeType,
}

impl Engine {
    pub fn open() -> Result<Self, FontsError> {
        let (fc, hb, ft) = (Fontconfig::load()?, HarfBuzz::load()?, FreeType::load()?);
        // SAFETY: takes nothing, and what it returns is for the caller to destroy
        let config = unsafe { Owned::new((fc.config_new)(), fc.config_destroy) }
            .ok_or_else(|| FontsError::new("fontconfig can't read its configuration"))?;
        let mut library = ptr::null_mut();
        // SAFETY: fills `library` with one for the caller to end, or leaves it null
        let library = unsafe {
            (ft.init)(&mut library);
            Owned::new(library, ft.done)
        }
        .ok_or_else(|| FontsError::new("FreeType doesn't start"))?;
        // SAFETY: takes nothing, and the buffer is for the caller to destroy
        let buffer = unsafe { Owned::new((hb.buffer_new)(), hb.buffer_destroy) }.expect("HarfBuzz never returns null");
        // SAFETY: takes nothing and returns a constant
        let unicode = unsafe { (hb.unicode)() };
        Ok(Self {
            choices: Vec::new(),
            emoji: None,
            faces: Vec::new(),
            buffer,
            unicode,
            library,
            config,
            added: Vec::new(),
            failure: String::new(),
            fc,
            hb,
            ft,
        })
    }

    /// Makes the fonts in a file known by their families. Fontconfig only reads files, so the bytes become one that has
    /// no place in any folder. Returns the names of the families, none when it can't be read.
    pub fn add(&mut self, bytes: &[u8]) -> Vec<String> {
        let Ok(file) = sys::memory_file(c"oxblood font") else { return Vec::new() };
        let mut file = File::from(file);
        if file.write_all(bytes).is_err() {
            return Vec::new();
        }
        let path = c_text(&format!("/proc/self/fd/{}", file.as_raw_fd()));
        // SAFETY: the configuration is ours, and the path is only read during the call
        if unsafe { (self.fc.add_file)(self.config.at(), path.as_ptr()) } != 1 {
            return Vec::new();
        }
        self.added.push(file);
        // Families that were missing until now may be in it
        self.choices.clear();
        self.emoji = None;
        font_families(bytes)
    }
}
