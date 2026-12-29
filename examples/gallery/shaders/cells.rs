// Made by `ox shader cells.hlsl`, don't edit.

use oxblood::{Shader, Vec2};

/// The shader in cells.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static CELLS: Shader = Shader {
    spirv: include_bytes!("cells.spv"),
    dxil: include_bytes!("cells.dxil"),
    metal: include_str!("cells.hlsl"),
};

/// The numbers of `struct Params` in cells.hlsl.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cells {
    pub time: f32,
    pub focus: f32,
    pub look: Vec2,
    pub photo: f32,
}

impl Cells {
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; 8] {
        [
            self.time, self.focus, self.look.x, self.look.y,
            self.photo, 0.0, 0.0, 0.0,
        ]
    }
}
