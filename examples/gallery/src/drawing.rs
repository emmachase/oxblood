use oxblood::{
    Align, BLACK, BlurBy, Cap, Corners, Edges, ImageId, Ink, Justify, Keeping, Len, Place, SdfJoin, ShaderId,
    ShaderInk, Steps, Ui, WHITE, Weight, Window, conic, edges, linear, look, radial, range, rect, rgb, shadow, style,
    vec2,
};

use crate::{
    months::{Months, month_slider},
    panel,
    shaders::{FLOW, Flow},
};

pub struct Drawing {
    flow: ShaderId,
    pub photo: ImageId,
    melt: f32,
    soft: f32,
    reach: f32,
    months: Months,
}

impl Drawing {
    pub fn new(win: &mut Window) -> Self {
        Self {
            flow: win.add_shader(&FLOW),
            photo: win.ui.images.add(PHOTO_W, PHOTO_H, photo(), Keeping::DEFAULT),
            melt: 14.0,
            soft: 20.0,
            reach: 180.0,
            months: Months::default(),
        }
    }
}

pub const PHOTO_W: u32 = 800;
pub const PHOTO_H: u32 = 500;

/// A moon over hills, computed so that no file is needed.
fn photo() -> Vec<u8> {
    let mut out = Vec::with_capacity(PHOTO_W as usize * PHOTO_H as usize * 4);
    for y in 0..PHOTO_H {
        for x in 0..PHOTO_W {
            let u = x as f32 / PHOTO_H as f32;
            let v = y as f32 / PHOTO_H as f32;
            let d = ((u - 1.1) * (u - 1.1) + (v - 0.35) * (v - 0.35)).sqrt();
            let c = rgb(0x1b1030)
                .mix(rgb(0xe2574c), v * v)
                .mix(rgb(0xffe9d6), ((0.17 - d) * 300.0).clamp(0.0, 1.0))
                .mix(rgb(0xffb199), ((0.5 - d) * 0.7).clamp(0.0, 1.0))
                .mix(rgb(0x3a1430), ((v - 0.72 - 0.07 * (u * 5.0).sin()) * 400.0).clamp(0.0, 1.0))
                .mix(rgb(0x1a0a1a), ((v - 0.82 - 0.06 * (u * 7.0 + 2.0).sin()) * 400.0).clamp(0.0, 1.0));
            out.extend([(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, 255]);
        }
    }
    out
}

fn tile(ui: &mut Ui, name: &str, body: impl FnOnce(&mut Ui)) {
    let t = ui.theme;
    ui.col(style().key(name).gap(8.0).align(Align::Center), |ui| {
        body(ui);
        ui.text(name, style().size(12.0).fg(t.muted));
    });
}

const CLOCK: &str = "~2 M21 12a9 9 0 1 1-18 0a9 9 0 0 1 18 0z|~2 M12 7v5l3 2";
const LOGO: &str = "#ffc36b M2 6h9v12h-9z|#d11f3a ! M13 6h9v12h-9zM15 8h5v8h-5z|~1.5 M2 21h20";

pub fn page(d: &mut Drawing, ui: &mut Ui) {
    panel(ui, "Boxes", |ui| {
        ui.grid(style().col_min(130.0).gap(20.0).align(Align::Center), boxes);
    });
    // One column in a narrow window, and three in a wide one. The stars need the most room
    ui.grid(style().col_min(372.0).gap(24.0), |ui| {
        panel(ui, "A slider made of layers", |ui| {
            ui.row(style().w(Len::Fill).justify(Justify::Center), |ui| {
                month_slider(&mut d.months, ui);
            });
        });
        panel(ui, "A shape from distances", |ui| drops(d, ui));
        panel(ui, "Lines and stars", lines_and_stars);
        panel(ui, "A picture behind glass", |ui| glass(d, ui));
        panel(ui, "A blur that grows with the distance", |ui| growing_blur(d, ui));
        panel(ui, "Its own shader", |ui| currents(d, ui));
    });
}

fn boxes(ui: &mut Ui) {
    let t = ui.theme;
    let card = || style().w(110.0).h(80.0).radius(14.0);
    tile(ui, "Linear", |ui| ui.block(card().gradient(linear(rgb(0xff8a5c), t.accent, 0.125))));
    tile(ui, "Radial", |ui| ui.block(card().gradient(radial(rgb(0xffd7a8), rgb(0x7a1230)))));
    tile(ui, "Conic", |ui| {
        ui.block(style().w(80.0).h(80.0).radius(40.0).gradient(conic(t.accent, rgb(0xffc36b))));
    });
    tile(ui, "Shadow", |ui| {
        ui.block(card().bg(t.raised).shadow(shadow().y(10.0).blur(30.0).color(BLACK.alpha(0.5))));
    });
    tile(ui, "Glow", |ui| {
        let glow = shadow().blur(26.0).color(t.accent.alpha(0.7));
        ui.block(card().bg(t.raised).border(1.0).border_color(t.accent).shadow(glow));
    });
    tile(ui, "Corners", |ui| {
        let leaf = Corners { tl: 40.0, tr: 4.0, br: 40.0, bl: 4.0 };
        ui.block(style().w(110.0).h(80.0).corners(leaf).bg(t.accent));
    });
    tile(ui, "Room for a dot", |ui| {
        let face = ui.outline(|s| {
            s.oval(Edges::DEFAULT, SdfJoin::DEFAULT);
            s.child("dot", |s| s.cut_oval(edges(-4.0), SdfJoin::DEFAULT));
        });
        ui.stack(style().w(80.0).h(80.0).outline(face).gradient(linear(rgb(0xff8a7a), t.accent, 0.25)), |ui| {
            let dot = style().key("dot").place(Place::Absolute).right(2.0).bottom(2.0).w(20.0).h(20.0).radius(10.0);
            ui.block(dot.bg(t.good).hover(look().scale(1.4)));
        });
    });
    tile(ui, "Icons", |ui| {
        ui.row(style().gap(12.0).h(80.0).align(Align::Center), |ui| {
            ui.icon(CLOCK, style().w(36.0).label("Clock"));
            ui.icon(LOGO, style().w(36.0).label("Logo"));
        });
    });
}

fn drops(d: &mut Drawing, ui: &mut Ui) {
    let t = ui.theme;
    let now = ui.elapsed(0.0) as f32;
    ui.canvas(style().fill().min_h(150.0).label("Two drops that melt together"), |p| {
        let m = p.size.scale(0.5);
        let a = now * 1.2;
        p.sdf(Ink::DEFAULT.gradient(linear(rgb(0xff7a6b), t.accent, 0.25)), |s| {
            s.circle(vec2(m.x - 34.0 * a.cos(), m.y), 34.0, SdfJoin::DEFAULT);
            let small = vec2(m.x + 44.0 * a.cos(), m.y + 14.0 * a.sin());
            s.join_circle(small, 24.0, SdfJoin::DEFAULT.smooth(d.melt));
            s.cut_circle(vec2(m.x, m.y - 10.0), 8.0, SdfJoin::DEFAULT.smooth(4.0));
        });
    });
    ui.slider("Melt", &mut d.melt, range(0.0, 40.0, Steps::DEFAULT), style());
}

fn lines_and_stars(ui: &mut Ui) {
    let t = ui.theme;
    ui.canvas(style().w(Len::Fill).h(190.0).label("A curve, a dashed line, a pie and stars"), |p| {
        let points: Vec<_> = (0..80)
            .map(|i| {
                let x = i as f32 / 79.0;
                vec2(x * p.size.x, 50.0 - 34.0 * (x * 14.0).sin() * (1.0 - x * 0.7))
            })
            .collect();
        p.polyline(&points, Ink::DEFAULT.width(3.0).color(t.accent).cap(Cap::Round));
        let dashed = Ink::DEFAULT.width(2.0).color(t.muted).dash(8.0).space(6.0);
        p.line(vec2(0.0, 100.0), vec2(p.size.x, 100.0), dashed);
        p.pie(vec2(34.0, 150.0), 28.0, -0.25, 0.7, Ink::DEFAULT.color(t.good));
        for i in 0..4 {
            let at = vec2(110.0 + i as f32 * 62.0, 150.0);
            p.sdf(Ink::DEFAULT.color(rgb(0xffc36b)), |s| s.star(at, 26.0, 12.0, 5 + i, -0.25, SdfJoin::DEFAULT));
        }
    });
}

fn glass(d: &Drawing, ui: &mut Ui) {
    let photo = style().w(Len::Fill).h(200.0).radius(14.0).clip(true).image(d.photo).label("A moon over hills");
    ui.stack(photo.align(Align::Center).justify(Justify::End), |ui| {
        let pane = style().w(Len::Part(0.8)).pad(14.0).radius(12.0).backdrop(14.0).bg(WHITE.alpha(0.16));
        ui.col(pane.border(1.0).border_color(WHITE.alpha(0.3)).fg(WHITE).y(-14.0), |ui| {
            ui.text("Full moon", style().weight(Weight::Semibold));
            ui.text("What's behind is blurred as it moves", style().size(12.0));
        });
    });
}

fn growing_blur(d: &mut Drawing, ui: &mut Ui) {
    ui.stack(style().w(Len::Fill).h(200.0).radius(14.0).clip(true).center(), |ui| {
        let near = ui.outline(|s| s.beside("picture", |s| s.fill(16.0, SdfJoin::DEFAULT)));
        let far = BlurBy::DEFAULT.from(near).reach(d.reach);
        ui.block(style().fill().image(d.photo).label(" ").blur(d.soft).blur_by(far));
        let picture = style().key("picture").w(128.0).h(80.0).radius(16.0).image(d.photo).label("A moon over hills");
        ui.block(picture.border(1.0).border_color(WHITE.alpha(0.4)).hover(look().scale(1.35)));
    });
    ui.slider("Strength", &mut d.soft, range(0.0, 40.0, Steps::DEFAULT), style());
    ui.slider("Reach", &mut d.reach, range(20.0, 400.0, Steps::DEFAULT), style());
}

fn currents(d: &Drawing, ui: &mut Ui) {
    let t = ui.theme;
    let now = ui.elapsed(0.0) as f32;
    ui.canvas(style().w(Len::Fill).h(200.0).label("Slow warm currents"), |p| {
        let bright = [t.accent.r, t.accent.g, t.accent.b, 1.0];
        let flow = Flow { time: now, dark: [0.13, 0.03, 0.07, 1.0], bright };
        p.shader(d.flow, rect(0.0, 0.0, p.size.x, p.size.y), &flow.numbers(), &[], ShaderInk::DEFAULT);
    });
}
