//! The renderer, straight on Vulkan 1.2. It also draws without a window.
//!
//! ```no_run
//! # use oxblood_linux::vulkan::{Gpu, Options};
//! # fn draw(scene: &oxblood_core::Scene) -> Result<(), oxblood_linux::vulkan::Error> {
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
mod debug;
mod device;
mod gpu;
mod grow;
mod image;
mod layers;
mod memory;
mod render;
mod shaders;
mod swap;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::fmt;

pub use gpu::{Card, Gpu, Options};
pub use render::Drawn;

/// What failed, with Vulkan's result, or 0 when it wasn't a call of Vulkan's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub code: i32,
    pub what: Cow<'static, str>,
}

impl Error {
    fn new(what: &'static str) -> Self {
        Self { code: 0, what: what.into() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} failed", self.what)?;
        if self.code != 0 { write!(f, ": {}", self.code) } else { Ok(()) }
    }
}

impl std::error::Error for Error {}

fn check(code: i32, what: &'static str) -> Result<(), Error> {
    if code < 0 { Err(Error { code, what: what.into() }) } else { Ok(()) }
}
