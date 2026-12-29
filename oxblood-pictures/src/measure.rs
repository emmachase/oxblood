//! How long frames take, on the CPU and on the card.

use std::error::Error;
use std::time::Instant;

use oxblood_core::Scene;
#[cfg(target_os = "linux")]
use oxblood_linux::{
    fonts::SystemFonts,
    vulkan::{Card, Error as Failed, Gpu, Options},
};
use oxblood_pictures::{busy, busy_growing};
#[cfg(windows)]
use oxblood_win::{
    Failed,
    d3d12::{Card, Gpu, Options},
    dwrite::SystemFonts,
};

/// The renderer on the CPU
#[cfg(target_os = "linux")]
pub(crate) const NO_CARD: Card = Card::Software;
#[cfg(windows)]
pub(crate) const NO_CARD: Card = Card::Warp;

/// In milliseconds
struct Times {
    cpu: f32,
    least: f32,
    card: f32,
}

/// The middle of many frames
fn frames(gpu: &mut Gpu, mut s: Scene, n: usize) -> Result<Times, Failed> {
    let mut cpu = Vec::with_capacity(n);
    let mut card = Vec::with_capacity(n);
    for i in 0..n + 4 {
        // Never more than a frame ahead, or the wait for the card would be measured too
        gpu.finish()?;
        let start = Instant::now();
        gpu.render(&s)?;
        let took = start.elapsed().as_nanos() as f32 / 1e6;
        s.atlas.clear();
        s.images.clear();
        if i >= 4 {
            cpu.push(took);
            card.push(gpu.gpu_ms());
        }
    }
    cpu.sort_by(f32::total_cmp);
    card.sort_by(f32::total_cmp);
    Ok(Times { cpu: cpu[n / 2], least: cpu[0], card: card[n / 2] })
}

pub(crate) fn measure(card: Card) -> Result<(), Box<dyn Error>> {
    let (w, h) = (3840, 2160);
    let fonts = SystemFonts::open()?;
    let mut gpu = Gpu::headless(w, h, Options { card, debug: false, timing: true })?;
    gpu.use_blur();
    let slow = gpu.card() == NO_CARD;
    for count in [1000, 10000, 100000] {
        let t = frames(&mut gpu, busy(w, h, count, 0.0, &fonts), if slow { 20 } else { 200 })?;
        eprintln!("{count} quads: CPU {} ms (least {}), card {} ms", t.cpu, t.least, t.card);
    }
    for sigma in [2.0, 8.0, 20.0, 60.0] {
        let t = frames(&mut gpu, busy(w, h, 1000, sigma, &fonts), if slow { 5 } else { 100 })?;
        eprintln!("blur of {sigma} behind everything: CPU {} ms, card {} ms", t.cpu, t.card);
    }
    for (sigma, layer) in [(8.0, false), (20.0, false), (60.0, false), (60.0, true)] {
        let s = busy_growing(w, h, 1000, sigma, layer, &fonts);
        let t = frames(&mut gpu, s, if slow { 5 } else { 100 })?;
        let what = if layer { "in a kept layer" } else { "behind everything" };
        eprintln!("blur growing to {sigma} {what}: CPU {} ms, card {} ms", t.cpu, t.card);
    }
    #[cfg(windows)]
    {
        let id = gpu.add_shader(oxblood_pictures::PANE.dxil);
        for values in [16, 100000] {
            let s = oxblood_pictures::busy_under_pane(w, h, 1000, id, values, &fonts);
            let t = frames(&mut gpu, s, if slow { 5 } else { 100 })?;
            let what = "a shader over everything that reads what's behind it";
            eprintln!("{what} and {values} values: CPU {} ms, card {} ms", t.cpu, t.card);
        }
    }
    Ok(())
}
