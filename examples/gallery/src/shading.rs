//! What the app's own shaders are good for.

use oxblood::{
    BLACK, Color, ImageId, Justify, Len, Motion, Role, SMOOTH, SNAPPY, ShaderId, ShaderInk, Steps, Ui, WHITE, Weight,
    Window, look, range, rect, rgb, shadow, style, vec2,
};

use crate::{
    drawing::{PHOTO_H, PHOTO_W},
    panel,
    shaders::{FOIL, Foil, HEAT, Heat, LENS, LIQUID, Lens, Liquid, PRESS, Press},
    wide_panel,
};

pub struct Shading {
    liquid: ShaderId,
    foil: ShaderId,
    press: ShaderId,
    heat: ShaderId,
    lens: ShaderId,
    photo: ImageId,
    /// Row by row from the top, see [`pulse`]
    pulse: Vec<f32>,
    filled: f32,
    split: f32,
    how: usize,
    lines: f32,
    soft: bool,
    zoom: f32,
}

impl Shading {
    pub fn new(win: &mut Window, photo: ImageId) -> Self {
        Self {
            liquid: win.add_shader(&LIQUID),
            foil: win.add_shader(&FOIL),
            press: win.add_shader(&PRESS),
            heat: win.add_shader(&HEAT),
            lens: win.add_shader(&LENS),
            photo,
            pulse: pulse(),
            filled: 0.6,
            split: 0.45,
            how: 0,
            lines: 8.0,
            soft: true,
            zoom: 1.8,
        }
    }
}

const PULSE_W: u32 = 48;
const PULSE_H: u32 = 16;

/// When each beat is, how strong and how wide.
const BEATS: [(f32, f32, f32); 6] =
    [(6.0, 0.9, 2.2), (11.0, 0.5, 3.0), (22.0, 1.0, 2.4), (27.0, 0.6, 3.2), (38.0, 0.85, 2.2), (43.0, 0.45, 3.0)];

/// Numbers for the heat map: beats that fade towards the higher tones.
fn pulse() -> Vec<f32> {
    let mut out = Vec::with_capacity((PULSE_W * PULSE_H) as usize);
    for y in 0..PULSE_H {
        for x in 0..PULSE_W {
            let tone = (PULSE_H - 1 - y) as f32 / PULSE_H as f32;
            let mut v = 0.06;
            for (at, high, wide) in BEATS {
                let away = (x as f32 - at - 3.0 * tone) / wide;
                v += high * (-away * away - tone * tone * 5.0).exp();
            }
            v += 0.015 * (x as f32 * 1.7 + y as f32 * 2.3).sin();
            out.push(v.clamp(0.0, 1.0));
        }
    }
    out
}

fn four(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, 1.0]
}

pub fn page(s: &mut Shading, ui: &mut Ui) {
    let t = ui.theme;
    ui.grid(style().cols(2).gap(24.0), |ui| {
        panel(ui, "A gauge that's alive", |ui| gauge(s, ui));
        panel(ui, "Foil under the pointer", |ui| {
            ui.row(style().w(Len::Fill).h(200.0).center(), |ui| foil_card(s, ui));
            ui.text("Move the pointer over the card", style().fg(t.muted).size(12.0));
        });
        panel(ui, "A picture in print", |ui| print(s, ui));
        panel(ui, "A heat map", |ui| heat_map(s, ui));
        wide_panel(ui, "A lens over anything", 2, |ui| lens_over(s, ui));
    });
}

fn gauge(s: &mut Shading, ui: &mut Ui) {
    let time = if ui.reduced_motion { 0.0 } else { ui.elapsed(0.0) as f32 };
    // It sloshes as long as the level is on its way
    let level = ui.animate("level", s.filled, Motion::Spring { response: 0.9, bounce: 0.25 });
    let slosh = ui.animate("slosh", ((s.filled - level).abs() * 5.0).min(1.0), SMOOTH);
    let label = format!("A bag, {}% full", (s.filled * 100.0).round() as u32);
    ui.canvas(style().w(Len::Fill).h(200.0).radius(12.0).clip(true).role(Role::Image).label(label), |p| {
        let bag = Liquid {
            time,
            level: level.clamp(0.0, 1.0),
            slosh: slosh.clamp(0.0, 1.0),
            ink: four(rgb(0xfa0f26)),
            night: four(rgb(0x0b0b0b)),
        };
        p.shader(s.liquid, rect(0.0, 0.0, p.size.x, p.size.y), &bag.numbers(), &[], ShaderInk::DEFAULT);
    });
    ui.slider("Filled", &mut s.filled, range(0.0, 1.0, Steps::DEFAULT), style());
}

/// The light follows the pointer, and rests in a corner when there's none.
fn foil_card(s: &Shading, ui: &mut Ui) {
    let card = style().key("card").role(Role::Group).label("Crimson Pact").w(132.0).h(196.0).radius(14.0).clip(true);
    let card = card.border(1.0).border_color(rgb(0xffd7a8).alpha(0.5)).hover(look().scale(1.03));
    ui.stack(card.shadow(shadow().y(8.0).blur(24.0).color(BLACK.alpha(0.4))), |ui| {
        let on = ui.hovered();
        let at = ui.at();
        let x = ui.animate("x", if on { at.x / 132.0 } else { 0.2 }, Motion::Default);
        let y = ui.animate("y", if on { at.y / 196.0 } else { 0.15 }, Motion::Default);
        let lit = ui.animate("lit", if on { 1.0 } else { 0.45 }, SMOOTH);
        ui.canvas(style().fill().role(Role::Image).label(" "), |p| {
            let foil = Foil { light: vec2(x, y), lit, base: four(rgb(0x5a0d20)) };
            p.shader(s.foil, rect(0.0, 0.0, p.size.x, p.size.y), &foil.numbers(), &[], ShaderInk::DEFAULT);
        });
        ui.col(style().fill().justify(Justify::End).ghost(true), |ui| {
            let foot = style().w(Len::Fill).pad_x(12.0).pad_y(10.0).gap(2.0).bg(rgb(0x1c0710).alpha(0.86));
            ui.col(foot, |ui| {
                ui.text("Crimson Pact", style().fg(WHITE).weight(Weight::Semibold).size(13.0));
                ui.text("★★★★★", style().fg(rgb(0xffc36b)).size(11.0));
            });
        });
    });
}

fn print(s: &mut Shading, ui: &mut Ui) {
    let (ink, paper) = match s.how {
        0 => (rgb(0x7a0f22), rgb(0xf6e7d8)),
        _ => (rgb(0x2a0a2e), rgb(0xffb38a)),
    };
    let picture = style().w(Len::Fill).h(200.0).radius(12.0).clip(true).role(Role::Image);
    ui.canvas(picture.label("A moon over hills, partly printed"), |p| {
        let print = Press {
            photo: s.photo.n as f32,
            split: s.split,
            how: s.how as f32,
            shape: PHOTO_W as f32 / PHOTO_H as f32,
            ink: four(ink),
            paper: four(paper),
        };
        p.shader(s.press, rect(0.0, 0.0, p.size.x, p.size.y), &print.numbers(), &[], ShaderInk::DEFAULT);
    });
    ui.slider("Split", &mut s.split, range(0.0, 1.0, Steps::DEFAULT), style());
    ui.segmented("Print", &mut s.how, &["Dots", "Inks", "Pixels"], style().w(Len::Fill));
}

fn heat_map(s: &mut Shading, ui: &mut Ui) {
    let picture = style().w(Len::Fill).h(200.0).radius(12.0).clip(true).role(Role::Image);
    ui.canvas(picture.label("A pulse over time, higher tones above"), |p| {
        let map =
            Heat { cells: vec2(PULSE_W as f32, PULSE_H as f32), lines: s.lines, soft: if s.soft { 1.0 } else { 0.0 } };
        p.shader(s.heat, rect(0.0, 0.0, p.size.x, p.size.y), &map.numbers(), &s.pulse, ShaderInk::DEFAULT);
    });
    ui.slider("Lines", &mut s.lines, range(0.0, 16.0, Steps::DEFAULT.step(1.0)), style().disabled(!s.soft));
    ui.switch("Smooth", &mut s.soft, style());
}

/// The canvas lies over everything else in the box, and its shader reads what's painted there.
fn lens_over(s: &mut Shading, ui: &mut Ui) {
    let t = ui.theme;
    let under = style().key("lens").role(Role::Group).label("Under the lens").w(Len::Fill).h(200.0);
    ui.stack(under.radius(12.0).clip(true).bg(t.panel), |ui| {
        let on = ui.hovered();
        let at = ui.at();
        let x = ui.animate("x", if on { at.x } else { 96.0 }, SNAPPY);
        let y = ui.animate("y", if on { at.y } else { 92.0 }, SNAPPY);
        ui.block(style().image(s.photo).fill().label(" "));
        ui.col(style().fill().pad(16.0).gap(6.0).justify(Justify::Center), |ui| {
            ui.text("Under the lens", style().fg(WHITE).size(18.0).bold());
            ui.text("Text and pictures, whatever is painted before it", style().fg(WHITE).size(12.0));
        });
        ui.canvas(style().fill().ghost(true).role(Role::Image).label("A lens"), |p| {
            let glass = Lens { middle: vec2(x, y), radius: 62.0, zoom: s.zoom };
            let behind = ShaderInk::DEFAULT.behind(true);
            p.shader(s.lens, rect(0.0, 0.0, p.size.x, p.size.y), &glass.numbers(), &[], behind);
        });
    });
    ui.slider("Zoom", &mut s.zoom, range(1.0, 3.0, Steps::DEFAULT), style());
}
