//! Draws without a window on the card there is, which may be Mesa's lavapipe, and compares with numbers from the CPU.

use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};

use oxblood_core::{Affine, Clip, ImageChange, ImageId, Quad, Rect, Scene, ShaderId, Shape, Step, rect, rgb};

use super::api as vk;
use super::blur::{blur_plan, blur_variance};
use super::device::card_points;
use super::image::premultiply;
use super::memory::{Span, give_span, take_span};
use super::render::{Constants, gamma_numbers};
use super::shaders::MAIN_PS;
use super::swap::{choose_alpha, choose_mode, choose_surface_format};
use super::*;

const TESTING: Options = Options { card: Card::Display, debug: true, timing: false };

type Tested = Result<(), Error>;

fn drawn_by(options: Options, scene: &Scene) -> Result<Vec<u8>, Error> {
    let mut gpu = Gpu::headless(scene.w, scene.h, options)?;
    gpu.use_blur();
    gpu.render(scene)?;
    let pixels = gpu.read_back()?;
    assert_quiet(&mut gpu);
    Ok(pixels)
}

fn assert_quiet(gpu: &mut Gpu) {
    assert_eq!(gpu.messages(), [""; 0]);
}

#[track_caller]
fn assert_close(what: &str, a: f32, b: f32, by: f32) {
    assert!((a - b).abs() <= by, "{what}: {a}, not {b}");
}

fn page(w: u32, h: u32, clear: u32) -> Scene {
    Scene {
        w,
        h,
        clear: rgb(clear),
        data: vec![[0.0; 4]],
        clips: vec![Clip::new(Rect::DEFAULT)],
        xforms: vec![Affine::DEFAULT],
        ..Scene::DEFAULT
    }
}

fn just(s: &mut Scene, q: Quad) {
    s.steps.push(Step::Quads { first: s.quads.len() as u32, count: 1 });
    s.quads.push(q);
}

fn plain(x: f32, y: f32, w: f32, h: f32, color: u32) -> Quad {
    Quad { color: rgb(color).pack(), ..Quad::new(rect(x, y, w, h)) }
}

fn layer(bounds: Rect, opacity: f32, blur: f32) -> Step {
    Step::Begin { bounds, opacity, blur, clip: 0, keep: 0, by: 0 }
}

/// Every pixel with its place
fn places(w: u32, h: u32) -> impl Iterator<Item = (u32, u32)> {
    (0..h).flat_map(move |y| (0..w).map(move |x| (x, y)))
}

/// Red of one pixel
fn red_at(pixels: &[u8], w: u32, x: u32, y: u32) -> i32 {
    pixels[((y * w + x) * 4) as usize].into()
}

/// How far red is from what it should be, at the worst pixel. `should` is from 0 to 255.
fn worst_red(pixels: &[u8], w: u32, h: u32, should: impl Fn(u32, u32) -> f32) -> f32 {
    places(w, h).map(|(x, y)| (red_at(pixels, w, x, y) as f32 - should(x, y)).abs()).fold(0.0, f32::max)
}

/// How much of a pixel is inside, from 0 to 255 by 64 points in it
fn coverage(x: u32, y: u32, inside: impl Fn(f32, f32) -> bool) -> f32 {
    let at = |i: u32| (x as f32 + ((i % 8) as f32 + 0.5) / 8.0, y as f32 + ((i / 8) as f32 + 0.5) / 8.0);
    let count = (0..64).map(at).filter(|&(x, y)| inside(x, y)).count();
    count as f32 * 255.0 / 64.0
}

/// How much of row `y` is inside a box with round corners: from, to
fn row_of(b: Rect, r: f32, y: f32) -> (f32, f32) {
    if y < b.y || y > b.bottom() {
        return (0.0, 0.0);
    }
    let into = (b.y + r - y).max(y - (b.bottom() - r)).max(0.0);
    let cut = r - (r * r - into * into).max(0.0).sqrt();
    (b.x + cut, b.right() - cut)
}

/// Coverage of a pixel by exact widths of 64 thin rows
fn corner_reference(b: Rect, r: f32, x: f32, y: f32) -> f32 {
    let row = |i: u32| {
        let (from, to) = row_of(b, r, y + (i as f32 + 0.5) / 64.0);
        (to.min(x + 1.0) - from.max(x)).max(0.0) / 64.0
    };
    (0..64).map(row).sum()
}

/// Abramowitz and Stegun 7.1.26, wrong by less than 2e-7
fn erf_of(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let y = 1.0
        - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592)
            * t
            * (0.0 - x * x).exp();
    if x < 0.0 { 0.0 - y } else { y }
}

/// The share of a Gaussian between two distances from its middle
fn share(a: f32, b: f32, sigma: f32) -> f64 {
    let k = std::f64::consts::FRAC_1_SQRT_2 / f64::from(sigma);
    0.5 * (erf_of(f64::from(b) * k) - erf_of(f64::from(a) * k))
}

/// The box blurred at a point: rows at most a twentieth of a sigma high, each exact in x
fn shadow_reference(cast: Rect, r: f32, sigma: f32, x: f32, y: f32) -> f32 {
    let rows = (cast.h / (sigma * 0.05).min(0.2)).ceil() as u32;
    let high = cast.h / rows as f32;
    let mut sum = 0.0;
    for i in 0..rows {
        let top = cast.y + i as f32 * high;
        if top - y > 5.0 * sigma || y - top - high > 5.0 * sigma {
            continue;
        }
        let (from, to) = row_of(cast, r, top + high * 0.5);
        sum += share(top - y, top + high - y, sigma) * share(from - x, to - x, sigma);
    }
    sum as f32
}

#[test]
fn round_corners_cover_what_they_should() -> Tested {
    for r in [1.0, 3.0, 8.0, 20.0] {
        let mut s = page(48, 48, 0x000000);
        let b = rect(4.0, 4.0, 40.0, 40.0);
        s.data.extend([[r; 4], [0.0; 4], [0.0; 4], [0.0; 4]]);
        just(&mut s, Quad { color: 0xffffffff, a: 1, flags: 1, ..Quad::new(b) });
        let got = drawn_by(TESTING, &s)?;
        let worst = worst_red(&got, 48, 48, |x, y| corner_reference(b, r, x as f32, y as f32) * 255.0);
        // A distance knows an edge only as straight and at a right angle
        assert_close(&format!("radius {r}"), worst, 0.0, 12.0);
    }
    Ok(())
}

/// Whether a point is in two circles that melt together, one `apart` from the other
fn in_drops(x: f32, y: f32, apart: f32) -> bool {
    let a = ((x - 26.0) * (x - 26.0) + (y - 26.0) * (y - 26.0)).sqrt() - 20.0;
    let b = ((x - 26.0 - apart) * (x - 26.0 - apart) + (y - 26.0) * (y - 26.0)).sqrt() - 14.0;
    let h = (24.0 - (a - b).abs()).max(0.0) / 24.0;
    a.min(b) - h * h * 6.0 <= 0.0
}

/// The neck between them gets thinner and tears where they're 46 apart.
#[test]
fn shapes_that_melt_have_clean_edges_also_where_they_tear() -> Tested {
    for apart in [30.0, 42.0, 45.0, 46.0, 47.0] {
        let mut s = page(96, 52, 0x000000);
        s.data.extend([
            [0.0, 0.0, 0.0, 0.0],
            [26.0, 26.0, 20.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 24.0, 0.0],
            [26.0 + apart, 26.0, 14.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
            // The shape is these two operations, with one white fill
            [0.0, 1.0, 2.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0, 1.0],
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
        ]);
        let all = Quad::new(rect(0.0, 0.0, 96.0, 52.0));
        just(&mut s, Quad { color: 0xffffffff, shape: Shape::Layers, a: 7, b: 10, c: 1, ..all });
        let got = drawn_by(TESTING, &s)?;
        let worst = worst_red(&got, 96, 52, |x, y| coverage(x, y, |x, y| in_drops(x, y, apart)));
        assert_close(&format!("{apart} apart"), worst, 0.0, 26.0);
    }
    Ok(())
}

/// Whether a point is on a line `half` to each side of a part of a circle with round ends, in turns from the right
fn on_arc(x: f32, y: f32, radius: f32, half: f32, start: f32, sweep: f32) -> bool {
    let turn = y.atan2(x) / TAU - start;
    if turn - turn.floor() <= sweep {
        return ((x * x + y * y).sqrt() - radius).abs() <= half;
    }
    [start, start + sweep].into_iter().any(|at| {
        let (ex, ey) = (x - radius * (at * TAU).cos(), y - radius * (at * TAU).sin());
        ex * ex + ey * ey <= half * half
    })
}

/// Any number of layers has the same edge as one, and that's the exact one.
#[test]
fn arcs_are_where_they_should_be_and_layers_dont_change_their_edge() -> Tested {
    for (start, sweep) in [(-0.25, 0.0002), (-0.25, 0.1), (0.1, 0.5), (0.3, 0.83), (0.0, 1.0)] {
        let drawn = |count: u32| {
            let mut s = page(80, 80, 0x000000);
            let middle: f32 = (start + sweep * 0.5) * TAU;
            let far: f32 = sweep * PI;
            s.data.extend([
                [6.0, 0.0, 0.0, 0.0],
                [40.0, 40.0, 26.0, 5.0],
                [middle.cos(), middle.sin(), far.cos(), far.sin().max(0.0)],
                [0.0, 1.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0],
            ]);
            for _ in 0..count {
                s.data.extend([[0.0; 4], [1.0; 4], [0.0; 4], [0.0; 4]]);
            }
            let all = Quad::new(rect(0.0, 0.0, 80.0, 80.0));
            just(&mut s, Quad { color: 0xffffffff, shape: Shape::Layers, a: 4, b: 7, c: count, ..all });
            drawn_by(TESTING, &s)
        };
        let first = drawn(1)?;
        let inside = |x: f32, y: f32| on_arc(x - 40.0, y - 40.0, 26.0, 5.0, start, sweep);
        let worst = worst_red(&first, 80, 80, |x, y| coverage(x, y, inside));
        assert_close(&format!("{sweep} from {start}"), worst, 0.0, 22.0);
        assert!(drawn(4)? == first);
    }
    Ok(())
}

/// A shadow in layers is the one of a box, outside and inside.
#[test]
fn shadows_in_layers_are_those_of_a_box() -> Tested {
    for inside in [false, true] {
        let drawn = |layers: bool| {
            let mut s = page(140, 120, 0x808080);
            let b = [40.0, 30.0, 60.0, 50.0];
            let radii = [20.0, 6.0, 14.0, 0.0];
            // Moved by 3 and 5, grown by 2, or for the hole made smaller by 2
            let by = if inside { -2.0 } else { 2.0 };
            let grown = [43.0 - by, 35.0 - by, 60.0 + 2.0 * by, 50.0 + 2.0 * by];
            let round = [20.0 + by, 6.0 + by, 14.0 + by, 0.0];
            s.data.extend([grown, round, [6.0, 0.0, 0.0, 0.0], b, radii]);
            let kind = if inside { 2.0 } else { 1.0 };
            s.data.extend([[0.0; 4], b, radii, [kind, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [3.0, 5.0, 6.0, 2.0]]);
            s.data.push([0.0; 4]);
            let whole = Quad::new(rect(0.0, 0.0, 140.0, 120.0));
            let shape = if inside { Shape::InnerShadow } else { Shape::Shadow };
            just(
                &mut s,
                if layers {
                    Quad { color: 0xffffffff, shape: Shape::Layers, a: 6, b: 9, c: 1, flags: 1, ..whole }
                } else {
                    Quad { color: 0xff000000, shape, a: 1, flags: 1, ..whole }
                },
            );
            drawn_by(TESTING, &s)
        };
        let worst = drawn(false)?.iter().zip(&drawn(true)?).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(worst <= Some(1), "inside {inside}: {worst:?}");
    }
    Ok(())
}

#[test]
fn shadows_are_the_blurred_box() -> Tested {
    for (sigma, r) in [(1.0, 14.0), (4.0, 14.0), (12.0, 14.0), (6.0, 0.0), (1.0, 40.0), (10.0, 40.0)] {
        let mut s = page(180, 160, 0x000000);
        let b = rect(40.0, 40.0, 100.0, 80.0);
        s.data.extend([[b.x, b.y, b.w, b.h], [r; 4], [sigma, 0.0, 0.0, 0.0]]);
        // Nothing is left out
        s.data.extend([[-900.0, -900.0, 1.0, 1.0], [0.0; 4]]);
        let all = Quad::new(rect(0.0, 0.0, 180.0, 160.0));
        just(&mut s, Quad { color: 0xffffffff, shape: Shape::Shadow, a: 1, flags: 1, ..all });
        let got = drawn_by(TESTING, &s)?;
        let off = |(i, j): (u32, u32)| {
            let (x, y) = (i * 5, j * 5);
            let should = shadow_reference(b, r, sigma, x as f32 + 0.5, y as f32 + 0.5) * 255.0;
            (red_at(&got, 180, x, y) as f32 - should).abs()
        };
        let worst = places(36, 32).map(off).fold(0.0, f32::max);
        assert_close(&format!("sigma {sigma}, radius {r}"), worst, 0.0, 2.5);
    }
    Ok(())
}

#[test]
fn a_blurred_layer_has_the_sigma_asked_for() -> Tested {
    for sigma in [1.0, 3.0, 5.0, 9.0, 20.0] {
        let mut s = page(512, 64, 0x000000);
        s.steps.push(layer(rect(0.0, -200.0, 512.0, 464.0), 1.0, sigma));
        just(&mut s, plain(244.0, -200.0, 24.0, 464.0, 0xffffff));
        s.steps.push(Step::End);
        let got = drawn_by(TESTING, &s)?;
        let (mut sum, mut square) = (0.0, 0.0);
        for (x, y) in places(512, 64) {
            let c = red_at(&got, 512, x, y) as f32;
            let d = x as f32 + 0.5 - 256.0;
            sum += c;
            square += c * d * d;
        }
        let measured = (square / sum - 48.0).sqrt();
        assert_close("sigma", measured, sigma, sigma * 0.06);
        assert_close("light", sum / (64.0 * 24.0 * 255.0), 1.0, 0.06);
    }
    Ok(())
}

/// A layer that's full up to its bounds: a blur goes on past them, so nothing gets pale.
#[test]
fn a_blurred_layer_thats_full_keeps_its_edges() -> Tested {
    for sigma in [1.0, 5.0, 20.0] {
        for by in [0, 4] {
            let mut s = growing_page(false, sigma);
            s.steps.clear();
            s.quads.clear();
            let bounds = rect(100.0, 40.0, 251.0, 101.0);
            s.steps.push(Step::Begin { bounds, opacity: 1.0, blur: sigma, clip: 0, keep: 0, by });
            just(&mut s, plain(100.0, 40.0, 251.0, 101.0, 0xffffff));
            s.steps.push(Step::End);
            let got = drawn_by(TESTING, &s)?;
            let least = places(251, 101).map(|(x, y)| red_at(&got, 512, 100 + x, 40 + y)).min().unwrap_or(0);
            assert_close(&format!("blur {sigma} by {by} up to the edge"), least as f32, 255.0, 1.5);
        }
    }
    Ok(())
}

/// How much of a Gaussian of `sigma` is below `x`
fn below(x: f32, sigma: f32) -> f32 {
    // Abramowitz and Stegun 7.1.26, off by at most 1.5e-7
    let z = (x / sigma).abs() * FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let tail = 0.5
        * t
        * (0.254_829_6 + t * (-0.284_496_72 + t * (1.421_413_8 + t * (-1.453_152_1 + t * 1.061_405_4))))
        * (0.0 - z * z).exp();
    if x > 0.0 { 1.0 - tail } else { tail }
}

const BARS: [f32; 4] = [120.0, 180.0, 208.0, 320.0];

/// Bars that a blur which grows from top to bottom makes soft. Every row has one sigma, so the exact row is known.
fn growing_page(behind: bool, sigma: f32) -> Scene {
    let mut s = page(512, 256, 0x000000);
    // The shape is all above row 16, and the blur is at its strongest from row 240
    s.data.extend([[1.0, 0.0, 0.0, 0.0], [256.0, -984.0, 4000.0, 1000.0], [0.0; 4], [1.0, 1.0, 0.0, 224.0]]);
    if !behind {
        let bounds = rect(0.0, -200.0, 512.0, 656.0);
        s.steps.push(Step::Begin { bounds, opacity: 1.0, blur: sigma, clip: 0, keep: 0, by: 4 });
    }
    for x in BARS {
        just(&mut s, plain(x, -200.0, 24.0, 656.0, 0xffffff));
    }
    if behind {
        s.steps.push(Step::Backdrop { quad: s.quads.len() as u32, blur: sigma, by: 4 });
        s.quads.push(plain(0.0, 0.0, 512.0, 256.0, 0xffffff));
    } else {
        s.steps.push(Step::End);
    }
    s
}

/// Pixel `x` of the bars after a Gaussian over pixels
fn bars_blurred(x: f32, sigma: f32) -> f32 {
    if sigma >= 1.5 {
        let bar = |b: f32| below(x + 0.5 - b, sigma) - below(x + 0.5 - b - 24.0, sigma);
        return BARS.into_iter().map(bar).sum();
    }
    let (mut out, mut all) = (0.0, 0.0);
    for i in 0..13 {
        let at = i as f32 - 6.0;
        let w = (-0.5 * at * at / (sigma * sigma)).exp();
        all += w;
        for b in BARS {
            if x + at >= b && x + at < b + 24.0 {
                out += w;
            }
        }
    }
    out / all
}

#[test]
fn a_blur_that_grows_is_the_exact_one_in_every_row() -> Tested {
    for sigma in [1.0, 3.0, 24.0, 60.0] {
        for behind in [false, true] {
            let got = drawn_by(TESTING, &growing_page(behind, sigma))?;
            let (mut worst, mut sum) = (0.0f32, 0.0);
            for (x, y) in places(512, 256) {
                let t = ((y as f32 + 0.5 - 16.0) / 224.0).clamp(0.0, 1.0);
                let own = (sigma * t * t * (3.0 - 2.0 * t)).max(0.001);
                // What a backdrop doesn't see left and right of the window is what's at its edge, black here too
                let want = bars_blurred(x as f32, own);
                let off = (red_at(&got, 512, x, y) as f32 - want * 255.0).abs();
                worst = worst.max(off);
                sum += off;
            }
            assert_close(&format!("growing to {sigma}, behind {behind}, at worst"), worst, 0.0, 5.5);
            let average = sum / (512.0 * 256.0);
            assert_close(&format!("growing to {sigma}, behind {behind}, on average"), average, 0.0, 0.5);
        }
    }
    Ok(())
}

#[test]
fn blur_plans_reach_the_variance_asked_for() {
    assert_eq!(blur_plan(3.0).down, 0);
    for sigma in [3.6, 5.0, 8.0, 16.0, 40.0, 90.0] {
        let p = blur_plan(sigma);
        assert!(p.down >= 2);
        assert!(p.offset >= 1.0 && p.offset < 3.0);
        assert!((blur_variance(p.down, p.offset).sqrt() / sigma - 1.0).abs() < 0.001);
    }
    // Taps a texel apart, by hand: the sampler 0.75, halvings 0.75 and 4 * 0.75, a doubling 16 * 6.25 / 12
    assert!((blur_variance(1, 1.0) - 1.5).abs() < 0.001);
    assert!((blur_variance(2, 1.0) - 12.8333).abs() < 0.001);
}

#[test]
fn what_was_in_memory_before_doesnt_show() -> Tested {
    let mut gpu = Gpu::headless(200, 200, TESTING)?;
    gpu.use_blur();
    // White pictures. Their bytes are half floats that aren't numbers.
    let mut s = page(200, 200, 0x000000);
    let white = |n| ImageChange::Add { id: ImageId { n }, w: 512, h: 512, rgba: vec![255; 512 * 512 * 4] };
    s.images = (1..4).map(white).collect();
    gpu.render(&s)?;
    s.images = (1..4).map(|n| ImageChange::Drop(ImageId { n })).collect();
    gpu.render(&s)?;
    s.images.clear();
    gpu.finish()?;
    s.steps.push(layer(rect(51.0, 51.0, 98.0, 98.0), 1.0, 3.0));
    just(&mut s, plain(60.0, 60.0, 80.0, 80.0, 0xffffff));
    s.steps.push(Step::End);
    gpu.render(&s)?;
    let got = gpu.read_back()?;
    // The same from the top and from the bottom
    for i in 0..12 {
        let (top, bottom) = (red_at(&got, 200, 100, 55 + i), red_at(&got, 200, 100, 144 - i));
        assert_close(&format!("row {i}"), top as f32, bottom as f32, 1.0);
    }
    assert_eq!(red_at(&got, 200, 100, 100), 255);
    Ok(())
}

#[test]
fn a_layers_opacity_counts_once_where_its_content_overlaps() -> Tested {
    let mut s = page(32, 16, 0x000000);
    s.steps.push(layer(rect(0.0, 0.0, 32.0, 16.0), 0.5, 0.0));
    just(&mut s, plain(0.0, 0.0, 20.0, 16.0, 0xffffff));
    just(&mut s, plain(10.0, 0.0, 10.0, 16.0, 0xffffff));
    s.steps.push(Step::End);
    let got = drawn_by(TESTING, &s)?;
    assert!((red_at(&got, 32, 5, 8) - 128).abs() <= 1);
    assert!((red_at(&got, 32, 15, 8) - 128).abs() <= 1);
    assert_eq!(red_at(&got, 32, 25, 8), 0);
    Ok(())
}

#[test]
fn a_kept_layer_is_used_again_also_with_another_opacity() -> Tested {
    let mut gpu = Gpu::headless(64, 64, TESTING)?;
    gpu.use_blur();
    let expected = [
        (0.5, 0.0, 7, 0, 128),
        (1.0, 0.0, 7, 1, 255),
        (1.0, 2.0, 7, 1, 255),
        (0.5, 2.0, 7, 1, 128),
        (1.0, 0.0, 8, 0, 255),
        (1.0, 0.0, 7, 0, 255),
    ];
    for (opacity, blur, keep, reused, red) in expected {
        let mut s = page(64, 64, 0x000000);
        let bounds = rect(-8.0, -8.0, 80.0, 80.0);
        s.steps.push(Step::Begin { bounds, opacity, blur, clip: 0, keep, by: 0 });
        just(&mut s, plain(-8.0, -8.0, 80.0, 80.0, 0xffffff));
        s.steps.push(Step::End);
        let d = gpu.render(&s)?;
        assert_eq!(d.reused, reused, "reused at blur {blur}");
        let got = gpu.read_back()?;
        assert!((red_at(&got, 64, 32, 32) - red).abs() <= 1, "layer {keep}");
    }
    assert_quiet(&mut gpu);
    Ok(())
}

#[test]
fn what_an_app_didnt_turn_on_is_reported_and_drawn_without() -> Tested {
    let mut gpu = Gpu::headless(16, 16, TESTING)?;
    let mut s = page(16, 16, 0x000000);
    s.steps.push(layer(rect(0.0, 0.0, 16.0, 16.0), 1.0, 4.0));
    just(&mut s, plain(0.0, 0.0, 8.0, 16.0, 0xffffff));
    s.steps.push(Step::End);
    s.steps.push(Step::Backdrop { quad: 0, blur: 4.0, by: 0 });
    s.steps.push(custom(ShaderId { n: 1 }));
    let d = gpu.render(&s)?;
    assert_eq!(d.needs_blur, 2);
    assert_eq!(d.needs_shader, 1);
    let got = gpu.read_back()?;
    assert_eq!(red_at(&got, 16, 7, 8), 255);
    assert_eq!(red_at(&got, 16, 8, 8), 0);
    Ok(())
}

/// Quad 0 with a shader that needs no numbers
fn custom(shader: ShaderId) -> Step {
    Step::Custom { quad: 0, shader, data: 0, rows: 0, count: 0, behind: false, reach: 0.0 }
}

/// One of a single gray.
fn picture(n: u32, w: u32, value: u8) -> ImageChange {
    let rgba = [value, value, value, 255].repeat((w * w) as usize);
    ImageChange::Add { id: ImageId { n }, w, h: w, rgba }
}

fn showing(n: u32) -> Quad {
    let all = Quad::new(rect(0.0, 0.0, 16.0, 16.0));
    Quad { color: 0xffffffff, shape: Shape::Image, b: n, flags: 1, ..all }
}

#[test]
fn pictures_come_change_under_the_same_id_and_go() -> Tested {
    enum Change {
        Nothing,
        Replace(u8),
        Drop,
    }
    use Change::{Drop, Nothing, Replace};

    let mut gpu = Gpu::headless(16, 16, TESTING)?;
    gpu.use_images();
    // What should be seen. One that was dropped goes with the frame.
    let changes = [
        (Replace(200), 4, 200),
        (Nothing, 4, 200),
        (Replace(100), 4, 100),
        (Replace(50), 8, 50),
        (Drop, 8, 50),
        (Nothing, 8, 0),
        (Replace(70), 8, 70),
    ];
    for (i, (change, w, expected)) in changes.into_iter().enumerate() {
        let mut s = page(16, 16, 0x000000);
        let dropped = ImageChange::Drop(ImageId { n: 3 });
        match change {
            Nothing => {}
            Replace(value) => s.images.extend([dropped, picture(3, w, value)]),
            Drop => s.images.push(dropped),
        }
        just(&mut s, showing(3));
        gpu.render(&s)?;
        assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), expected, "change {i}");
    }
    assert_quiet(&mut gpu);
    Ok(())
}

#[test]
fn hundreds_of_pictures_come_at_once() -> Tested {
    let mut gpu = Gpu::headless(16, 16, TESTING)?;
    gpu.use_images();
    let mut all = page(16, 16, 0x000000);
    // 8 smaller versions each
    all.images = (1..301).map(|n| picture(n, 256, (n % 200) as u8 + 50)).collect();
    just(&mut all, showing(300));
    gpu.render(&all)?;
    assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 150);
    for n in [1, 123, 299] {
        let mut s = page(16, 16, 0x000000);
        just(&mut s, showing(n));
        gpu.render(&s)?;
        assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), (n % 200) as i32 + 50, "picture {n}");
    }
    assert_quiet(&mut gpu);
    Ok(())
}

#[test]
fn a_window_without_a_height_still_takes_its_pictures() -> Tested {
    let mut gpu = Gpu::headless(16, 16, TESTING)?;
    gpu.use_images();
    let mut none = page(16, 0, 0x000000);
    none.images.push(picture(1, 4, 90));
    assert!(!gpu.render(&none)?.lost);
    let mut s = page(16, 16, 0x000000);
    just(&mut s, showing(1));
    gpu.render(&s)?;
    assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 90);
    assert_quiet(&mut gpu);
    Ok(())
}

#[test]
fn a_size_that_cant_be_is_an_error_as_often_as_it_comes() -> Tested {
    let mut gpu = Gpu::headless(16, 16, Options::default())?;
    let large = page(40000, 40000, 0x000000);
    // Also the second time, when it has the size already
    for _ in 0..2 {
        assert!(gpu.render(&large).is_err());
    }
    let mut s = page(16, 16, 0x000000);
    just(&mut s, plain(0.0, 0.0, 16.0, 16.0, 0xffffff));
    gpu.render(&s)?;
    assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 255);
    Ok(())
}

#[test]
fn a_lost_device_comes_back_and_says_so() -> Tested {
    let mut gpu = Gpu::headless(16, 16, TESTING)?;
    let mut s = page(16, 16, 0x000000);
    just(&mut s, plain(0.0, 0.0, 16.0, 16.0, 0xffffff));
    assert!(!gpu.render(&s)?.lost);
    // Vulkan has no way to provoke it
    gpu.lose();
    assert_eq!(gpu.losses, 1);
    assert!(!gpu.render(&s)?.lost);
    assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 255);
    Ok(())
}

/// Everything but [`Gpu::render`] is called without a device too.
#[test]
fn a_lost_device_takes_calls_until_it_comes_back() -> Tested {
    let mut gpu = Gpu::headless(16, 16, TESTING)?;
    let id = gpu.add_shader(b"nonsense");
    gpu.lose();
    gpu.finish()?;
    gpu.resize(24, 20)?;
    assert!(gpu.read_back().is_err());
    assert!(!gpu.is_checked());
    gpu.replace_shader(id, MAIN_PS)?;
    let mut s = page(24, 20, 0x000000);
    s.quads.push(plain(0.0, 0.0, 24.0, 20.0, 0xffffff));
    s.steps.push(custom(id));
    gpu.render(&s)?;
    assert_eq!(red_at(&gpu.read_back()?, 24, 23, 19), 255);
    Ok(())
}

#[test]
fn a_shader_can_be_changed_while_running_and_a_bad_one_is_refused() -> Tested {
    let mut gpu = Gpu::headless(16, 16, TESTING)?;
    // Something that can't work, then the main shader, which draws the quad as a box
    let id = gpu.add_shader(b"nonsense");
    let mut s = page(16, 16, 0x000000);
    s.quads.push(plain(0.0, 0.0, 16.0, 16.0, 0xffffff));
    s.steps.push(custom(id));
    assert!(gpu.render(&s).is_err());
    gpu.replace_shader(id, MAIN_PS.to_vec())?;
    gpu.render(&s)?;
    assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 255);
    // A bad one leaves the good one in place
    assert!(gpu.replace_shader(id, b"nonsense").is_err());
    gpu.render(&s)?;
    assert_eq!(red_at(&gpu.read_back()?, 16, 8, 8), 255);
    Ok(())
}

#[test]
fn a_scene_of_another_size_changes_the_renderers() -> Tested {
    let mut gpu = Gpu::headless(16, 16, TESTING)?;
    for (w, h) in [(40, 20), (8, 60), (300, 200)] {
        let mut s = page(w, h, 0x000000);
        just(&mut s, plain(w as f32 - 2.0, h as f32 - 2.0, 2.0, 2.0, 0xffffff));
        gpu.render(&s)?;
        let got = gpu.read_back()?;
        assert_eq!(got.len(), (w * h * 4) as usize);
        assert_eq!(red_at(&got, w, w - 1, h - 1), 255);
        assert_eq!(red_at(&got, w, w - 3, h - 1), 0);
    }
    assert_quiet(&mut gpu);
    Ok(())
}

#[test]
fn pixels_are_premultiplied() {
    let mut out = [9; 8];
    premultiply(&[255, 100, 0, 128, 1, 2, 3, 255], &mut out);
    assert_eq!(out, [128, 50, 0, 128, 1, 2, 3, 255]);
}

#[test]
fn gamma_1_8_gives_the_numbers_directwrites_samples_use() {
    let should = [0.14805, -0.89459, 1.4759, -0.32467];
    assert!(gamma_numbers(1.8).iter().zip(should).all(|(g, s)| (g - s).abs() < 0.0002));
    // Outside of the table the nearest row
    assert_eq!(gamma_numbers(0.5), gamma_numbers(1.0));
    assert_eq!(gamma_numbers(3.0), gamma_numbers(2.2));
}

#[test]
fn records_are_as_big_as_the_shaders_think() {
    assert_eq!(size_of::<Quad>(), 48);
    assert_eq!(size_of::<Clip>(), 48);
    assert_eq!(size_of::<Affine>(), 48);
    assert_eq!(size_of::<Constants>(), 64);
}

#[test]
fn spans_of_memory_are_taken_aligned_and_grow_together_again() {
    let span = |at, size| Span { at, size };
    let mut free = vec![span(0, 1000)];
    assert_eq!(take_span(&mut free, 100, 16), Some(0));
    // From 112, which leaves a gap of 12
    assert_eq!(take_span(&mut free, 200, 16), Some(112));
    assert_eq!(free, [span(100, 12), span(312, 688)]);
    assert_eq!(take_span(&mut free, 689, 1), None);
    assert_eq!(take_span(&mut free, 12, 4), Some(100));
    give_span(&mut free, span(0, 100));
    assert_eq!(free, [span(0, 100), span(312, 688)]);
    give_span(&mut free, span(100, 12));
    give_span(&mut free, span(112, 200));
    assert_eq!(free, [span(0, 1000)]);
}

#[test]
fn a_window_gets_images_that_never_block_and_that_arent_converted() {
    use vk::{PRESENT_FIFO as FIFO, PRESENT_IMMEDIATE as IMMEDIATE, PRESENT_MAILBOX as MAILBOX};
    assert_eq!(choose_mode(&[FIFO, 3, MAILBOX]), MAILBOX);
    assert_eq!(choose_mode(&[FIFO, IMMEDIATE]), IMMEDIATE);
    assert_eq!(choose_mode(&[FIFO]), FIFO);
    // BGRA as sRGB, RGBA and BGRA
    let offered = [50, vk::RGBA8, vk::BGRA8].map(|format| vk::SurfaceFormat { format, space: 0 });
    assert_eq!(choose_surface_format(&offered), Some(vk::BGRA8));
    assert_eq!(choose_surface_format(&offered[..2]), Some(vk::RGBA8));
    assert_eq!(choose_surface_format(&offered[..1]), None);
    assert_eq!(choose_alpha(3), 2);
    assert_eq!(choose_alpha(1), 1);
}

#[test]
fn the_card_is_the_one_asked_for() {
    use vk::{TYPE_CPU as CPU, TYPE_DISCRETE as DISCRETE, TYPE_INTEGRATED as INTEGRATED};
    assert!(card_points(Card::Saving, INTEGRATED) > card_points(Card::Saving, DISCRETE));
    assert!(card_points(Card::Fast, DISCRETE) > card_points(Card::Fast, INTEGRATED));
    assert_eq!(card_points(Card::Display, DISCRETE), card_points(Card::Display, INTEGRATED));
    assert!(card_points(Card::Fast, INTEGRATED) > card_points(Card::Fast, CPU));
    assert!(card_points(Card::Software, CPU) > card_points(Card::Software, DISCRETE));
}

#[test]
fn structs_are_laid_out_as_in_vulkan_core_h() {
    assert_eq!(size_of::<vk::ImageCreateInfo>(), 88);
    assert_eq!(size_of::<vk::ImageViewCreateInfo>(), 80);
    assert_eq!(size_of::<vk::GraphicsPipelineCreateInfo>(), 144);
    assert_eq!(size_of::<vk::SwapchainCreateInfo>(), 104);
    assert_eq!(size_of::<vk::ImageMemoryBarrier>(), 72);
    assert_eq!(size_of::<vk::BufferImageCopy>(), 56);
    assert_eq!(size_of::<vk::PhysicalDeviceFeatures2>(), 240);
    assert_eq!(size_of::<vk::PhysicalDeviceVulkan12Features>(), 208);
    assert_eq!(size_of::<vk::PhysicalDeviceMemoryProperties>(), 520);
    assert_eq!(size_of::<vk::SurfaceCapabilities>(), 52);
    assert_eq!(size_of::<vk::PhysicalDeviceProperties>(), 824);
}

/// A gradient with a color in each corner, against the same worked out by hand.
#[test]
fn a_color_in_each_corner() -> Tested {
    let mut s = page(16, 16, 0x000000);
    let first = s.data.len() as u32;
    s.data.extend([[4.0, 4.0, 0.0, 0.0], [0.0, 0.0, 16.0, 16.0]]);
    s.data.extend([1.0, 0.2, 0.0, 0.6].map(|red| [red, 0.0, 0.0, 1.0]));
    s.data.push([0.0; 4]);
    just(&mut s, Quad { color: 0xffffffff, b: first, ..Quad::new(rect(0.0, 0.0, 16.0, 16.0)) });
    let got = drawn_by(TESTING, &s)?;
    for (x, y) in [(0, 0), (15, 0), (0, 15), (15, 15), (8, 3), (5, 11)] {
        let across = (x as f32 + 0.5) / 16.0;
        let down = (y as f32 + 0.5) / 16.0;
        let top = 1.0 + (0.2 - 1.0) * across;
        let red = top + (0.6 * across - top) * down;
        assert_close(&format!("red at {x}, {y}"), red_at(&got, 16, x, y) as f32, red * 255.0, 1.0);
    }
    Ok(())
}
