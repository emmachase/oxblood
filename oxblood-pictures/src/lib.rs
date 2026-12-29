//! Scenes made by hand that show everything a renderer has to be able to do, and some to measure with.

#![forbid(unsafe_code)]

mod book;
mod effects;
mod scenes;
mod shaders;
mod text;

use oxblood_core::{Fonts, Quad, Scene, ShaderId, Step, WHITE, rect, rgb};

use book::{aside, blank, draw, even, hex, hexa, round_ext};
pub use effects::clear_pane;
use effects::{confetti, grows, pane};
pub use shaders::{PANE, Pane, RINGS, Rings};

pub struct Page {
    pub name: &'static str,
    pub scene: Scene,
}

/// `rings` and `pane` are the renderer's ids for [`RINGS`] and [`PANE`]. The pages belong to one renderer, in this
/// order: what's in an atlas or a picture is only sent once.
pub fn pages(rings: ShaderId, pane: ShaderId, fonts: &dyn Fonts) -> Vec<Page> {
    let page = |name, scene| Page { name, scene };
    vec![
        page("boxes", scenes::boxes()),
        page("shadows", scenes::shadows()),
        page("strokes", scenes::strokes()),
        page("paths", scenes::paths()),
        page("gradients", scenes::gradients()),
        page("clips", scenes::clips()),
        page("images", scenes::images()),
        page("text", text::text(fonts)),
        page("layers", effects::layers()),
        page("stacked", scenes::stacked()),
        page("growing", effects::growing()),
        page("custom", effects::customs(rings)),
        page("panes", effects::panes(pane)),
    ]
}

/// Like a window full of rows of text: mostly glyphs, some boxes with corners, borders and shadows. With a
/// `blur` all of it is blurred at the end.
pub fn busy(w: u32, h: u32, count: u32, blur: f32, fonts: &dyn Fonts) -> Scene {
    let glyphs = text::text(fonts);
    let mut s = blank(w, h, 0x202428);
    s.atlas = glyphs.atlas;
    let e = round_ext(&mut s, even(6.0), even(1.0), rgb(0x556677), 0.0);
    let across = w / 12;
    for i in 0..count {
        let x = ((i % across) * 12) as f32;
        let y = ((i / across) * 20 % (h - 20)) as f32;
        if i % 10 == 0 {
            draw(&mut s, Quad { color: hex(0x303840), a: e, ..Quad::new(rect(x, y, 60.0, 18.0)) });
        } else {
            let g = glyphs.quads[i as usize % glyphs.quads.len()];
            draw(&mut s, Quad { rect: rect(x + 1.0, y + 2.0, g.rect.w, g.rect.h), ..g });
        }
    }
    if blur > 0.0 {
        let q = aside(&mut s, Quad { color: hex(0xffffff), ..Quad::new(rect(0.0, 0.0, w as f32, h as f32)) });
        s.steps.push(Step::Backdrop { quad: q, blur, by: 0 });
    }
    s
}

/// The same page with a blur that grows with the distance from a box in the middle, as a backdrop, or in a layer that
/// can be kept.
pub fn busy_growing(w: u32, h: u32, count: u32, blur: f32, layer: bool, fonts: &dyn Fonts) -> Scene {
    let mut s = busy(w, h, count, 0.0, fonts);
    let whole = rect(0.0, 0.0, w as f32, h as f32);
    let c = whole.center();
    let by = grows(&mut s, rect(c.x - 400.0, c.y - 300.0, 800.0, 600.0), 32.0, 0, 1000.0);
    if layer {
        s.steps.insert(0, Step::Begin { bounds: whole, opacity: 1.0, blur, clip: 0, keep: 1, by });
        s.steps.push(Step::End);
    } else {
        let q = aside(&mut s, Quad { color: hex(0xffffff), ..Quad::new(whole) });
        s.steps.push(Step::Backdrop { quad: q, blur, by });
    }
    s
}

/// The same page under one pane of a shader that reads what's behind it and `count` values.
pub fn busy_under_pane(w: u32, h: u32, count: u32, id: ShaderId, values: u32, fonts: &dyn Fonts) -> Scene {
    let mut s = busy(w, h, count, 0.0, fonts);
    let list: Vec<f32> = (0..values).map(|i| (i % 100) as f32 * 0.01).collect();
    let u = Pane { mirror: 1.0, bars: 0.5, ..Pane::default() };
    pane(&mut s, id, u, &list, Quad { color: hex(0xffffff), ..Quad::new(rect(0.0, 0.0, w as f32, h as f32)) });
    s
}

/// Things under glass that moves with `t`
pub fn moving(w: u32, h: u32, t: f32) -> Scene {
    let mut s = blank(w, h, 0x26303a);
    confetti(&mut s, rect(10.0, 10.0, w as f32 - 20.0, h as f32 - 20.0));
    let r = rect(40.0 + (t * 0.05).sin() * 30.0 + 100.0, 60.0, 260.0, 200.0);
    let e = round_ext(&mut s, even(20.0), even(1.0), WHITE.alpha(0.5), 0.0);
    let q = aside(&mut s, Quad { color: hex(0xffffff), a: e, ..Quad::new(r) });
    s.steps.push(Step::Backdrop { quad: q, blur: 14.0, by: 0 });
    draw(&mut s, Quad { color: hexa(0xffffff, 0.15), a: e, ..Quad::new(r) });
    s
}
