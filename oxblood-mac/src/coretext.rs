//! Shapes and rasterizes text with Core Text and Core Graphics.
//!
//! macOS has no setting for the gamma or contrast of text, and what comes out of here is plain coverage: the renderer's
//! `set_text(1.0, 0.0)` shows it as other programs do.

mod api;
mod choose;
mod engine;
mod line;
mod picture;
mod raster;
mod settings;
mod shape;
mod style;

use std::{cell::RefCell, error::Error, fmt};

use oxblood_core::{Fonts, GlyphImage, Shaped, TextSpec};

use crate::objc::Pool;
use engine::Engine;

/// Why there's no text, for the user to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontsError {
    pub why: String,
}

impl FontsError {
    fn new(why: impl Into<String>) -> Self {
        Self { why: why.into() }
    }
}

impl fmt::Display for FontsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

impl Error for FontsError {}

/// The fonts of the system, and those the app adds.
#[derive(Default)]
pub struct SystemFonts {
    engine: RefCell<Engine>,
}

impl SystemFonts {
    pub fn new() -> Self {
        Self::default()
    }

    /// What went wrong last in [`Fonts`], which has no way to say so. Empty if nothing did.
    pub fn failure(&self) -> String {
        self.engine.borrow().failure.clone()
    }
}

// The frameworks leave things to the pool of the thread, which other threads than the first don't have
impl Fonts for SystemFonts {
    /// Text that can't be shaped comes out empty, see [`SystemFonts::failure`].
    fn shape(&self, text: &str, spec: &TextSpec, out: &mut Shaped) {
        let _pool = Pool::open();
        let engine = &mut *self.engine.borrow_mut();
        if let Err(e) = engine.shape(text, spec, out) {
            *out = Shaped::DEFAULT;
            engine.failure = e.why;
        }
    }

    /// Parts of colored glyphs that should have the text's color are black.
    fn raster(&self, font: u32, glyph: u32, px: f32, sub: u32, out: &mut GlyphImage) {
        let _pool = Pool::open();
        let engine = &mut *self.engine.borrow_mut();
        if let Err(e) = engine.raster(font, glyph, px, sub, out) {
            *out = GlyphImage::DEFAULT;
            engine.failure = e.why;
        }
    }

    fn add(&self, file: &[u8]) -> Vec<String> {
        let _pool = Pool::open();
        self.engine.borrow_mut().add(file)
    }
}

#[cfg(test)]
mod tests;
