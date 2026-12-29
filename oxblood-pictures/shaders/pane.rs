// Made by `ox shader pane.hlsl`, don't edit.

use oxblood_core::{Color, Shader};

/// The shader in pane.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static PANE: Shader = Shader {
    spirv: include_bytes!("pane.spv"),
    dxil: include_bytes!("pane.dxil"),
    metal: include_str!("pane.hlsl"),
};

/// The numbers of `struct Params` in pane.hlsl.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pane {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
    pub last: Color,
    pub mirror: f32,
    pub push: f32,
    pub bars: f32,
}

impl Pane {
    /// For `Painter::shader`.
    #[rustfmt::skip]
    pub fn numbers(&self) -> [f32; 24] {
        [
            self.a[0], self.a[1], self.a[2], self.a[3],
            self.b[0], self.b[1], self.b[2], self.b[3],
            self.c[0], self.c[1], self.c[2], self.c[3],
            self.d[0], self.d[1], self.d[2], self.d[3],
            self.last.r, self.last.g, self.last.b, self.last.a,
            self.mirror, self.push, self.bars, 0.0,
        ]
    }
}
