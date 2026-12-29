//! Shapes and rasterizes text with fontconfig, HarfBuzz and FreeType.

mod api;
mod bidi;
mod choose;
mod engine;
mod raster;
mod shape;

use std::{cell::RefCell, error::Error, fmt};

use oxblood_core::{Fonts, GlyphImage, Shaped, TextSpec};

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
pub struct SystemFonts {
    engine: RefCell<Engine>,
}

impl SystemFonts {
    /// Fails when a library is missing or fontconfig can't read its configuration.
    pub fn open() -> Result<Self, FontsError> {
        Ok(Self { engine: RefCell::new(Engine::open()?) })
    }

    /// What went wrong last in [`Fonts`], which has no way to say so. Empty if nothing did.
    pub fn failure(&self) -> String {
        self.engine.borrow().failure.clone()
    }
}

impl Fonts for SystemFonts {
    /// Text that can't be shaped comes out empty, see [`SystemFonts::failure`].
    fn shape(&self, text: &str, spec: &TextSpec, out: &mut Shaped) {
        let engine = &mut *self.engine.borrow_mut();
        if let Err(e) = engine.shape(text, spec, out) {
            *out = Shaped::DEFAULT;
            engine.failure = e.why;
        }
    }

    fn raster(&self, font: u32, glyph: u32, px: f32, sub: u32, out: &mut GlyphImage) {
        let engine = &mut *self.engine.borrow_mut();
        if let Err(e) = engine.raster(font, glyph, px, sub, out) {
            *out = GlyphImage::DEFAULT;
            engine.failure = e.why;
        }
    }

    fn add(&self, file: &[u8]) -> Vec<String> {
        self.engine.borrow_mut().add(file)
    }
}

#[cfg(test)]
mod tests;
