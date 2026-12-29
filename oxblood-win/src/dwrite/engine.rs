//! What stays between calls: DirectWrite's objects, the fonts in use and memory for one line of text.

use std::collections::HashMap;

use crate::com::{Com, Failed, check};

use super::{
    api::{
        Analyzer, Collection, Factory, Fallback, Feature, FontFace, FontFile, LOCALE_UNITS, MemoryLoader, Offset,
        open_factory, user_locale,
    },
    objects::{Props, Source},
    settings::Setting,
};

/// The line of text that is being shaped, in UTF-16.
#[derive(Default)]
pub struct Text {
    pub units: Vec<u16>,
    /// The byte each unit comes from
    pub bytes: Vec<u32>,
    /// What each is
    pub props: Vec<Props>,
    /// The font of each
    pub fonts: Vec<u32>,
    /// Whether the first letter is from a script written from right to left
    pub rtl: bool,
    /// For the units of one run, the first glyph of each
    pub clusters: Vec<u16>,
    /// `DWRITE_SHAPING_TEXT_PROPERTIES` of the same
    pub shaping: Vec<u16>,
}

/// The glyphs of one run. All have the same length, which is how many there is room for.
#[derive(Default)]
pub struct Glyphs {
    pub ids: Vec<u16>,
    /// `DWRITE_SHAPING_GLYPH_PROPERTIES`
    pub shaping: Vec<u16>,
    pub advances: Vec<f32>,
    pub offsets: Vec<Offset>,
}

/// A face at a scale, which is what runs call `font`. Lengths are in em and have the scale in them.
pub struct Face {
    pub face: Com<FontFace>,
    pub scale: f32,
    /// May have color layers
    pub color: bool,
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    /// Units of the font in one em
    pub em: f32,
}

/// What to do to a font that was found by name or as a fallback.
pub struct Look {
    pub weight: u32,
    pub italic: bool,
    /// For the `opsz` axis, 0 for whatever the font has
    pub optical: f32,
    pub settings: Vec<Setting>,
    /// Different for each
    pub id: u64,
}

/// Everything a `TextSpec` leads to, found once.
pub struct Choice {
    // Which texts it is for. Sizes from `low` to `high` look the same, see `optical_steps`.
    pub family: String,
    pub weight: u32,
    pub italic: bool,
    pub features: String,
    pub low: u32,
    pub high: u32,
    // What was found
    pub look: Look,
    /// Ends with a zero
    pub name: Vec<u16>,
    pub collection: Com<Collection>,
    /// The number of the family's own face
    pub base: u32,
    /// Whether it has all of ASCII, which then needs no search for a fallback
    pub ascii: bool,
    /// The settings that aren't axes of the family
    pub given: Vec<Feature>,
    /// Nobody has `family`, so this is the system's font
    pub missing: bool,
    /// The font for each grapheme cluster seen so far. DirectWrite needs about 5 us to tell.
    pub fallback: HashMap<Box<str>, u32>,
}

/// A face as fonts give it, by its address.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct KnownFace {
    pub face: usize,
    pub look: u64,
    pub scale: u32,
}

/// The fonts of the app's own whose family has another name in DirectWrite, which sorts fonts into families by weight, width
/// and slant alone: `Inter SemiBold`, one of its own to old programs, is `Inter` there. The rest looks for families in
/// `family`, the name the fonts have in `collection`.
pub struct Part {
    pub name: String,
    pub collection: Com<Collection>,
    pub family: String,
}

/// Loads fonts from bytes. The factory knows it for as long as this lives.
pub struct Loader {
    factory: Com<Factory>,
    pub loader: Com<MemoryLoader>,
}

impl Loader {
    pub fn new(factory: &Com<Factory>) -> Result<Self, Failed> {
        let loader = Com::get("CreateInMemoryFontFileLoader", |out| factory.memory_loader(out))?;
        check(factory.register_loader(&loader), "RegisterFontFileLoader")?;
        Ok(Self { factory: factory.clone(), loader })
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.factory.unregister_loader(&self.loader);
    }
}

/// Fields go in this order, so the fonts are gone before what loads them.
pub struct Engine {
    pub text: Text,
    pub glyphs: Glyphs,
    pub choices: Vec<Choice>,
    /// The place of the last one asked for, usually the next one too
    pub last: usize,
    pub looks: u64,
    /// The place in `faces`. The faces are held so that they come back the same.
    pub known: HashMap<KnownFace, (Com<FontFace>, u32)>,
    pub faces: Vec<Face>,
    pub parts: Vec<Part>,
    /// The files of the app's own fonts, and the collection of all in them
    pub own: Option<Com<Collection>>,
    pub files: Vec<Com<FontFile>>,
    pub loader: Option<Loader>,
    pub system: Com<Collection>,
    pub fallback: Com<Fallback>,
    pub analyzer: Com<Analyzer>,
    pub factory: Com<Factory>,
    /// The user's language, ending with a zero
    pub locale: [u16; LOCALE_UNITS],
    /// Coverage of one color layer
    pub layer: Vec<u8>,
    /// The call that failed last
    pub failure: Option<Failed>,
}

impl Engine {
    pub fn open() -> Result<Self, Failed> {
        let factory = open_factory()?;
        Ok(Self {
            text: Text::default(),
            glyphs: Glyphs::default(),
            choices: Vec::new(),
            last: 0,
            looks: 0,
            known: HashMap::new(),
            faces: Vec::new(),
            parts: Vec::new(),
            own: None,
            files: Vec::new(),
            loader: None,
            analyzer: Com::get("CreateTextAnalyzer", |out| factory.text_analyzer(out))?,
            fallback: Com::get("GetSystemFontFallback", |out| factory.system_fallback(out))?,
            system: Com::get("GetSystemFontCollection", |out| factory.system_collection(out, 0))?,
            factory,
            locale: user_locale(),
            layer: Vec::new(),
            failure: None,
        })
    }

    /// The text as DirectWrite asks for it.
    pub fn source(&self) -> Source<'_> {
        Source::new(&self.text.units, &self.locale, self.text.rtl)
    }
}

impl Glyphs {
    pub fn room(&self) -> usize {
        self.ids.len()
    }

    /// Makes room for `count` glyphs.
    pub fn reserve(&mut self, count: usize) {
        if count <= self.room() {
            return;
        }
        let room = count.next_multiple_of(1024);
        self.ids.resize(room, 0);
        self.shaping.resize(room, 0);
        self.advances.resize(room, 0.0);
        self.offsets.resize(room, Offset::default());
    }
}
