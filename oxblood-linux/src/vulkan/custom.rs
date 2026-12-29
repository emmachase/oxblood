//! Pixel shaders of the app.

use std::borrow::Cow;

use oxblood_core::{Scene, ShaderId};

use super::api as vk;
use super::gpu::{AppShader, Garbage};
use super::render::Constants;
use super::shaders::MAIN_VS;
use super::{Error, Gpu};

impl Gpu {
    /// Takes a shader compiled to SPIR-V, see [`Shader::spirv`](oxblood_core::Shader). Its pipeline is made when it's
    /// drawn first.
    pub fn add_shader(&mut self, spirv: impl Into<Cow<'static, [u8]>>) -> ShaderId {
        self.shaders.push(AppShader { code: spirv.into(), pipeline: vk::Pipeline::NULL });
        ShaderId { n: self.shaders.len() as u32 }
    }

    /// Changes a shader that is in use, while developing. The old one stays if the new one doesn't work.
    pub fn replace_shader(&mut self, id: ShaderId, spirv: impl Into<Cow<'static, [u8]>>) -> Result<(), Error> {
        let Some(i) = self.shader_index(id) else { return Ok(()) };
        if self.device.is_none() {
            self.come_back()?;
        }
        let code = spirv.into();
        let pipeline = self.make_pipeline(MAIN_VS, &code, self.format, vk::OVER)?;
        let old = std::mem::replace(&mut self.shaders[i], AppShader { code, pipeline });
        if old.pipeline != vk::Pipeline::NULL {
            self.retire(Garbage::Pipeline(old.pipeline));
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
    ) -> Result<(), Error> {
        if self.is_unseen() {
            return Ok(());
        }
        let Some(i) = self.shader_index(shader) else {
            self.frame.drawn.needs_shader += 1;
            return Ok(());
        };
        if self.shaders[i].pipeline == vk::Pipeline::NULL {
            self.shaders[i].pipeline = self.make_pipeline(MAIN_VS, &self.shaders[i].code, self.format, vk::OVER)?;
        }
        let mut pool = None;
        // A window whose images shaders can't read has nothing behind
        if reach >= 0.0 && (self.top_layer().pool.is_some() || self.swap.readable) {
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
        self.set_pipeline(self.shaders[i].pipeline);
        self.set_constants(&c);
        self.draw(4, 1);
        self.set_pipeline(self.pipelines.main);
        if let Some(pool) = pool {
            self.layers[pool].busy = false;
        }
        Ok(())
    }
}
