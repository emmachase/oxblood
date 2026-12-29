//! The overlay of a drag against what Windows draws, as far as that goes without a window on the screen.

use super::super::tests::{assert_quiet, page, testing};
use super::decor::{commonest, solve_pixel, unit};
use super::shadow::{Blurs, Shadow};
use super::*;

const FRAME_W: i32 = 140;
const FRAME_H: i32 = 120;

fn shadow(key: TileKey) -> Shadow {
    Blurs::new(key).shadow(key)
}

#[test]
fn the_shadow_is_the_one_windows_draws() {
    let s = shadow(TileKey { dpi: 192, round: true, dark: true });
    // Alpha at the bottom left of a frame of 1004 by 660, from Windows 11's own picture of it
    for (x, up, seen) in [
        (0, 0, 92.0),
        (1, 0, 94.0),
        (2, 0, 96.0),
        (4, 0, 99.0),
        (8, 0, 106.0),
        (0, 1, 92.0),
        (1, 1, 95.0),
        (4, 1, 99.0),
        (0, 2, 93.0),
        (4, 2, 100.0),
        (0, 5, 95.0),
        (1, 5, 97.0),
    ] {
        let a = s.at(x, 659 - up, 1004, 660) * 255.0;
        assert!((a - seen).abs() < 1.5, "{x}, {up}: {a}, not {seen}");
    }
    // Only one quarter of it is worked out
    for (x, y) in [(0, 0), (5, 1), (40, 9), (1, 60)] {
        assert_eq!(s.at(x, y, 1004, 660), s.at(1003 - x, y, 1004, 660));
    }
    // It ends before the tile does
    assert!(s.at(-s.tile.l, 300, 1004, 660) < 0.01);
    assert!(s.at(500, -s.tile.t, 1004, 660) < 0.01);
    assert_eq!(s.at(-s.tile.l - 1, 300, 1004, 660), 0.0);
}

#[test]
fn a_shadow_made_over_for_dark_light_or_another_scale_is_like_a_new_one() {
    let key = |dpi, round, dark| TileKey { dpi, round, dark };
    let mut blurs = Blurs::new(key(96, true, true));
    for key in [key(96, true, false), key(96, true, true), key(120, true, true), key(120, false, true)] {
        assert!(blurs.shadow(key).alphas == shadow(key).alphas, "{key:?}");
    }
}

#[test]
fn a_pixel_tells_how_much_of_it_is_line_and_how_much_content() {
    let line = [0.2, 0.2, 0.25, 0.6];
    let under = [0.8, 0.1, 0.3];
    for (b, q) in [(0.0, 1.0), (1.0, 0.0), (0.7, 0.3), (0.2, 0.0)] {
        let f = [0, 1, 2, 3].map(|i| line[i] * b + if i < 3 { under[i] } else { 1.0 } * q);
        let (w, rest) = solve_pixel(f, line, under);
        assert!((w[0] - b).abs() < 0.001 && (w[1] - q).abs() < 0.001);
        assert!(rest.iter().all(|r| r.abs() < 0.001));
    }
    // What neither explains is kept
    let (_, rest) = solve_pixel([1.0; 4], line, [0.0; 3]);
    assert!(rest[0] > 0.5);
}

#[test]
fn a_bars_color_is_the_one_theres_most_of() {
    assert_eq!(commonest(&mut [3, 9, 9, 1, 9, 3]), 9);
    assert_eq!(commonest(&mut [7]), 7);
}

/// How much a square with round corners covers of a pixel, a made-up window's shape
fn shape_at(x: i32, y: i32, from: f32, r: f32) -> f32 {
    let w = FRAME_W as f32 - 2.0 * from;
    let h = FRAME_H as f32 - 2.0 * from;
    let px = (x as f32 + 0.5 - from - w / 2.0).abs() - (w / 2.0 - r);
    let py = (y as f32 + 0.5 - from - h / 2.0).abs() - (h / 2.0 - r);
    let d = (px.max(0.0) * px.max(0.0) + py.max(0.0) * py.max(0.0)).sqrt() + px.max(py).min(0.0) - r;
    unit(0.5 - d)
}

/// A pixel of it as Windows would show it, RGBA. The inside is `under`.
fn window_at(s: &Shadow, x: i32, y: i32, under: [f32; 3]) -> [f32; 4] {
    let s = s.at(x, y, FRAME_W, FRAME_H);
    let outer = shape_at(x, y, 0.0, 16.0);
    let q = shape_at(x, y, 2.0, 14.0).min(outer);
    let b = outer - q;
    let a = 0.5 * b + q;
    let [red, green, blue] = under.map(|under| 0.2 * b + under * q);
    [red, green, blue, a + s * (1.0 - a)]
}

fn as_bgra(c: [f32; 4]) -> u32 {
    let [r, g, b, a] = c.map(|part| (part * 255.0 + 0.5) as u32);
    (a << 24) | (r << 16) | (g << 8) | b
}

/// Draws a made-up window from its own picture and compares, at the size it was seen in.
#[test]
fn the_overlay_looks_like_the_window() -> Result<(), Failed> {
    let inset = Box32 { l: 2, t: 2, r: 2, b: 2 };
    let mut gpu = Gpu::headless(1, 1, testing())?;
    gpu.render(&page((FRAME_W - 4) as u32, (FRAME_H - 4) as u32, 0xcc3344))?;
    let under = [0.8, 0.2, 0.26666668];
    let shadow = shadow(TileKey { dpi: 192, round: true, dark: false });

    // Its picture, rows as the helper gives them
    let corner = corner_side(FRAME_W, FRAME_H, inset, 192);
    let rows = (0..corner).chain(FRAME_H - corner..FRAME_H).chain([FRAME_H / 2]);
    let shown: Vec<u32> = rows
        .flat_map(|y| (0..FRAME_W).map(move |x| (x, y)))
        .map(|(x, y)| as_bgra(window_at(&shadow, x, y, under)))
        .collect();
    let seen = WindowPicture { pixels: &shown, w: FRAME_W, h: FRAME_H, top: corner, bottom: corner, shadow: &shadow };
    let (low, high) = gpu.copy_last_frame(inset, corner)?;
    gpu.overlay.decor = Decor::new(&seen, inset, corner, &low, &high, None).expect("a picture that's understood");

    // A texture in place of the overlay's buffer
    let (w, h) = (400, 420);
    gpu.begin_commands()?;
    gpu.make_frame_pipeline()?;
    gpu.set_tile(shadow.tile, &shadow.alphas)?;
    gpu.put_numbers(&gpu.overlay.decor.numbers(shadow.tile, BarPlace::default(), 0))?;
    gpu.overlay.w = w;
    gpu.overlay.h = h;
    let mut buffer = gpu.make_texture(w, h, 1, d3d::BGRA8, true)?;
    gpu.device().barrier(&buffer.object, State::TARGET, State::PRESENT);
    buffer.state = State::PRESENT;
    gpu.overlay.buffers.push(buffer);
    gpu.overlay.place = DragPlace {
        desktop: Box32 { l: -50, t: 10, r: 350, b: 430 },
        inside: Box32 { l: 90, t: 82, r: 226, b: 198 },
        insets: inset,
        dpi: 192,
        ..DragPlace::default()
    };
    gpu.draw_overlay(true)?;
    gpu.submit()?;
    gpu.wait_idle()?;
    gpu.targets = std::mem::take(&mut gpu.overlay.buffers);
    (gpu.w, gpu.h, gpu.drawn) = (w, h, 0);
    let pixels = gpu.read_back()?;
    assert_quiet(&mut gpu);

    // The frame begins at 138, 70 in it
    for (i, got) in (0..).zip(pixels.as_chunks::<4>().0) {
        let (x, y) = (i % w as i32 - 138, i / w as i32 - 70);
        let within = (0..FRAME_W).contains(&x) && (0..FRAME_H).contains(&y);
        let should =
            if within { window_at(&shadow, x, y, under) } else { [0.0, 0.0, 0.0, shadow.at(x, y, FRAME_W, FRAME_H)] };
        for (got, should) in got.iter().zip(should) {
            assert!((f32::from(*got) - should * 255.0).abs() <= 2.5, "{x}, {y}: {got}, not {}", should * 255.0);
        }
    }
    Ok(())
}
