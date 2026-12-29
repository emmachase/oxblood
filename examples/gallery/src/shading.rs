//! What the app's own shaders are good for.

use oxblood::{
    BLACK, Color, ImageId, Justify, Len, Motion, Role, SMOOTH, SNAPPY, ShaderId, ShaderInk, Steps, Ui, WHITE, Weight,
    Window, look, range, rect, rgb, shadow, style, vec2,
};

use crate::{
    panel,
    shaders::{CELLS, Cells, FOIL, Foil, HEAT, Heat, LENS, LIQUID, Lens, Liquid},
    wide_panel,
};

pub struct Shading {
    liquid: ShaderId,
    foil: ShaderId,
    cells: ShaderId,
    heat: ShaderId,
    lens: ShaderId,
    photo: ImageId,
    /// Row by row from the top, see [`land`]
    land: Vec<f32>,
    filled: f32,
    focus: f32,
    lines: f32,
    soft: bool,
    zoom: f32,
}

impl Shading {
    pub fn new(win: &mut Window, photo: ImageId) -> Self {
        Self {
            liquid: win.add_shader(&LIQUID),
            foil: win.add_shader(&FOIL),
            cells: win.add_shader(&CELLS),
            heat: win.add_shader(&HEAT),
            lens: win.add_shader(&LENS),
            photo,
            land: land(),
            filled: 0.6,
            focus: 5.5,
            lines: 16.0,
            soft: true,
            zoom: 1.8,
        }
    }
}

const LAND_W: u32 = 44;
const LAND_H: u32 = 20;

/// Where it's warm: the middle, how far across and down it reaches, how it's turned, and how warm.
const WARM: [(f32, f32, f32, f32, f32, f32); 9] = [
    (9.0, 12.5, 6.5, 3.4, -0.5, 0.74),
    (14.0, 7.0, 3.0, 2.2, 0.4, 0.46),
    (3.0, 4.0, 4.0, 2.6, 0.9, 0.26),
    (29.0, 7.5, 7.0, 3.6, 0.35, 0.86),
    (33.5, 9.0, 2.6, 2.0, 0.0, 0.34),
    (23.0, 15.5, 5.0, 2.2, -0.2, 0.42),
    (40.0, 16.0, 4.6, 3.0, -0.7, 0.55),
    (41.0, 3.0, 3.4, 2.4, 0.5, 0.30),
    (18.5, 1.5, 4.5, 1.8, 0.1, 0.24),
];

/// Numbers for the heat map: warm places that run into each other.
fn land() -> Vec<f32> {
    let warmth = |x: f32, y: f32| {
        let sum: f32 = WARM
            .iter()
            .map(|&(at_x, at_y, w, h, turn, high)| {
                let (sin, cos) = turn.sin_cos();
                let (dx, dy) = (x - at_x, y - at_y);
                let (along, across) = ((dx * cos + dy * sin) / w, (dy * cos - dx * sin) / h);
                high * (-along * along - across * across).exp()
            })
            .sum();
        // Uneven ground, so that no line is an ellipse
        let ground = (x * 0.55 + (y * 0.6).sin() * 1.3).sin() * (y * 0.7 - (x * 0.35).cos()).cos();
        (0.05 + sum + ground * 0.045).clamp(0.0, 1.0)
    };
    (0..LAND_H).flat_map(|y| (0..LAND_W).map(move |x| (x as f32, y as f32))).map(|(x, y)| warmth(x, y)).collect()
}

fn four(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, 1.0]
}

pub fn page(s: &mut Shading, ui: &mut Ui) {
    let t = ui.theme;
    ui.grid(style().cols(2).gap(24.0), |ui| {
        wide_panel(ui, "A scene in a box", 2, |ui| vessel(s, ui));
        panel(ui, "A gauge that's alive", |ui| gauge(s, ui));
        panel(ui, "Foil under the pointer", |ui| {
            ui.row(style().w(Len::Fill).h(200.0).center(), |ui| foil_card(s, ui));
            ui.text("Move the pointer over the card", style().fg(t.muted).size(12.0));
        });
        panel(ui, "A heat map", |ui| heat_map(s, ui));
        panel(ui, "A lens over anything", |ui| lens_over(s, ui));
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

/// The pointer moves the eye.
fn vessel(s: &mut Shading, ui: &mut Ui) {
    let time = if ui.reduced_motion { 0.0 } else { ui.elapsed(0.0) as f32 };
    let picture = style().key("vessel").w(Len::Fill).h(300.0).radius(12.0).clip(true).role(Role::Image);
    ui.stack(picture.label("Red cells in a vessel"), |ui| {
        let (on, at, laid) = (ui.hovered(), ui.at(), ui.laid());
        let part = |at: f32, of: f32| if on && of > 0.0 { at / of * 2.0 - 1.0 } else { 0.0 };
        let x = ui.animate("x", part(at.x, laid.w), SMOOTH);
        let y = ui.animate("y", -part(at.y, laid.h), SMOOTH);
        ui.canvas(style().fill().ghost(true), |p| {
            let cells = Cells { time, focus: s.focus, look: vec2(x, y), photo: s.photo.n as f32 };
            p.shader(s.cells, rect(0.0, 0.0, p.size.x, p.size.y), &cells.numbers(), &[], ShaderInk::DEFAULT);
        });
    });
    ui.slider("Focus", &mut s.focus, range(3.0, 14.0, Steps::DEFAULT), style());
}

fn heat_map(s: &mut Shading, ui: &mut Ui) {
    let picture = style().w(Len::Fill).h(200.0).radius(12.0).clip(true).role(Role::Image);
    ui.canvas(picture.label("Where it's warm"), |p| {
        let map =
            Heat { cells: vec2(LAND_W as f32, LAND_H as f32), lines: s.lines, soft: if s.soft { 1.0 } else { 0.0 } };
        p.shader(s.heat, rect(0.0, 0.0, p.size.x, p.size.y), &map.numbers(), &s.land, ShaderInk::DEFAULT);
    });
    ui.slider("Lines", &mut s.lines, range(0.0, 32.0, Steps::DEFAULT.step(4.0)), style().disabled(!s.soft));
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
