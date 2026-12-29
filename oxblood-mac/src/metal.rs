//! The renderer, straight on Metal. It also draws without a window.
//!
//! ```no_run
//! # use oxblood_mac::metal::{Gpu, Options};
//! # fn draw(scene: &oxblood_core::Scene) -> Result<(), oxblood_mac::metal::Error> {
//! let mut gpu = Gpu::headless(640, 480, Options::default())?;
//! gpu.use_blur();
//! gpu.render(scene)?;
//! let rgba = gpu.read_back()?;
//! # Ok(())
//! # }
//! ```

mod api;
mod blur;
mod custom;
mod gpu;
mod grow;
mod image;
mod layers;
mod render;
mod shaders;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::fmt;

pub use gpu::{Card, Gpu, Options};
pub use render::Drawn;

/// What went wrong. `code` is the number of an NSError, or 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub code: i64,
    pub what: Cow<'static, str>,
}

impl Error {
    fn new(what: impl Into<Cow<'static, str>>) -> Self {
        Self { code: 0, what: what.into() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.what)?;
        if self.code != 0 { write!(f, " ({})", self.code) } else { Ok(()) }
    }
}

impl std::error::Error for Error {}
