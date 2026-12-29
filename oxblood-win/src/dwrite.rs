//! Shapes and rasterizes text with DirectWrite.

mod api;
mod choose;
mod engine;
mod objects;
mod raster;
mod settings;
mod shape;

use std::cell::RefCell;

use oxblood_core::{Fonts, GlyphImage, Shaped, TextSpec, font_families};

use crate::com::Com;
pub use crate::com::Failed;

use api::Params1;
use engine::Engine;

/// The fonts of the system, and those the app adds.
pub struct SystemFonts {
    engine: RefCell<Engine>,
}

impl SystemFonts {
    /// Every Windows since 10 has what this needs.
    pub fn open() -> Result<Self, Failed> {
        Ok(Self { engine: RefCell::new(Engine::open()?) })
    }

    /// The call that failed last in [`Fonts`], which has no way to say so. Empty if none did.
    pub fn failure(&self) -> String {
        self.engine.borrow().failure.as_ref().map(Failed::to_string).unwrap_or_default()
    }

    /// The gamma, usually 1.8, and the contrast of grayscale text that the user has chosen in Windows, for the shader that
    /// corrects the coverage from [`Fonts::raster`].
    pub fn contrast(&self) -> Option<(f32, f32)> {
        let engine = self.engine.borrow();
        let plain = Com::get("CreateRenderingParams", |out| engine.factory.rendering_params(out)).ok()?;
        let params = plain.query::<Params1>("IDWriteRenderingParams1").ok()?;
        Some((params.gamma(), params.grayscale_contrast()))
    }

    /// Makes the fonts in a file known and returns the name of the first family, for `TextSpec::font`.
    pub fn add_file(&self, path: &str) -> Result<String, Failed> {
        let engine = &mut *self.engine.borrow_mut();
        let file = engine.open_file(path)?;
        Ok(engine.add_fonts(file, Vec::new())?.remove(0))
    }

    /// The same for the bytes of a file, which are copied.
    pub fn add_bytes(&self, bytes: &[u8]) -> Result<String, Failed> {
        let engine = &mut *self.engine.borrow_mut();
        let file = engine.open_bytes(bytes)?;
        Ok(engine.add_fonts(file, Vec::new())?.remove(0))
    }
}

impl Fonts for SystemFonts {
    /// Text that can't be shaped comes out empty, see [`SystemFonts::failure`].
    fn shape(&self, text: &str, spec: &TextSpec, out: &mut Shaped) {
        let engine = &mut *self.engine.borrow_mut();
        if let Err(e) = engine.shape(text, spec, out) {
            *out = Shaped::DEFAULT;
            engine.failure = Some(e);
        }
    }

    /// Colored layers that should have the text's color are black.
    fn raster(&self, font: u32, glyph: u32, px: f32, sub: u32, out: &mut GlyphImage) {
        let engine = &mut *self.engine.borrow_mut();
        if let Err(e) = engine.raster(font, glyph, px, sub, out) {
            *out = GlyphImage::DEFAULT;
            engine.failure = Some(e);
        }
    }

    fn add(&self, file: &[u8]) -> Vec<String> {
        let engine = &mut *self.engine.borrow_mut();
        let added = engine.open_bytes(file).and_then(|opened| engine.add_fonts(opened, font_families(file)));
        added.unwrap_or_else(|e| {
            engine.failure = Some(e);
            Vec::new()
        })
    }
}

#[cfg(test)]
mod tests;
