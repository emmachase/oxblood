//! Pictures of what needs more than one draw: layers, blurs and custom shaders.

use oxblood_core::{Clip, Quad, Rect, Scene, ShaderId, Step, WHITE, corners, oklch, rect, rgb, vec2};

use crate::book::{around, aside, blank, draw, even, grown, hex, hexa, listed, put, round_ext, rounded};
use crate::scenes::{clip_to, stripes};
use crate::shaders::{Pane, Rings};

/// Something with edges and colors to blur.
pub(crate) fn confetti(s: &mut Scene, r: Rect) {
    for i in 0..40u32 {
        let x = r.x + (i * 37 % 100) as f32 * 0.01 * (r.w - 24.0);
        let y = r.y + (i * 61 % 100) as f32 * 0.01 * (r.h - 24.0);
        let color = oklch(0.65, 0.18, i as f32 * 0.13).pack();
        let q = rounded(s, rect(x, y, 24.0, 24.0), if i % 2 == 0 { 12.0 } else { 3.0 }, color);
        draw(s, q);
    }
}

fn layer(bounds: Rect, opacity: f32, blur: f32) -> Step {
    Step::Begin { bounds, opacity, blur, clip: 0, keep: 0, by: 0 }
}

pub(crate) fn layers() -> Scene {
    let mut s = blank(640, 420, 0xf0f0f0);
    // Two boxes over each other at half opacity, as one and as two
    for i in 0..2 {
        let x = 20.0 + i as f32 * 130.0;
        if i == 0 {
            s.steps.push(layer(rect(x, 20.0, 110.0, 90.0), 0.5, 0.0));
        }
        let a = if i == 0 { 1.0 } else { 0.5 };
        let q = rounded(&mut s, rect(x, 20.0, 70.0, 60.0), 10.0, hexa(0xff3355, a));
        draw(&mut s, q);
        let q = rounded(&mut s, rect(x + 40.0, 50.0, 70.0, 60.0), 10.0, hexa(0x3355ff, a));
        draw(&mut s, q);
        if i == 0 {
            s.steps.push(Step::End);
        }
    }
    // One inside another, cut by a clip that turns
    let xform = around(&mut s, 340.0, 65.0, 0.05, 1.0, 1.0);
    let cut = rect(290.0, 25.0, 100.0, 80.0);
    let clip = clip_to(&mut s, Clip { radii: corners(20.0), xform, ..Clip::new(cut) });
    let bounds = rect(280.0, 10.0, 120.0, 110.0);
    s.steps.push(Step::Begin { bounds, opacity: 0.9, blur: 0.0, clip, keep: 0, by: 0 });
    stripes(&mut s, bounds, 0);
    let inner = rect(300.0, 30.0, 80.0, 70.0);
    s.steps.push(layer(inner, 0.5, 0.0));
    draw(&mut s, Quad { color: hex(0x000000), ..Quad::new(inner) });
    s.steps.push(Step::End);
    s.steps.push(Step::End);
    // Blurred by 1, 3, 5, 10 and 24 pixels
    let mut at = 60.0;
    for sigma in [1.0f32, 3.0, 5.0, 10.0, 24.0] {
        let r = rect(at - 30.0, 160.0, 80.0, 80.0);
        s.steps.push(layer(grown(r, (sigma * 3.0).ceil()), 1.0, sigma));
        let q = rounded(&mut s, r, 8.0, hex(0x223344));
        draw(&mut s, q);
        s.steps.push(Step::End);
        at += 125.0;
    }
    // Text-like things under glass
    confetti(&mut s, rect(10.0, 290.0, 620.0, 120.0));
    let mut at = 30.0;
    for sigma in [2.0, 8.0, 20.0, 60.0] {
        let r = rect(at, 300.0, 120.0, 100.0);
        let e = round_ext(&mut s, even(20.0), even(1.0), WHITE.alpha(0.7), 0.0);
        let q = aside(&mut s, Quad { color: hex(0xffffff), a: e, ..Quad::new(r) });
        s.steps.push(Step::Backdrop { quad: q, blur: sigma, by: 0 });
        draw(&mut s, Quad { color: hexa(0xffffff, 0.25), a: e, ..Quad::new(r) });
        at += 150.0;
    }
    s
}

/// Entries that say how a blur grows: with the distance from the rounded box `r`, which may be turned
pub(crate) fn grows(s: &mut Scene, r: Rect, radius: f32, xform: u32, reach: f32) -> u32 {
    let c = r.center();
    let at = put(s, &[[1.0, 0.0, 0.0, 0.0], [c.x, c.y, r.w * 0.5, r.h * 0.5], even(radius)]);
    put(s, &[[at as f32, 1.0, xform as f32, reach]])
}

/// Blurs that grow with the distance from a box, to the bottom, from the edge inward, and in a layer
pub(crate) fn growing() -> Scene {
    let mut s = blank(720, 480, 0xf4f1ee);
    confetti(&mut s, rect(10.0, 10.0, 460.0, 460.0));
    let by = grows(&mut s, rect(180.0, 180.0, 120.0, 100.0), 24.0, 0, 160.0);
    let q = aside(&mut s, Quad { color: hex(0xffffff), ..Quad::new(rect(0.0, 0.0, 480.0, 480.0)) });
    s.steps.push(Step::Backdrop { quad: q, blur: 24.0, by });

    // Turned, with round corners, and at its strongest in the middle
    confetti(&mut s, rect(490.0, 10.0, 220.0, 220.0));
    let xform = around(&mut s, 600.0, 120.0, 0.06, 1.0, 1.0);
    let r = rect(520.0, 40.0, 160.0, 160.0);
    let by = grows(&mut s, r, 30.0, xform, -60.0);
    let e = round_ext(&mut s, even(30.0), even(0.0), WHITE, 0.0);
    let q = aside(&mut s, Quad { color: hex(0xffffff), a: e, xform, ..Quad::new(r) });
    s.steps.push(Step::Backdrop { quad: q, blur: 12.0, by });

    // A layer at part of its opacity, that gets softer downward
    let by = grows(&mut s, rect(-9000.0, -9750.0, 20000.0, 10000.0), 0.0, 0, 200.0);
    let bounds = rect(480.0, 220.0, 240.0, 260.0);
    s.steps.push(Step::Begin { bounds, opacity: 0.8, blur: 16.0, clip: 0, keep: 0, by });
    confetti(&mut s, rect(500.0, 250.0, 200.0, 220.0));
    s.steps.push(Step::End);
    s
}

pub(crate) fn customs(shader: ShaderId) -> Scene {
    let mut s = blank(400, 200, 0x202020);
    let u = Rings {
        inner: [1.0, 0.8, 0.2, 1.0],
        outer: [0.4, 0.1, 0.6, 1.0],
        middle: vec2(75.0, 75.0),
        width: 20.0,
        time: 0.0,
    };
    for i in 0..2 {
        let data = listed(&mut s, &u.numbers());
        let e = round_ext(&mut s, even(30.0), even(2.0), WHITE, 0.0);
        let xform = if i == 0 { 0 } else { around(&mut s, 295.0, 95.0, 0.05, 1.0, 1.0) };
        let color = hexa(0xffffff, if i == 0 { 1.0 } else { 0.5 });
        let r = rect(20.0 + i as f32 * 200.0, 20.0, 150.0, 150.0);
        let quad = aside(&mut s, Quad { color, a: e, xform, ..Quad::new(r) });
        s.steps.push(Step::Custom { quad, shader, data, rows: 3, count: 0, behind: false, reach: 0.0 });
    }
    s
}

pub(crate) fn pane(s: &mut Scene, shader: ShaderId, u: Pane, values: &[f32], q: Quad) {
    let data = listed(s, &u.numbers());
    listed(s, values);
    let quad = aside(s, q);
    let count = values.len() as u32;
    s.steps.push(Step::Custom { quad, shader, data, rows: 6, count, behind: true, reach: u.push.abs() });
}

/// Panes that read a list and what's behind them: plain, turned, over the edge of the picture and in a layer.
pub(crate) fn panes(id: ShaderId) -> Scene {
    let mut s = blank(640, 420, 0x203040);
    confetti(&mut s, rect(0.0, 0.0, 640.0, 420.0));
    let u = Pane {
        a: [0.9, 0.2, 0.3, 1.0],
        b: [0.9, 0.6, 0.2, 0.8],
        c: [0.3, 0.8, 0.4, 0.6],
        d: [0.2, 0.5, 0.9, 0.8],
        last: rgb(0xffffff),
        mirror: 1.0,
        push: 0.0,
        bars: 0.75,
    };
    let values: [f32; 23] = std::array::from_fn(|i| (i * 7 % 13) as f32 / 16.0);
    let e = round_ext(&mut s, even(24.0), even(2.0), WHITE, 0.0);
    let white = |x, y, w, h| Quad { color: hex(0xffffff), ..Quad::new(rect(x, y, w, h)) };
    pane(&mut s, id, u, &values, Quad { a: e, ..white(30.0, 30.0, 180.0, 150.0) });
    // Below it, from further down, and at part of its opacity
    let q = Quad { color: hexa(0xffffff, 0.7), a: e, ..white(30.0, 220.0, 180.0, 150.0) };
    pane(&mut s, id, Pane { mirror: 0.0, push: 30.0, ..u }, &values[..5], q);
    let xform = around(&mut s, 330.0, 110.0, 0.06, 1.2, 0.9);
    let q = Quad { xform, ..white(260.0, 40.0, 140.0, 140.0) };
    pane(&mut s, id, Pane { mirror: 0.0, bars: 0.0, push: -20.0, ..u }, &[], q);
    pane(&mut s, id, u, &values, white(560.0, -40.0, 160.0, 140.0));
    s.steps.push(layer(rect(300.0, 220.0, 300.0, 180.0), 0.8, 0.0));
    confetti(&mut s, rect(320.0, 240.0, 200.0, 140.0));
    pane(&mut s, id, u, &values, Quad { a: e, ..white(340.0, 250.0, 160.0, 120.0) });
    s.steps.push(Step::End);
    s
}

/// Confetti, and when there's a shader a pane over it that shows exactly what's behind it, turned by `turns`.
pub fn clear_pane(id: Option<ShaderId>, turns: f32, push: f32) -> Scene {
    let mut s = blank(300, 200, 0x203040);
    confetti(&mut s, rect(0.0, 0.0, 300.0, 200.0));
    if let Some(shader) = id {
        let xform = if turns == 0.0 { 0 } else { around(&mut s, 150.0, 100.0, turns, 1.0, 1.0) };
        let q = Quad { color: hex(0xffffff), xform, flags: 1, ..Quad::new(rect(100.0, 50.0, 100.0, 100.0)) };
        pane(&mut s, shader, Pane { push, ..Pane::default() }, &[], q);
    }
    s
}
