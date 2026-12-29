//! Pixel shaders of the app.

use std::borrow::Cow;

use oxblood_core::{Scene, ShaderId};

use super::api as dx;
use super::gpu::{AppShader, Garbage};
use super::render::Constants;
use super::shaders::MAIN_VS;
use super::{Failed, Gpu};

impl Gpu {
    /// Takes a shader compiled to DXIL, see [`Shader::dxil`](oxblood_core::Shader). Its pipeline is made when it's drawn
    /// first.
    pub fn add_shader(&mut self, dxil: impl Into<Cow<'static, [u8]>>) -> ShaderId {
        self.shaders.push(AppShader { code: dxil.into(), pipeline: None });
        ShaderId { n: self.shaders.len() as u32 }
    }

    /// Changes a shader that is in use, while developing. The old one stays if the new one doesn't work.
    pub fn replace_shader(&mut self, id: ShaderId, dxil: impl Into<Cow<'static, [u8]>>) -> Result<(), Failed> {
        let Some(i) = self.shader_index(id) else { return Ok(()) };
        if self.device.is_none() && !self.come_back()? {
            return Err(Failed { code: dx::REMOVED, what: "making the device again" });
        }
        let code = dxil.into();
        let pipeline = Some(self.device().make_pipeline(MAIN_VS, &code, dx::BGRA8, dx::OVER)?);
        let old = std::mem::replace(&mut self.shaders[i], AppShader { code, pipeline });
        if let Some(old) = old.pipeline {
            self.retire(Garbage::Pipeline { _object: old });
        }
        Ok(())
    }

    fn shader_index(&self, id: ShaderId) -> Option<usize> {
        (id.n as usize).checked_sub(1).filter(|&i| i < self.shaders.len())
    }

    /// Fills quad `c.first`. When `reach` isn't negative the shader gets a copy of what's behind it and that far around.
    pub(super) fn draw_custom(
        &mut self,
        scene: &Scene,
        shader: ShaderId,
        mut c: Constants,
        reach: f32,
    ) -> Result<(), Failed> {
        if self.is_unseen() {
            return Ok(());
        }
        let Some(i) = self.shader_index(shader) else {
            self.frame.drawn.needs_shader += 1;
            return Ok(());
        };
        if self.shaders[i].pipeline.is_none() {
            let made = self.device().make_pipeline(MAIN_VS, &self.shaders[i].code, dx::BGRA8, dx::OVER)?;
            self.shaders[i].pipeline = Some(made);
        }
        let mut pool = None;
        if reach >= 0.0 {
            if self.blur_ps.is_empty() {
                self.frame.drawn.needs_blur += 1;
                return Ok(());
            }
            let Some(under) = self.copy_behind(scene, &scene.quads[c.first as usize], reach)? else { return Ok(()) };
            pool = Some(under.shown.pool);
            c.pad[2] = self.next_data() as f32;
            self.add_source(under);
            self.bind_layer();
        }
        self.device().set_pipeline(self.shaders[i].pipeline.as_ref());
        self.device().set_constants(&c);
        self.draw(4, 1);
        self.device().set_pipeline(self.pipelines.main.as_ref());
        if let Some(pool) = pool {
            self.pool[pool].busy = false;
        }
        Ok(())
    }
}
