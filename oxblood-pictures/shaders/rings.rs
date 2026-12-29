// Made by `ox shader rings.hlsl`, don't edit.

use oxblood_core::{Shader, Vec2};

/// The shader in rings.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static RINGS: Shader = Shader {
    spirv: include_bytes!("rings.spv"),
    dxil: include_bytes!("rings.dxil"),
    metal: include_str!("rings.hlsl"),
};

/// The numbers of `struct Params` in rings.hlsl.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rings {
    pub inner: [f32; 4],
    pub outer: [f32; 4],
    pub middle: Vec2,
    pub width: f32,
    pub time: f32,
}

impl Rings {
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; 12] {
        [
            self.inner[0], self.inner[1], self.inner[2], self.inner[3],
            self.outer[0], self.outer[1], self.outer[2], self.outer[3],
            self.middle.x, self.middle.y, self.width, self.time,
        ]
    }
}
