// Made by `ox shader heat.hlsl`, don't edit.

use oxblood::{Shader, Vec2};

/// The shader in heat.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static HEAT: Shader = Shader {
    spirv: include_bytes!("heat.spv"),
    dxil: include_bytes!("heat.dxil"),
    metal: include_str!("heat.hlsl"),
};

/// The numbers of `struct Params` in heat.hlsl.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heat {
    pub cells: Vec2,
    pub lines: f32,
    pub soft: f32,
}

impl Heat {
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; 4] {
        [
            self.cells.x, self.cells.y, self.lines, self.soft,
        ]
    }
}
