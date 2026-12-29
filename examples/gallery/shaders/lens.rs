// Made by `ox shader lens.hlsl`, don't edit.

use oxblood::{Shader, Vec2};

/// The shader in lens.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static LENS: Shader = Shader {
    spirv: include_bytes!("lens.spv"),
    dxil: include_bytes!("lens.dxil"),
    metal: include_str!("lens.hlsl"),
};

/// The numbers of `struct Params` in lens.hlsl.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lens {
    pub middle: Vec2,
    pub radius: f32,
    pub zoom: f32,
}

impl Lens {
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; 4] {
        [
            self.middle.x, self.middle.y, self.radius, self.zoom,
        ]
    }
}
