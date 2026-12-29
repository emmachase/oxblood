//! The app's own shaders and what they are given. `ox shader` made a Rust file next to each .hlsl in the folder `shaders`.

#[path = "../shaders/cells.rs"]
mod cells;
#[path = "../shaders/flow.rs"]
mod flow;
#[path = "../shaders/foil.rs"]
mod foil;
#[path = "../shaders/heat.rs"]
mod heat;
#[path = "../shaders/lens.rs"]
mod lens;
#[path = "../shaders/liquid.rs"]
mod liquid;

pub use cells::{CELLS, Cells};
pub use flow::{FLOW, Flow};
pub use foil::{FOIL, Foil};
pub use heat::{HEAT, Heat};
pub use lens::{LENS, Lens};
pub use liquid::{LIQUID, Liquid};
