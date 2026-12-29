//! The app's own shaders and what they are given. Each is an .hlsl file in the folder `shaders`, and `ox shader` made the
//! compiled ones beside it. The fields are those of `struct Params` in the file, and `numbers` puts them where the shader
//! looks for them: a `float4` starts at a multiple of four.

use oxblood::{Shader, Vec2};

macro_rules! shader {
    ($name:literal) => {
        Shader {
            spirv: include_bytes!(concat!("../shaders/", $name, ".spv")),
            dxil: include_bytes!(concat!("../shaders/", $name, ".dxil")),
            metal: include_str!(concat!("../shaders/", $name, ".metal")),
        }
    };
}

pub static FLOW: Shader = shader!("flow");
pub static FOIL: Shader = shader!("foil");
pub static HEAT: Shader = shader!("heat");
pub static LENS: Shader = shader!("lens");
pub static LIQUID: Shader = shader!("liquid");
pub static PRESS: Shader = shader!("press");

pub struct Flow {
    pub time: f32,
    pub dark: [f32; 4],
    pub bright: [f32; 4],
}

impl Flow {
    pub fn numbers(&self) -> [f32; 12] {
        let mut n = [0.0; 12];
        n[0] = self.time;
        n[4..8].copy_from_slice(&self.dark);
        n[8..].copy_from_slice(&self.bright);
        n
    }
}

pub struct Foil {
    pub light: Vec2,
    pub lit: f32,
    pub base: [f32; 4],
}

impl Foil {
    pub fn numbers(&self) -> [f32; 8] {
        let mut n = [0.0; 8];
        n[..3].copy_from_slice(&[self.light.x, self.light.y, self.lit]);
        n[4..].copy_from_slice(&self.base);
        n
    }
}

pub struct Heat {
    pub cells: Vec2,
    pub lines: f32,
    pub soft: f32,
}

impl Heat {
    pub fn numbers(&self) -> [f32; 4] {
        [self.cells.x, self.cells.y, self.lines, self.soft]
    }
}

pub struct Lens {
    pub middle: Vec2,
    pub radius: f32,
    pub zoom: f32,
}

impl Lens {
    pub fn numbers(&self) -> [f32; 4] {
        [self.middle.x, self.middle.y, self.radius, self.zoom]
    }
}

pub struct Liquid {
    pub time: f32,
    pub level: f32,
    pub slosh: f32,
    pub ink: [f32; 4],
    pub night: [f32; 4],
}

impl Liquid {
    pub fn numbers(&self) -> [f32; 12] {
        let mut n = [0.0; 12];
        n[..3].copy_from_slice(&[self.time, self.level, self.slosh]);
        n[4..8].copy_from_slice(&self.ink);
        n[8..].copy_from_slice(&self.night);
        n
    }
}

pub struct Press {
    pub photo: f32,
    pub split: f32,
    pub how: f32,
    pub shape: f32,
    pub ink: [f32; 4],
    pub paper: [f32; 4],
}

impl Press {
    pub fn numbers(&self) -> [f32; 12] {
        let mut n = [0.0; 12];
        n[..4].copy_from_slice(&[self.photo, self.split, self.how, self.shape]);
        n[4..8].copy_from_slice(&self.ink);
        n[8..].copy_from_slice(&self.paper);
        n
    }
}
