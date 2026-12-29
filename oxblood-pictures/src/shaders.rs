//! The shaders in shaders/ with the numbers they take.

use oxblood_core::{CLEAR, Color, Shader, Vec2};

pub const PANE: Shader = Shader {
    spirv: include_bytes!("../shaders/pane.spv"),
    dxil: include_bytes!("../shaders/pane.dxil"),
    metal: include_str!("../shaders/pane.hlsl"),
};

pub const RINGS: Shader = Shader {
    spirv: include_bytes!("../shaders/rings.spv"),
    dxil: include_bytes!("../shaders/rings.dxil"),
    metal: include_str!("../shaders/rings.hlsl"),
};

/// The numbers of `struct Params` in pane.hlsl.
#[derive(Clone, Copy, Debug)]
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

impl Default for Pane {
    fn default() -> Self {
        Self { a: [0.0; 4], b: [0.0; 4], c: [0.0; 4], d: [0.0; 4], last: CLEAR, mirror: 0.0, push: 0.0, bars: 0.0 }
    }
}

impl Pane {
    pub fn numbers(&self) -> [f32; 24] {
        let Self { a, b, c, d, last, mirror, push, bars } = *self;
        let rows = [a, b, c, d, [last.r, last.g, last.b, last.a], [mirror, push, bars, 0.0]];
        std::array::from_fn(|i| rows[i / 4][i % 4])
    }
}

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
    pub fn numbers(&self) -> [f32; 12] {
        let Self { inner, outer, middle, width, time } = *self;
        let rows = [inner, outer, [middle.x, middle.y, width, time]];
        std::array::from_fn(|i| rows[i / 4][i % 4])
    }
}
