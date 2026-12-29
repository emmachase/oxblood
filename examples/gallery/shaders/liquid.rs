// Made by `ox shader liquid.hlsl`, don't edit.

use oxblood::Shader;

/// The shader in liquid.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static LIQUID: Shader = Shader {
    spirv: include_bytes!("liquid.spv"),
    dxil: include_bytes!("liquid.dxil"),
    metal: include_str!("liquid.hlsl"),
};

/// The numbers of `struct Params` in liquid.hlsl.
#[derive(Clone, Copy, Debug, Default)]
pub struct Liquid {
    pub time: f32,
    pub level: f32,
    pub slosh: f32,
    pub ink: [f32; 4],
    pub night: [f32; 4],
}

impl Liquid {
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; 12] {
        [
            self.time, self.level, self.slosh, 0.0,
            self.ink[0], self.ink[1], self.ink[2], self.ink[3],
            self.night[0], self.night[1], self.night[2], self.night[3],
        ]
    }
}
