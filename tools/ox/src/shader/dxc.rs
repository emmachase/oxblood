//! Running dxc.

use std::{env, fs, io::ErrorKind, path::Path, process::Command};

use crate::args::{Trouble, fail, trouble_with};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Dxil,
    Spirv,
}

impl Target {
    pub(super) fn ending(self) -> &'static str {
        match self {
            Self::Dxil => "dxil",
            Self::Spirv => "spv",
        }
    }

    pub(super) fn for_ending(path: &Path) -> Option<Self> {
        [Self::Dxil, Self::Spirv].into_iter().find(|target| path.extension().is_some_and(|e| e == target.ending()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Vertex,
    Pixel,
}

impl Stage {
    /// The name of its function, which its profile begins with too
    pub(super) fn entry(self) -> &'static str {
        match self {
            Self::Vertex => "vs",
            Self::Pixel => "ps",
        }
    }
}

/// Compiles one function of a file. `include` is where oxblood's shaders are, and `work` a folder for what dxc writes.
pub(super) fn compile(
    file: &Path,
    include: &Path,
    work: &Path,
    stage: Stage,
    target: Target,
) -> Result<Vec<u8>, Trouble> {
    let out = work.join("compiled");
    let dxc = env::var_os("OXBLOOD_DXC").unwrap_or_else(|| "dxc".into());
    let mut command = Command::new(&dxc);
    command.args(["-nologo", "-T", &format!("{}_6_0", stage.entry()), "-E", stage.entry()]);
    command.args(["-O3", "-HV", "2021", "-WX", "-I"]).arg(include).arg("-Fo").arg(&out);
    match target {
        Target::Dxil => {
            command.args(["-Qstrip_debug", "-Qstrip_reflect"]);
        }
        Target::Spirv => {
            command.args(["-spirv", "-fspv-target-env=vulkan1.2"]);
            if stage == Stage::Vertex {
                command.arg("-fvk-invert-y");
            }
        }
    }
    let done = match command.arg(file).output() {
        Ok(done) => done,
        Err(e) if e.kind() == ErrorKind::NotFound => fail!(
            "there's no {}. Get dxc from https://github.com/microsoft/DirectXShaderCompiler/releases and put it on the \
             PATH, or its path into OXBLOOD_DXC. The one in the Windows SDK can't write SPIR-V",
            dxc.display()
        ),
        Err(e) => fail!("can't run {}: {e}", dxc.display()),
    };
    if !done.status.success() {
        fail!("{}", String::from_utf8_lossy(&done.stderr));
    }
    fs::read(&out).map_err(trouble_with(&out.display().to_string()))
}
