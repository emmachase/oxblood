//! The renderer, straight on Direct3D 12. It also draws without a window.
//!
//! ```no_run
//! # use oxblood_win::d3d12::{Gpu, Options};
//! # fn draw(scene: &oxblood_core::Scene) -> Result<(), oxblood_win::Failed> {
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
mod device;
mod gpu;
mod grow;
mod image;
mod layers;
mod memory;
mod overlay;
mod render;
mod shaders;
mod swap;
#[cfg(test)]
mod tests;

pub use crate::com::Failed;
pub use gpu::{Card, Gpu, Options};
pub use overlay::DragPlace;
pub use render::Drawn;
