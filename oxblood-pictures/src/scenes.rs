//! The pictures. Each shows one part of the renderer.

use std::f32::consts::{PI, TAU};

use oxblood_core::{
    BLACK, CLEAR, Clip, ClipKind, Corners, ImageChange, ImageId, Quad, Rect, Scene, Shape, WHITE, corners, oklch, rect,
    rgb, vec2 as v,
};

use crate::book::{
    Coat, Pen, around, blank, circle_curves, draw, even, filled, gradient_of, grown, hex, hexa, layered, line_curve,
    put, round_ext, rounded, shadow_of, shape_of, stop, stroke,
};

pub(crate) fn boxes() -> Scene {
    let mut s = blank(640, 400, 0x202428);
    draw(&mut s, Quad { color: hex(0x4f8cff), ..Quad::new(rect(20.0, 20.0, 80.0, 60.0)) });
    // Between pixels
    draw(&mut s, Quad { color: hex(0x4f8cff), ..Quad::new(rect(120.5, 20.25, 80.0, 60.5)) });
    let q = rounded(&mut s, rect(220.0, 20.0, 80.0, 60.0), 12.0, hex(0xffffff));
    draw(&mut s, q);
    let q = rounded(&mut s, rect(320.0, 20.0, 60.0, 60.0), 30.0, hex(0xff8855));
    draw(&mut s, q);
    // Radii that don't fit are scaled down together
    let e = round_ext(&mut s, [60.0, 10.0, 60.0, 0.0], even(0.0), CLEAR, 0.0);
    draw(&mut s, Quad { color: hex(0x66cc88), a: e, ..Quad::new(rect(400.0, 20.0, 100.0, 60.0)) });
    // Borders: a hairline, thick, uneven, half transparent, and only at the bottom
    let e = round_ext(&mut s, even(8.0), even(1.0), rgb(0x8899aa), 0.0);
    draw(&mut s, Quad { color: hex(0x30363d), a: e, ..Quad::new(rect(20.0, 100.0, 80.0, 60.0)) });
    let e = round_ext(&mut s, even(16.0), even(6.0), rgb(0xffcc33), 0.0);
    draw(&mut s, Quad { color: hex(0x30363d), a: e, ..Quad::new(rect(120.0, 100.0, 80.0, 60.0)) });
    let e = round_ext(&mut s, [20.0, 4.0, 20.0, 4.0], [1.0, 4.0, 10.0, 16.0], rgb(0xff5577), 0.0);
    draw(&mut s, Quad { color: hex(0x30363d), a: e, ..Quad::new(rect(220.0, 100.0, 80.0, 60.0)) });
    let e = round_ext(&mut s, even(12.0), even(8.0), rgb(0xffffff).alpha(0.4), 0.0);
    draw(&mut s, Quad { color: hex(0x4f8cff), a: e, ..Quad::new(rect(320.0, 100.0, 80.0, 60.0)) });
    let e = round_ext(&mut s, even(0.0), [0.0, 0.0, 0.0, 2.0], rgb(0x4f8cff), 0.0);
    draw(&mut s, Quad { color: hex(0x30363d), a: e, ..Quad::new(rect(420.0, 100.0, 80.0, 60.0)) });
    // Only a border
    let e = round_ext(&mut s, even(10.0), even(1.5), rgb(0xffffff), 0.0);
    draw(&mut s, Quad { a: e, ..Quad::new(rect(520.0, 100.0, 80.0, 60.0)) });
    // Smooth corners beside round ones
    for i in 0..3 {
        let width = if i == 2 { 3.0 } else { 0.0 };
        let e = round_ext(&mut s, even(28.0), even(width), rgb(0xffcc33), i as f32 * 0.5);
        let r = rect(20.0 + i as f32 * 110.0, 180.0, 90.0, 90.0);
        draw(&mut s, Quad { color: hex(0xdde4ee), a: e, ..Quad::new(r) });
    }
    // Turned and scaled
    let x = around(&mut s, 400.0, 225.0, 0.04, 1.0, 1.0);
    let e = round_ext(&mut s, even(10.0), even(1.0), WHITE, 0.0);
    draw(&mut s, Quad { color: hex(0x7755dd), a: e, xform: x, ..Quad::new(rect(350.0, 190.0, 100.0, 70.0)) });
    let x = around(&mut s, 540.0, 225.0, 0.125, 2.0, 0.5);
    draw(&mut s, Quad { color: hex(0x22bbaa), xform: x, ..Quad::new(rect(520.0, 205.0, 40.0, 40.0)) });
    // Thin things
    for i in 0..8 {
        let i = i as f32;
        let w = 0.25 + i * 0.25;
        draw(&mut s, Quad { color: hex(0xffffff), ..Quad::new(rect(20.0 + i * 12.0, 290.0, w, 40.0)) });
        let dot = rect(130.0 + i * 20.0, 300.0, 2.0 + i * 2.0, 2.0 + i * 2.0);
        let q = rounded(&mut s, dot, 20.0, hex(0xffffff));
        draw(&mut s, q);
    }
    // Two halves that meet have no seam
    draw(&mut s, Quad { color: hex(0xffffff), ..Quad::new(rect(320.0, 290.0, 40.0, 40.0)) });
    draw(&mut s, Quad { color: hex(0xffffff), ..Quad::new(rect(360.0, 290.0, 40.0, 40.0)) });
    // Alpha over each other
    for i in 0..4 {
        let r = rect(430.0 + i as f32 * 25.0, 285.0 + i as f32 * 10.0, 60.0, 60.0);
        let q = rounded(&mut s, r, 10.0, hexa(0xff3366, 0.5));
        draw(&mut s, q);
    }
    s
}

pub(crate) fn shadows() -> Scene {
    let mut s = blank(640, 300, 0xf4f4f6);
    let mut at = 40.0;
    for sigma in [1.0, 4.0, 12.0] {
        let r = rect(at, 40.0, 110.0, 80.0);
        let q = shadow_of(&mut s, r, even(14.0), sigma * 0.5, sigma, hexa(0x000000, 0.45));
        draw(&mut s, q);
        let q = rounded(&mut s, r, 14.0, hex(0xffffff));
        draw(&mut s, q);
        at += 160.0;
    }
    // Not under the box, so a clear one shows no shadow
    let r = rect(520.0, 40.0, 80.0, 80.0);
    let q = shadow_of(&mut s, r, [40.0, 0.0, 40.0, 8.0], 0.0, 8.0, hexa(0x2255ff, 0.8));
    draw(&mut s, q);
    let mut at = 40.0;
    for sigma in [1.0, 4.0, 12.0] {
        let r = rect(at, 180.0, 110.0, 80.0);
        let q = rounded(&mut s, r, 14.0, hex(0xffffff));
        draw(&mut s, q);
        let ext = put(
            &mut s,
            &[[r.x, r.y + sigma * 0.5, r.w, r.h], even(14.0), [sigma, 0.0, 0.0, 0.0], [r.x, r.y, r.w, r.h], even(14.0)],
        );
        draw(&mut s, Quad { color: hexa(0x000000, 0.5), shape: Shape::InnerShadow, a: ext, ..Quad::new(r) });
        at += 160.0;
    }
    s
}

pub(crate) fn strokes() -> Scene {
    let mut s = blank(640, 400, 0xffffff);
    let ink = hex(0x223344);
    let pen = Pen { color: ink, ..Pen::DEFAULT };
    let bent = [v(20.0, 20.0), v(100.0, 60.0), v(40.0, 90.0), v(120.0, 95.0)];
    stroke(&mut s, &bent, Pen { half: 5.0, cap: 1.0, ..pen });
    let bent = [v(150.0, 20.0), v(230.0, 60.0), v(170.0, 90.0), v(250.0, 95.0)];
    stroke(&mut s, &bent, Pen { half: 5.0, color: hexa(0x223344, 0.5), ..pen });
    stroke(&mut s, &[v(290.0, 20.0), v(370.0, 60.0), v(310.0, 90.0)], Pen { half: 0.5, ..pen });
    stroke(&mut s, &[v(400.0, 25.0), v(620.0, 25.0)], Pen { half: 2.0, dash: 8.0, ..pen });
    stroke(&mut s, &[v(400.0, 45.0), v(620.0, 45.0)], Pen { half: 3.0, cap: 1.0, dash: 12.0, ..pen });
    stroke(&mut s, &[v(400.0, 65.0), v(620.0, 65.0)], Pen { half: 5.0, cap: 2.0, ..pen });
    let corner = [v(400.0, 85.0), v(500.0, 85.0), v(500.0, 120.0), v(620.0, 120.0)];
    stroke(&mut s, &corner, Pen { half: 2.0, dash: 7.0, ..pen });
    // A curve as many pieces, half transparent: no seams
    let wave = |i: u32| v(20.0 + i as f32 * 4.0, 150.0 + (i as f32 * 0.15).sin() * 25.0);
    let wave: Vec<_> = (0..80).map(wave).collect();
    let stops = [stop(rgb(0xff3366), 0.0), stop(rgb(0x3366ff), 1.0)];
    let gradient = gradient_of(&mut s, 1.0, false, [20.0, 0.0, 340.0, 0.0], &stops);
    stroke(&mut s, &wave, Pen { half: 4.0, cap: 1.0, color: hexa(0xffffff, 0.6), gradient, ..pen });
    // Arcs
    let arcs = [
        [30.0, 4.0, 0.0, 1.0, 0.0],
        [30.0, 4.0, 0.75, 0.3, 1.0],
        [30.0, 4.0, 0.75, 0.7, 0.0],
        [32.0, 0.0, 0.0, 0.2, 0.0],
        [30.0, 0.75, 0.1, 0.8, 0.0],
    ];
    for (i, [radius, half, start, sweep, round]) in arcs.into_iter().enumerate() {
        let ext = put(&mut s, &[[radius, half, start, sweep], [round, 0.0, 0.0, 0.0]]);
        let r = rect(20.0 + i as f32 * 90.0, 220.0, 74.0, 74.0);
        draw(&mut s, Quad { color: hex(0x3366ff), shape: Shape::Arc, a: ext, ..Quad::new(r) });
    }
    let x = around(&mut s, 560.0, 250.0, 0.0, 1.5, 0.75);
    let ext = put(&mut s, &[[30.0, 4.0, 0.0, 1.0], even(0.0)]);
    let r = rect(523.0, 213.0, 74.0, 74.0);
    draw(&mut s, Quad { color: ink, shape: Shape::Arc, a: ext, xform: x, ..Quad::new(r) });
    s
}

fn operations(s: &mut Scene, x: f32, ops: &[[f32; 4]]) {
    let shape = shape_of(s, ops);
    let coat = Coat { color: rgb(0x2277cc), ..Coat::DEFAULT };
    let q = layered(s, rect(x - 41.0, 159.0, 82.0, 82.0), shape, &[coat], 1.0);
    draw(s, q);
}

pub(crate) fn paths() -> Scene {
    let mut s = blank(640, 380, 0xffffff);
    // A ring from two circles: the hole by direction, and by even-odd
    for i in 0..2 {
        let x = 70.0 + i as f32 * 120.0;
        let mut all = circle_curves(x, 70.0, 50.0, false);
        all.extend(circle_curves(x, 70.0, 30.0, i == 0));
        let q = filled(&mut s, &all, 6, i == 1, hex(0x223344), 0);
        draw(&mut s, q);
    }
    // A star that crosses itself, nonzero and even-odd
    for i in 0..2 {
        let points: [_; 5] = std::array::from_fn(|k| {
            let a = (k as f32 * 0.4 - 0.25) * TAU;
            v(320.0 + i as f32 * 130.0 + a.cos() * 55.0, 75.0 + a.sin() * 55.0)
        });
        let all: [_; 5] = std::array::from_fn(|k| line_curve(points[k], points[(k + 1) % 5]));
        let stops = [stop(rgb(0xff8800), 0.0), stop(rgb(0x7700ff), 1.0)];
        let g = gradient_of(&mut s, 1.0, true, [0.0, 20.0, 0.0, 130.0], &stops);
        let q = filled(&mut s, &all, 8, i == 1, hex(0xffffff), g);
        draw(&mut s, q);
    }
    // Small and thin
    for i in 0..6 {
        let i = i as f32;
        let x = 20.0 + i * 30.0;
        let q = filled(&mut s, &circle_curves(x, 160.0, 1.0 + i * 2.0, false), 2, false, hex(0x000000), 0);
        draw(&mut s, q);
        let sliver =
            [line_curve(v(x, 180.0), v(x + 20.0, 230.0)), line_curve(v(x + 20.0, 230.0), v(x + 0.5 + i * 0.5, 180.0))];
        let q = filled(&mut s, &sliver, 2, false, hex(0x000000), 0);
        draw(&mut s, q);
    }
    // Operations: a plus from two boxes, melting circles, a hole, only the overlap, one without the other
    operations(
        &mut s,
        250.0,
        &[
            [1.0, 0.0, 0.0, 0.0],
            [250.0, 200.0, 8.0, 36.0],
            even(3.0),
            [1.0, 0.0, 6.0, 0.0],
            [250.0, 200.0, 36.0, 8.0],
            even(3.0),
        ],
    );
    operations(
        &mut s,
        340.0,
        &[
            [0.0, 0.0, 0.0, 0.0],
            [325.0, 200.0, 18.0, 0.0],
            even(0.0),
            [0.0, 0.0, 20.0, 0.0],
            [360.0, 195.0, 14.0, 0.0],
            even(0.0),
        ],
    );
    operations(
        &mut s,
        430.0,
        &[
            [4.0, 0.0, 0.0, 2.0],
            [430.0, 200.0, 36.0, 17.0],
            [5.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [430.0, 200.0, 8.0, 0.0],
            even(0.0),
        ],
    );
    operations(
        &mut s,
        510.0,
        &[
            [3.0, 0.0, 0.0, 0.0],
            [500.0, 200.0, 25.0, 34.0],
            even(0.0),
            [3.0, 3.0, 0.0, 0.0],
            [520.0, 200.0, 25.0, 34.0],
            even(0.0),
        ],
    );
    operations(
        &mut s,
        595.0,
        &[
            [5.0, 0.0, 0.0, 4.0],
            [570.0, 225.0, 620.0, 225.0],
            [595.0, 175.0, 0.0, 0.0],
            [2.0, 1.0, 0.0, 0.0],
            [595.0, 190.0, 595.0, 212.0],
            [2.0, 0.0, 0.0, 0.0],
        ],
    );
    // As boxes with an outline: shadow, fill with a border, shadow inside
    for i in 0..2 {
        let x = 300.0 + i as f32 * 160.0;
        let ops = if i == 0 {
            [
                [1.0, 0.0, 0.0, 0.0],
                [x, 300.0, 50.0, 25.0],
                [12.0, 20.0, 12.0, 0.0],
                [5.0, 0.0, 0.0, 0.0],
                [x - 10.0, 324.0, x + 10.0, 324.0],
                [x, 338.0, 0.0, 0.0],
            ]
        } else {
            [
                [4.0, 0.0, 0.0, 4.0],
                [x, 305.0, 42.0, 20.0],
                [5.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 8.0, 0.0],
                [x, 305.0, 22.0, 0.0],
                even(0.0),
            ]
        };
        let shape = shape_of(&mut s, &ops);
        let coats = [
            Coat { kind: 1.0, color: BLACK.alpha(0.5), how: [0.0, 4.0, 6.0, 1.0], ..Coat::DEFAULT },
            Coat::DEFAULT,
            Coat { kind: 2.0, color: rgb(0x0044aa).alpha(0.5), how: [0.0, 3.0, 3.0, 0.0], ..Coat::DEFAULT },
            Coat { kind: 3.0, color: rgb(0x223344), sides: even(1.5), ..Coat::DEFAULT },
        ];
        let q = layered(&mut s, rect(x - 80.0, 245.0, 160.0, 120.0), shape, &coats, 1.0);
        draw(&mut s, q);
    }
    s
}

/// The shape of an arc: from `start`, `sweep` turns clockwise.
fn arc_shape(s: &mut Scene, x: f32, y: f32, radius: f32, half: f32, start: f32, sweep: f32) -> u32 {
    let middle = (start + sweep * 0.5) * TAU;
    let far = sweep * PI;
    shape_of(
        s,
        &[[6.0, 0.0, 0.0, 0.0], [x, y, radius, half], [middle.cos(), middle.sin(), far.cos(), far.sin().max(0.0)]],
    )
}

pub(crate) fn stacked() -> Scene {
    let mut s = blank(640, 420, 0xe8e4e0);
    // Arcs from nearly nothing to a whole circle, and one that is turned
    for (i, sweep) in [0.0001, 0.1, 0.35, 0.5, 0.8, 1.0].into_iter().enumerate() {
        let x = 50.0 + i as f32 * 82.0;
        let a = arc_shape(&mut s, x, 50.0, 28.0, 6.0, -0.25, sweep);
        let coat = Coat { color: rgb(0x334455), ..Coat::DEFAULT };
        let q = layered(&mut s, rect(x - 40.0, 10.0, 80.0, 80.0), a, &[coat], 1.0);
        draw(&mut s, q);
    }
    let a = arc_shape(&mut s, 560.0, 50.0, 28.0, 3.0, 0.1, 0.6);
    let coat = Coat { color: rgb(0xaa3355), ..Coat::DEFAULT };
    let q = layered(&mut s, rect(520.0, 10.0, 80.0, 80.0), a, &[coat], 1.0);
    let xform = around(&mut s, 560.0, 50.0, 0.13, 1.2, 1.2);
    draw(&mut s, Quad { xform, ..q });
    // The same layers on operations, a rounded box and a circle, all of it and half as strong
    for i in 0..3 {
        for k in 0..2 {
            let x = 110.0 + i as f32 * 210.0;
            let y = 180.0 + k as f32 * 160.0;
            let shape = match i {
                0 => arc_shape(&mut s, x, y, 42.0, 14.0, -0.25, 0.7),
                1 => put(&mut s, &[[0.8, 0.0, 0.0, 0.0], [x - 70.0, y - 40.0, 140.0, 80.0], [24.0, 8.0, 24.0, 0.0]]),
                _ => put(&mut s, &[even(0.0), [x - 45.0, y - 45.0, 90.0, 90.0], even(45.0)]),
            };
            let stops = [stop(rgb(0xba0057), 0.3), stop(rgb(0xf91e50), 1.0)];
            let g = gradient_of(&mut s, 2.0, false, [x, y, 70.0, 70.0], &stops);
            let stops = [stop(rgb(0xffd0a0), 0.0), stop(rgb(0xffd0a0).alpha(0.0), 1.0)];
            let light = gradient_of(&mut s, 2.0, false, [x, y + 25.0, 60.0, 60.0], &stops);
            let sides = if i == 1 { [2.0, 1.0, 6.0, 3.0] } else { even(2.0) };
            let coats = [
                Coat { kind: 1.0, color: rgb(0xea1c5a).alpha(0.6), how: [0.0, 0.0, 14.0, 0.0], ..Coat::DEFAULT },
                Coat { gradient: g, ..Coat::DEFAULT },
                Coat { gradient: light, ..Coat::DEFAULT },
                Coat { kind: 2.0, how: [0.0, 3.0, 3.0, 1.0], sides, ..Coat::DEFAULT },
                Coat { kind: 1.0, color: BLACK.alpha(0.5), how: [3.0, 5.0, 2.0, 1.0], ..Coat::DEFAULT },
                Coat { kind: 3.0, color: rgb(0x2200aa).alpha(0.5), sides, ..Coat::DEFAULT },
            ];
            let r = rect(x - 105.0, y - 80.0, 210.0, 160.0);
            let q = layered(&mut s, r, shape, &coats, if k == 0 { 1.0 } else { 0.5 });
            draw(&mut s, q);
        }
    }
    s
}

pub(crate) fn gradients() -> Scene {
    let mut s = blank(640, 300, 0x101010);
    let two = [stop(rgb(0xff0044), 0.0), stop(rgb(0x0066ff), 1.0)];
    for i in 0..2 {
        let y = 20.0 + i as f32 * 40.0;
        let g = gradient_of(&mut s, 1.0, i == 1, [20.0, 0.0, 320.0, 0.0], &two);
        draw(&mut s, Quad { color: hex(0xffffff), b: g, ..Quad::new(rect(20.0, y, 300.0, 30.0)) });
    }
    let many: [_; 8] = std::array::from_fn(|i| stop(oklch(0.7, 0.15, i as f32 / 8.0), i as f32 / 7.0));
    let g = gradient_of(&mut s, 1.0, false, [340.0, 20.0, 620.0, 90.0], &many);
    let e = round_ext(&mut s, even(20.0), even(2.0), WHITE, 0.0);
    draw(&mut s, Quad { color: hex(0xffffff), a: e, b: g, ..Quad::new(rect(340.0, 20.0, 280.0, 70.0)) });
    // Radial with different radii, conic, a hard edge, and one that ends clear
    let g = gradient_of(&mut s, 2.0, false, [90.0, 160.0, 70.0, 40.0], &two);
    draw(&mut s, Quad { color: hex(0xffffff), b: g, ..Quad::new(rect(20.0, 110.0, 140.0, 100.0)) });
    let g = gradient_of(&mut s, 3.0, false, [240.0, 160.0, 0.75, 0.0], &two);
    let e = round_ext(&mut s, even(50.0), even(0.0), CLEAR, 0.0);
    draw(&mut s, Quad { color: hex(0xffffff), a: e, b: g, ..Quad::new(rect(190.0, 110.0, 100.0, 100.0)) });
    let hard = [stop(rgb(0xffcc00), 0.0), stop(rgb(0xffcc00), 0.5), stop(rgb(0x111111), 0.5), stop(rgb(0x111111), 1.0)];
    let g = gradient_of(&mut s, 1.0, false, [320.0, 110.0, 420.0, 210.0], &hard);
    draw(&mut s, Quad { color: hex(0xffffff), b: g, ..Quad::new(rect(320.0, 110.0, 100.0, 100.0)) });
    let fading = [stop(rgb(0xffffff), 0.0), stop(rgb(0xffffff).alpha(0.0), 1.0)];
    let g = gradient_of(&mut s, 1.0, false, [440.0, 0.0, 620.0, 0.0], &fading);
    draw(&mut s, Quad { color: hex(0xffffff), b: g, ..Quad::new(rect(440.0, 110.0, 180.0, 100.0)) });
    // Nearly one color, where steps would show
    let near = [stop(rgb(0x181818), 0.0), stop(rgb(0x202020), 1.0)];
    let g = gradient_of(&mut s, 1.0, false, [0.0, 0.0, 640.0, 0.0], &near);
    draw(&mut s, Quad { color: hex(0xffffff), b: g, ..Quad::new(rect(0.0, 230.0, 640.0, 35.0)) });
    draw(&mut s, Quad { color: hex(0xffffff), b: g, flags: 1, ..Quad::new(rect(0.0, 265.0, 640.0, 35.0)) });
    s
}

pub(crate) fn stripes(s: &mut Scene, r: Rect, clip: u32) {
    for i in 0..10 {
        let part = rect(r.x, r.y + r.h * i as f32 / 10.0, r.w, r.h / 10.0);
        let color = hex(if i % 2 == 0 { 0x3366ff } else { 0xffaa22 });
        draw(s, Quad { color, clip, ..Quad::new(part) });
    }
}

pub(crate) fn clip_to(s: &mut Scene, c: Clip) -> u32 {
    s.clips.push(c);
    s.clips.len() as u32 - 1
}

fn area(i: u32) -> Rect {
    rect(20.0 + (i % 5) as f32 * 122.0, 20.0 + (i / 5) as f32 * 120.0, 100.0, 100.0)
}

pub(crate) fn clips() -> Scene {
    let mut s = blank(640, 260, 0xffffff);
    let radii = Corners { tl: 30.0, tr: 0.0, br: 50.0, bl: 10.0 };
    let c = clip_to(&mut s, Clip { radii, ..Clip::new(area(0)) });
    stripes(&mut s, area(0), c);
    // Four behind each other
    let mut c = 0;
    let r = area(1);
    for i in 0..4 {
        let by = i as f32 * 12.0;
        let cut = rect(r.x + by, r.y, r.w - by, r.h - by);
        c = clip_to(&mut s, Clip { radii: corners(20.0), parent: c, ..Clip::new(cut) });
    }
    stripes(&mut s, r, c);
    // Turned
    let r = area(2);
    let x = around(&mut s, r.x + 50.0, r.y + 50.0, 0.09, 1.0, 1.0);
    let c = clip_to(&mut s, Clip { radii: corners(8.0), xform: x, ..Clip::new(grown(r, -14.0)) });
    stripes(&mut s, r, c);
    // Fading at the top by 40 and at the right by 20
    let radii = Corners { tl: 0.0, tr: 40.0, br: 20.0, bl: 0.0 };
    let c = clip_to(&mut s, Clip { radii, kind: ClipKind::Fade, ..Clip::new(area(3)) });
    stripes(&mut s, area(3), c);
    // A gradient's alpha
    let r = area(4);
    let place = [r.x + 50.0, r.y + 50.0, 50.0, 50.0];
    let g = gradient_of(&mut s, 2.0, false, place, &[stop(WHITE, 0.6), stop(CLEAR, 1.0)]);
    let c = clip_to(&mut s, Clip { kind: ClipKind::Mask, data: g, ..Clip::new(r) });
    stripes(&mut s, r, c);
    // A star
    let r = area(5);
    let star = [r.x + 50.0, r.y + 50.0, 45.0, 20.0];
    let ops = put(&mut s, &[[4.0, 0.0, 0.0, 3.0], star, [6.0, 0.0, 0.0, 0.0]]);
    let one = Corners { tl: 1.0, ..Corners::DEFAULT };
    let c = clip_to(&mut s, Clip { radii: one, kind: ClipKind::Sdf, data: ops, ..Clip::new(r) });
    stripes(&mut s, r, c);
    s
}

/// A picture with fine lines, to see how it looks smaller.
fn test_card(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - w as f32 * 0.5;
            let dy = y as f32 - h as f32 * 0.5;
            let ring = ((dx * dx + dy * dy) * 0.004).sin() * 0.5 + 0.5;
            let alpha = if (x / 16 + y / 16).is_multiple_of(8) { 0 } else { 255 };
            out.extend([(ring * 255.0) as u8, (255 * x / w) as u8, (255 * y / h) as u8, alpha]);
        }
    }
    out
}

pub(crate) fn images() -> Scene {
    let mut s = blank(640, 300, 0x334455);
    let card = test_card(256, 256);
    s.images.push(ImageChange::Add { id: ImageId { n: 1 }, w: 256, h: 256, rgba: card });
    let tiny = vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128];
    s.images.push(ImageChange::Add { id: ImageId { n: 2 }, w: 2, h: 2, rgba: tiny });
    let show = |r: Rect, b: u32| Quad { color: hex(0xffffff), shape: Shape::Image, b, ..Quad::new(r) };
    draw(&mut s, show(rect(10.0, 10.0, 256.0, 256.0), 1));
    let e = round_ext(&mut s, even(16.0), even(2.0), WHITE, 0.0);
    draw(&mut s, Quad { a: e, ..show(rect(280.0, 10.0, 100.0, 100.0), 1) });
    draw(&mut s, show(rect(390.0, 10.0, 40.0, 40.0), 1));
    draw(&mut s, show(rect(390.0, 60.0, 16.0, 16.0), 1));
    draw(&mut s, show(rect(440.0, 10.0, 60.0, 60.0), 2));
    // Only its alpha, in another color
    draw(&mut s, Quad { color: hex(0xffcc00), flags: 8, ..show(rect(510.0, 10.0, 100.0, 100.0), 1) });
    // Beyond the picture: clear, clamp, repeat, mirror
    let part = put(&mut s, &[[-0.5, -0.5, 2.0, 2.0]]);
    for i in 0..4u32 {
        let r = rect(280.0 + i as f32 * 90.0, 130.0, 80.0, 80.0);
        draw(&mut s, Quad { c: part, flags: i << 1, ..show(r, 1) });
    }
    let part = put(&mut s, &[[0.25, 0.25, 0.5, 0.5]]);
    let x = around(&mut s, 320.0, 255.0, 0.05, 1.0, 1.0);
    let r = rect(285.0, 230.0, 70.0, 50.0);
    draw(&mut s, Quad { color: hexa(0xffffff, 0.5), c: part, xform: x, ..show(r, 1) });
    s
}
