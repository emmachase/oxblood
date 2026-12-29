// Made by `ox shader foil.hlsl`, don't edit.

use oxblood::{Shader, Vec2};

/// The shader in foil.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static FOIL: Shader = Shader {
    spirv: include_bytes!("foil.spv"),
    dxil: include_bytes!("foil.dxil"),
    metal: include_str!("foil.hlsl"),
};

/// The numbers of `struct Params` in foil.hlsl.
#[derive(Clone, Copy, Debug, Default)]
pub struct Foil {
    pub light: Vec2,
    pub lit: f32,
    pub base: [f32; 4],
}

impl Foil {
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; 8] {
        [
            self.light.x, self.light.y, self.lit, 0.0,
            self.base[0], self.base[1], self.base[2], self.base[3],
        ]
    }
}
