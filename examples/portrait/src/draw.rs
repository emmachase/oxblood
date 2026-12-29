use std::{error::Error, fs};

use oxblood as ox;
use oxblood::{Outcome, Theme, Ui, vec2};
use oxblood_drive::png;
use oxblood_linux::vulkan::{Gpu, Options};

use crate::view::{App, view};

const W: f32 = 960.0;
const H: f32 = 620.0;

/// Plays `secs` seconds at 60 frames each and writes the last one to `path`.
pub fn draw(path: &str, secs: f64, scale: f32, light: bool) -> Result<(), Box<dyn Error>> {
    let mut app = App::default();
    let mut ui = Ui::new(ox::fonts());
    ui.size = vec2(W, H);
    ui.scale = scale;
    if light {
        ui.theme = Theme::light();
    }
    let options = Options { debug: true, ..Options::default() };
    let mut gpu = Gpu::headless((W * scale) as u32, (H * scale) as u32, options)?;
    let last = (secs * 60.0) as u64;
    for i in 0..=last {
        loop {
            ui.begin(Vec::new(), i as f64 / 60.0);
            view(&mut app, &mut ui);
            if ui.finish() == Outcome::Painted {
                break;
            }
        }
        if ui.scene.same {
            continue;
        }
        let drawn = gpu.render(&ui.scene)?;
        if i == 0 || i == last {
            eprintln!("frame {i}: {} nodes, {} quads, {} draws", ui.nodes.len(), ui.scene.quads.len(), drawn.draws);
        }
        ui.sent();
    }
    let pixels = gpu.read_back()?;
    let (w, h) = gpu.size();
    fs::write(path, png::encode(w, h, &pixels)).map_err(|e| format!("writing {path} failed: {e}"))?;
    for message in gpu.messages() {
        eprintln!("{message}");
    }
    Ok(())
}
