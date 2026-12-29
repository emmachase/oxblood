//! `ox shader`: from HLSL to what each system wants. DXIL for Direct3D and SPIR-V for Vulkan come from Microsoft's `dxc`.
//! Metal gets the text itself, which `oxblood-mac` compiles when the app runs.

mod dxc;
mod params;
#[cfg(test)]
mod tests;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
};

use crate::args::{Trouble, fail, trouble_with};
use dxc::{Stage, Target, compile};
use params::{Param, params_of, read_params, rust_params};

const USAGE: &str = "\
ox shader <file.hlsl> [crate]         file.dxil, file.spv and file.rs next to it
ox shader <file.hlsl> --to <out.spv>  only the bytes, or out.dxil
ox shader --own [folder]              oxblood's own shaders, in a checkout of it";

/// What an app's shader is put into, and what that includes.
const FRAME: &str = include_str!("../../../shaders/custom.hlsl");
const COMMON: &str = include_str!("../../../shaders/common.hlsl");

/// Which functions of oxblood's own shaders are used, and whether Vulkan has them. Smaller pictures draw the same triangle
/// as a blur, and a blur that grows is drawn like any quad. Only Windows has the frame.
const OWN: [(&str, &[Stage], bool); 5] = [
    ("main", &[Stage::Vertex, Stage::Pixel], true),
    ("blur", &[Stage::Vertex, Stage::Pixel], true),
    ("grow", &[Stage::Pixel], true),
    ("mips", &[Stage::Pixel], true),
    ("frame", &[Stage::Pixel], false),
];

pub(crate) fn shader(words: &[String]) -> Result<String, Trouble> {
    match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--own"] => own(Path::new(".")),
        ["--own", root] => own(Path::new(root)),
        [file, "--to", to] if !file.starts_with('-') => only_bytes(Path::new(file), Path::new(to)),
        [file] if !file.starts_with('-') => custom(Path::new(file), "oxblood"),
        [file, krate] if !file.starts_with('-') && !krate.starts_with('-') => custom(Path::new(file), krate),
        _ => fail!("{USAGE}"),
    }
}

fn own(root: &Path) -> Result<String, Trouble> {
    let sources = root.join("shaders");
    if !sources.join("main.hlsl").is_file() {
        fail!("there's no shaders/main.hlsl in {}. Say where oxblood is: ox shader --own <folder>", root.display());
    }
    let work = WorkFolder::new()?;
    let mut count = 0;
    for (target, to) in [(Target::Dxil, "oxblood-win/shaders"), (Target::Spirv, "oxblood-linux/shaders")] {
        for (name, stages, everywhere) in OWN {
            if target == Target::Spirv && !everywhere {
                continue;
            }
            for &stage in stages {
                let bytes = compile(&sources.join(format!("{name}.hlsl")), &sources, &work.0, stage, target)?;
                write(&root.join(to).join(format!("{name}_{}.{}", stage.entry(), target.ending())), &bytes)?;
                count += 1;
            }
        }
    }
    Ok(format!("wrote {count} files"))
}

/// Compiles an app's shader into files next to it.
fn custom(file: &Path, krate: &str) -> Result<String, Trouble> {
    let app = AppShader::read(file)?;
    // Both first, so that one that's wrong leaves the old files as they are
    let dxil = app.compile(Target::Dxil)?;
    let spirv = app.compile(Target::Spirv)?;
    write(&file.with_extension(Target::Dxil.ending()), &dxil)?;
    write(&file.with_extension(Target::Spirv.ending()), &spirv)?;
    let to = file.with_extension("rs");
    write(&to, module(&app.stem, krate, &app.params).as_bytes())?;
    Ok(format!("wrote {}", to.display()))
}

/// For changing a shader of a running app, which hands the bytes to its renderer's `replace_shader`. The numbers in
/// `struct Params` have to stay the same.
fn only_bytes(file: &Path, to: &Path) -> Result<String, Trouble> {
    let Some(target) = Target::for_ending(to) else { fail!("{} has to end with .dxil or .spv", to.display()) };
    write(to, &AppShader::read(file)?.compile(target)?)?;
    Ok(format!("wrote {}", to.display()))
}

struct AppShader {
    /// The file's name without its ending
    stem: String,
    params: Vec<Param>,
    /// The whole shader, with what's around the app's part
    whole: String,
}

impl AppShader {
    fn read(file: &Path) -> Result<Self, Trouble> {
        let name = file.display().to_string();
        let source = String::from_utf8(fs::read(file).map_err(trouble_with(&name))?);
        let Ok(source) = source else { fail!("{name} isn't UTF-8") };
        let params = params_of(&source)?;
        let whole = wrap(FRAME, &source, &name, &params);
        let Some(stem) = file.file_stem().and_then(|stem| stem.to_str()) else { fail!("{name} has no name") };
        if !stem.starts_with(|c: char| c.is_ascii_alphabetic())
            || !stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            fail!("{stem} becomes a name in Rust, so it takes only letters, digits, - and _");
        }
        Ok(Self { stem: stem.into(), params, whole })
    }

    fn compile(&self, target: Target) -> Result<Vec<u8>, Trouble> {
        let work = WorkFolder::new()?;
        write(&work.0.join("common.hlsl"), COMMON.as_bytes())?;
        let whole = work.0.join("whole.hlsl");
        write(&whole, self.whole.as_bytes())?;
        compile(&whole, &work.0, &work.0, Stage::Pixel, target)
    }
}

/// Puts an app's shader into shaders/custom.hlsl.
fn wrap(frame: &str, source: &str, file: &str, params: &[Param]) -> String {
    let mut out = String::new();
    for (i, line) in frame.lines().enumerate() {
        let what = line.trim();
        if what.starts_with("//@ the app's file") {
            // What dxc says about it then names the app's file and its lines
            let file = file.replace('\\', "/");
            let none = if params.is_empty() { "struct Params { float none; };\n" } else { "" };
            out += &format!("typedef float4 Color;\n{none}#line 1 \"{file}\"\n{source}\n");
            out += &format!("#line {} \"custom.hlsl\"\n", i + 2);
        } else if what.starts_with("//@ u.name") {
            out += &read_params(params);
        } else {
            out += line;
            out += "\n";
        }
    }
    out
}

/// The Rust file for an app's shader.
fn module(stem: &str, krate: &str, params: &[Param]) -> String {
    let upper = stem.to_uppercase().replace('-', "_");
    let mut used = vec!["Shader"];
    used.extend(params.iter().filter_map(|param| param.kind.imported()));
    used.sort_unstable();
    used.dedup();
    let used = if let [one] = used[..] { one.into() } else { format!("{{{}}}", used.join(", ")) };
    let mut out = format!(
        "\
// Made by `ox shader {stem}.hlsl`, don't edit.

use {krate}::{used};

/// The shader in {stem}.hlsl. Hand it to the window once for a `ShaderId`.
#[rustfmt::skip]
pub static {upper}: Shader = Shader {{
    spirv: include_bytes!(\"{stem}.spv\"),
    dxil: include_bytes!(\"{stem}.dxil\"),
    metal: include_str!(\"{stem}.hlsl\"),
}};
"
    );
    if !params.is_empty() {
        out += "\n";
        out += &rust_params(&camel(stem), &format!("{stem}.hlsl"), params);
    }
    out
}

/// `soft-glow` becomes `SoftGlow`
fn camel(name: &str) -> String {
    name.split(['-', '_'])
        .filter_map(|part| part.split_at_checked(1))
        .map(|(first, rest)| first.to_uppercase() + rest)
        .collect()
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Trouble> {
    fs::write(path, bytes).map_err(trouble_with(&path.display().to_string()))
}

/// A folder for what's in between. It goes also when the shader is wrong, which is usual while someone works on it.
struct WorkFolder(PathBuf);

impl WorkFolder {
    fn new() -> Result<Self, Trouble> {
        let path = env::temp_dir().join(format!("ox-shader-{}", process::id()));
        fs::create_dir_all(&path).map_err(trouble_with(&path.display().to_string()))?;
        Ok(Self(path))
    }
}

impl Drop for WorkFolder {
    fn drop(&mut self) {
        // Nothing depends on it, and the system empties the folder around it
        let _ = fs::remove_dir_all(&self.0);
    }
}
