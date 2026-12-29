//! Pixel shaders of the app, in Metal's language.

use std::borrow::Cow;
use std::fmt::Write;

use oxblood_core::{Scene, ShaderId};

use super::api::{Constants, Format, Pipeline};
use super::gpu::{AppShader, Garbage};
use super::shaders::{COMMON, CUSTOM_HEAD, CUSTOM_TAIL};
use super::{Error, Gpu};
use crate::objc::Pool;

impl Gpu {
    /// Takes the text of a shader, see [`Shader::metal`](oxblood_core::Shader): the same `struct Params` and `shade` as
    /// in its HLSL file, and usually the same text, see shaders/custom_head.metal. It's compiled when it's drawn first.
    pub fn add_shader(&mut self, code: impl Into<Cow<'static, str>>) -> ShaderId {
        self.shaders.push(AppShader { code: code.into(), pipeline: None });
        ShaderId { n: self.shaders.len() as u32 }
    }

    /// Changes a shader that is in use, while developing. The old one stays if the new one doesn't work.
    pub fn replace_shader(&mut self, id: ShaderId, code: impl Into<Cow<'static, str>>) -> Result<(), Error> {
        let Some(i) = self.shader_index(id) else { return Ok(()) };
        self.come_back()?;
        let _pool = Pool::open();
        let code = code.into();
        let pipeline = Some(self.custom_pipeline(&code)?);
        let old = std::mem::replace(&mut self.shaders[i], AppShader { code, pipeline });
        if let Some(old) = old.pipeline {
            self.retire(Garbage::Pipeline(old));
        }
        Ok(())
    }

    fn shader_index(&self, id: ShaderId) -> Option<usize> {
        (id.n as usize).checked_sub(1).filter(|&i| i < self.shaders.len())
    }

    fn custom_pipeline(&self, code: &str) -> Result<Pipeline, Error> {
        self.device().make_pipeline(&whole_shader(code)?, "main_vs", "custom_ps", Format::Bgra8, true)
    }

    /// Fills quad `c.first`. When `reach` isn't negative the shader gets a copy of what's behind it and that far around.
    pub(super) fn draw_custom(
        &mut self,
        scene: &Scene,
        shader: ShaderId,
        mut c: Constants,
        reach: f32,
    ) -> Result<(), Error> {
        if self.is_unseen() {
            return Ok(());
        }
        let Some(i) = self.shader_index(shader) else {
            self.frame.drawn.needs_shader += 1;
            return Ok(());
        };
        if self.shaders[i].pipeline.is_none() {
            self.shaders[i].pipeline = Some(self.custom_pipeline(&self.shaders[i].code)?);
        }
        let mut pool = None;
        if reach >= 0.0 {
            if self.blur_code.is_empty() {
                self.frame.drawn.needs_blur += 1;
                return Ok(());
            }
            let Some(under) = self.copy_behind(scene, &scene.quads[c.first as usize], reach)? else { return Ok(()) };
            pool = Some(under.shown.pool);
            c.pad[2] = self.next_data() as f32;
            self.add_source(under);
            self.bind_layer(None);
            self.use_pooled(under.shown.pool);
        }
        self.painter().set_pipeline(self.shaders[i].pipeline.as_ref().expect("it was just made"));
        self.set_constants(c);
        self.draw(4, 1);
        self.set_main_pipeline();
        if let Some(pool) = pool {
            self.pooled_mut(pool).busy = false;
        }
        Ok(())
    }
}

// ---- The text around it ----

/// Everything Metal compiles for an app's shader.
pub(super) fn whole_shader(app: &str) -> Result<String, Error> {
    let read = reading_params(app)?;
    let (before, after) = CUSTOM_TAIL
        .split_once("    //@ u.name = numbers(0).x; ..\n")
        .ok_or(Error::new("custom_tail.metal has no line for the numbers"))?;
    // `struct Params` has to exist for the reading, also when the app has no numbers
    let params = if app.contains("struct Params") { "" } else { "struct Params {};\n" };
    Ok([COMMON, CUSTOM_HEAD, params, app, before, &read, after].concat())
}

/// Lines that fill `struct Params`, placed as `ox shader` does: in order, no field across a multiple of 4.
pub(super) fn reading_params(app: &str) -> Result<String, Error> {
    let text = without_comments(app);
    let mut out = String::new();
    let Some((_, rest)) = text.split_once("struct Params") else { return Ok(out) };
    let (_, rest) = rest.split_once('{').ok_or(Error::new("struct Params has no {"))?;
    let (body, _) = rest.split_once('}').ok_or(Error::new("struct Params has no }"))?;
    let mut at = 0;
    for field in body.split(';').map(str::trim).filter(|f| !f.is_empty()) {
        let (kind, names) =
            field.split_once(' ').ok_or_else(|| Error::new(format!("can't read `{field}` in struct Params")))?;
        let floats = match kind.trim() {
            "float" => 1,
            "float2" => 2,
            "float3" => 3,
            "float4" | "Color" => 4,
            other => {
                let what = format!("{other} in struct Params: only float, float2, float3, float4 and Color");
                return Err(Error::new(what));
            }
        };
        for name in names.split(',').map(str::trim) {
            if at % 4 + floats > 4 {
                at = (at / 4 + 1) * 4;
            }
            if name.contains('[') {
                let what = format!("{name} in struct Params: a list goes into the `values` of p.shader");
                return Err(Error::new(what));
            }
            let places = &"xyzw"[at % 4..at % 4 + floats];
            writeln!(out, "    u.{name} = numbers({}).{places};", at / 4).expect("a String takes everything");
            at += floats;
        }
    }
    Ok(out)
}

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 1);
    for line in text.split('\n') {
        out.push_str(line.split_once("//").map_or(line, |(code, _)| code));
        out.push('\n');
    }
    out
}
