//! `oxblood-pictures FOLDER [software]` draws the pictures, `oxblood-pictures measure [software]` measures, and on Windows
//! `oxblood-pictures window [software]` shows a small window for a second or two, without the focus.

#[cfg(any(target_os = "linux", windows))]
mod measure;
#[cfg(windows)]
mod window;

#[cfg(any(target_os = "linux", windows))]
fn main() -> std::process::ExitCode {
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or_else(|| ".".into());
    let card = if args.next().as_deref() == Some("software") { measure::NO_CARD } else { Default::default() };
    #[cfg(all(target_os = "linux", not(oxblood_pretend)))]
    let draw_all = linux::draw_all;
    #[cfg(windows)]
    let draw_all = |what: &std::path::Path, card| {
        if what == "window" { window::try_window(card).map_err(Into::into) } else { win::draw_all(what, card) }
    };
    // The renderer for macOS, see oxblood-mac/pretend/run.sh
    #[cfg(oxblood_pretend)]
    let draw_all = |folder: &std::path::Path, _| mac::draw_all(folder);
    let done = if what == "measure" { measure::measure(card) } else { draw_all(what.as_ref(), card) };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// `oxblood-pictures FOLDER` draws the pictures.
#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    match mac::draw_all(folder.as_ref()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(any(target_os = "macos", oxblood_pretend))]
mod mac {
    use std::error::Error;
    use std::path::Path;

    use oxblood_mac::metal::{Gpu, Options};
    use oxblood_pictures::{PANE, RINGS, pages};

    pub(crate) fn draw_all(folder: &Path) -> Result<(), Box<dyn Error>> {
        #[cfg(target_os = "macos")]
        let fonts = oxblood_mac::coretext::SystemFonts::new();
        #[cfg(not(target_os = "macos"))]
        let fonts = oxblood_linux::fonts::SystemFonts::open()?;
        let mut gpu = Gpu::headless(64, 64, Options { debug: true, timing: true, ..Options::default() })?;
        gpu.use_blur();
        gpu.use_images();
        let rings = gpu.add_shader(RINGS.metal);
        let pane = gpu.add_shader(PANE.metal);
        for p in pages(rings, pane, &fonts) {
            let d = gpu.render(&p.scene)?;
            let (w, h) = gpu.size();
            let picture = oxblood_drive::png::encode(w, h, &gpu.read_back()?);
            let path = folder.join(p.name).with_extension("png");
            std::fs::write(&path, picture).map_err(|e| format!("writing {} failed: {e}", path.display()))?;
            eprintln!("{}: {} draws, lost {}, {} ms", p.name, d.draws, d.lost, gpu.gpu_ms());
        }
        for m in gpu.messages() {
            eprintln!("{m}");
        }
        Ok(())
    }
}

#[cfg(windows)]
mod win {
    use std::error::Error;
    use std::path::Path;

    use oxblood_pictures::{PANE, RINGS, pages};
    use oxblood_win::d3d12::{Card, Gpu, Options};
    use oxblood_win::dwrite::SystemFonts;

    pub(crate) fn draw_all(folder: &Path, card: Card) -> Result<(), Box<dyn Error>> {
        let fonts = SystemFonts::open()?;
        let mut gpu = Gpu::headless(64, 64, Options { card, debug: true, timing: true })?;
        gpu.use_blur();
        gpu.use_images();
        let rings = gpu.add_shader(RINGS.dxil);
        let pane = gpu.add_shader(PANE.dxil);
        for p in pages(rings, pane, &fonts) {
            let d = gpu.render(&p.scene)?;
            let (w, h) = gpu.size();
            let picture = oxblood_drive::png::encode(w, h, &gpu.read_back()?);
            let path = folder.join(p.name).with_extension("png");
            std::fs::write(&path, picture).map_err(|e| format!("writing {} failed: {e}", path.display()))?;
            eprintln!("{}: {} draws, lost {}, without blur {}", p.name, d.draws, d.lost, d.needs_blur);
        }
        for m in gpu.messages() {
            eprintln!("{m}");
        }
        Ok(())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn main() {
    eprintln!("There's no renderer for this system here yet.");
}

#[cfg(target_os = "linux")]
#[cfg_attr(oxblood_pretend, expect(dead_code, reason = "the renderer for macOS draws the pictures"))]
mod linux {
    use std::error::Error;
    use std::path::Path;

    use oxblood_linux::fonts::SystemFonts;
    use oxblood_linux::vulkan::{Card, Gpu, Options};
    use oxblood_pictures::{PANE, RINGS, pages};

    pub(crate) fn draw_all(folder: &Path, card: Card) -> Result<(), Box<dyn Error>> {
        let fonts = SystemFonts::open()?;
        let mut gpu = Gpu::headless(64, 64, Options { card, debug: true, timing: true })?;
        gpu.use_blur();
        gpu.use_images();
        eprintln!("on {}, checked {}", gpu.card_name(), gpu.is_checked());
        let rings = gpu.add_shader(RINGS.spirv);
        let pane = gpu.add_shader(PANE.spirv);
        for p in pages(rings, pane, &fonts) {
            let d = gpu.render(&p.scene)?;
            let (w, h) = gpu.size();
            let picture = oxblood_drive::png::encode(w, h, &gpu.read_back()?);
            let path = folder.join(p.name).with_extension("png");
            std::fs::write(&path, picture).map_err(|e| format!("writing {} failed: {e}", path.display()))?;
            eprintln!("{}: {} draws, lost {}, without blur {}", p.name, d.draws, d.lost, d.needs_blur);
        }
        for m in gpu.messages() {
            eprintln!("{m}");
        }
        Ok(())
    }
}
