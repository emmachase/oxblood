// Made by `ox shader flow.hlsl`, don't edit.

use oxblood::Shader;

/// The shader in flow.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static FLOW: Shader = Shader {
    spirv: include_bytes!("flow.spv"),
    dxil: include_bytes!("flow.dxil"),
    metal: include_str!("flow.hlsl"),
};

/// The numbers of `struct Params` in flow.hlsl.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flow {
    pub time: f32,
    pub dark: [f32; 4],
    pub bright: [f32; 4],
}

impl Flow {
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; 12] {
        [
            self.time, 0.0, 0.0, 0.0,
            self.dark[0], self.dark[1], self.dark[2], self.dark[3],
            self.bright[0], self.bright[1], self.bright[2], self.bright[3],
        ]
    }
}
