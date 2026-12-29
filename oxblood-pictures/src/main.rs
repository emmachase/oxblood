//! `oxblood-pictures FOLDER [software]` draws the pictures, `oxblood-pictures measure [software]` measures.

#[cfg(target_os = "linux")]
mod measure;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or_else(|| ".".into());
    let card = if args.next().as_deref() == Some("software") { linux::Card::Software } else { linux::Card::Display };
    let done = if what == "measure" { measure::measure(card) } else { linux::draw_all(what.as_ref(), card) };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("There's no renderer for this system here yet.");
}

#[cfg(target_os = "linux")]
mod linux {
    use std::error::Error;
    use std::path::Path;

    use oxblood_linux::fonts::SystemFonts;
    pub(crate) use oxblood_linux::vulkan::Card;
    use oxblood_linux::vulkan::{Gpu, Options};
    use oxblood_pictures::{PANE, RINGS, pages};

    pub(crate) fn draw_all(folder: &Path, card: Card) -> Result<(), Box<dyn Error>> {
        let fonts = SystemFonts::open()?;
        let mut gpu = Gpu::headless(64, 64, Options { card, debug: true, timing: true })?;
        gpu.use_blur();
        gpu.use_images();
        eprintln!("on {}, checked {}", gpu.card_name, gpu.is_checked());
        let rings = gpu.add_shader(RINGS.spirv);
        let pane = gpu.add_shader(PANE.spirv);
        for p in pages(rings, pane, &fonts) {
            let d = gpu.render(&p.scene)?;
            let picture = oxblood_drive::png::encode(gpu.w, gpu.h, &gpu.read_back()?);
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
