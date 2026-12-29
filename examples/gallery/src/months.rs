use std::f32::consts::TAU;

use oxblood as ox;
use oxblood::{
    Align, BLACK, Cursor, Edges, Ink, Meaning, Motion, Paint, Place, Role, SNAPPY, SdfJoin, Steps, Ui, Vec2, WHITE,
    edges, linear, look, radial, range, rgb, shadow, style, vec2,
};

/// How many months the round slider is at.
pub struct Months {
    count: f32,
    /// How far from the pointer the handle was taken, in turns
    grab: f32,
}

impl Default for Months {
    fn default() -> Self {
        Self { count: 7.0, grab: 0.0 }
    }
}

/// The lane is a ring between these, all in points
const LANE_OUT: f32 = 150.0;
const LANE_IN: f32 = 90.0;
const LANE_MIDDLE: f32 = 120.0;
const HANDLE: f32 = 20.0;

/// Where `part` of the lane is, from the top and clockwise.
fn on_lane(part: f32) -> Vec2 {
    let a = (part - 0.25) * TAU;
    vec2(LANE_OUT + LANE_MIDDLE * a.cos(), LANE_OUT + LANE_MIDDLE * a.sin())
}

/// 1 to 12 months on a ring. The lane, the arc and the handle are nodes: the lane takes the pointer and the keys, and
/// cuts the glow of the arc. All of the light is in [`Ui::paints`].
pub fn month_slider(m: &mut Months, ui: &mut Ui) -> bool {
    let was = m.count;
    let word = if was == 1.0 { "month" } else { "months" };
    ui.stack(style().w(LANE_OUT * 2.0).h(LANE_OUT * 2.0).center(), |ui| {
        ui.col(style().align(Align::Center).pad_b(12.0), |ui| {
            let number = style().size(100.0).bold().line_height(0.9).layout_motion(Motion::None);
            ui.text(&(m.count as u32).to_string(), number);
            ui.text(word, style().size(20.0).bold().line_height(1.1));
        });
        lane(m, ui, word);
    });
    m.count != was
}

fn lane(m: &mut Months, ui: &mut Ui, word: &str) {
    let t = ui.theme;
    let months = range(1.0, 12.0, Steps::DEFAULT.step(1.0));
    let ring = ui.outline(|s| {
        s.oval(Edges::DEFAULT, SdfJoin::DEFAULT);
        s.cut_oval(edges(LANE_OUT - LANE_IN), SdfJoin::DEFAULT);
    });
    let depth = ui.paints(&[
        Paint::Shadow(shadow().color(BLACK.alpha(0.38)).y(-5.0).blur(6.6).spread(-2.0)),
        Paint::Gradient(linear(BLACK.alpha(0.13), BLACK.alpha(0.02), 0.25).s0(0.1).s1(0.9)),
        Paint::InnerShadow(shadow().color(BLACK.alpha(0.34)).y(20.0).blur(28.0).spread(-12.0)),
    ]);
    let lane = style().key("months").role(Role::Slider).label("Months").place(Place::Absolute).left(0.0).top(0.0);
    let lane = lane.fill().clip(true).outline(ring).paints(depth).focusable(true).cursor(Cursor::Pointer);
    ui.stack(lane.focus(look().shadow(shadow().color(t.accent).spread(2.0))), |ui| {
        // Where the pointer is on the ring, the way around that's nearest to where the handle is
        let s = ui.signals();
        let away = ui.at().sub(vec2(LANE_OUT, LANE_OUT));
        let turn = away.y.atan2(away.x) / TAU + 0.25;
        let now = m.count / months.to;
        if s.press_started {
            let off = now - turn - (now - turn).round();
            let taken = off.abs() * LANE_MIDDLE * TAU < HANDLE;
            m.grab = if taken { off } else { 0.0 };
            if !taken {
                m.count = months.snap((turn - turn.floor()) * months.to);
            }
        }
        let moved = ui.drag_total() != Vec2::DEFAULT;
        if s.pressed && moved {
            let at = (turn + m.grab + (now - turn - m.grab).round()).clamp(1.0 / months.to, 1.0);
            m.count = (at * months.to).round();
            ui.drive("part", at);
        }
        ui.slide_by_keys(&mut m.count, months);
        ui.slide_by_wheel(&mut m.count, months);
        ui.describe(Meaning {
            value: format!("{} {word}", m.count as u32).into(),
            now: m.count,
            min: 1.0,
            max: 12.0,
            step: 1.0,
            ..Meaning::DEFAULT
        });
        let part = ui.animate("part", m.count / months.to, SNAPPY);

        ui.canvas(style().fill(), |p| {
            for i in 0..12 {
                p.circle(on_lane(i as f32 / 12.0), 2.0, Ink::DEFAULT.color(t.text.alpha(0.6)));
            }
        });
        arc(ui, part);
        handle(ui, part, s.pressed);
    });
}

/// The lit part of the lane.
fn arc(ui: &mut Ui, part: f32) {
    let filled = ui.outline(|s| {
        s.from(ox::From::Center, |s| {
            s.arc(Vec2::DEFAULT, LANE_MIDDLE, -0.25, part, LANE_OUT - LANE_IN - 6.0, SdfJoin::DEFAULT);
        });
    });
    let middle = vec2(0.5, 0.5);
    let shine = rgb(0xe55882);
    let glow = ui.paints(&[
        Paint::Shadow(shadow().color(rgb(0xfd2149)).blur(64.0).spread(14.0)),
        Paint::Shadow(shadow().color(BLACK.alpha(0.68)).y(1.5).blur(3.7)),
        Paint::Gradient(radial(rgb(0xae0253), rgb(0xff3453)).radius(middle).s0(0.61).s1(0.88)),
        Paint::Gradient(radial(shine, shine.alpha(0.0)).at(vec2(0.5, 0.41)).radius(middle).s0(0.51).s1(0.7)),
        Paint::InnerShadow(shadow().color(rgb(0xff2d42)).y(4.2).blur(20.0).spread(-2.4)),
    ]);
    ui.block(style().place(Place::Absolute).left(0.0).top(0.0).fill().outline(filled).paints(glow));
}

fn handle(ui: &mut Ui, part: f32, pressed: bool) {
    let at = on_lane(part);
    let knob = ui.paints(&[
        Paint::Shadow(shadow().color(BLACK.alpha(0.4)).blur(4.0)),
        Paint::Gradient(linear(rgb(0xd4d1d5), rgb(0xfffcff), 0.25)),
        Paint::InnerShadow(shadow().color(WHITE).blur(1.0).spread(2.0)),
    ]);
    let handle = style().key("handle").place(Place::Absolute).left(at.x - HANDLE).top(at.y - HANDLE);
    let handle = handle.w(HANDLE * 2.0).h(HANDLE * 2.0).radius(HANDLE).paints(knob).layout_motion(Motion::None);
    ui.block(handle.scale(if pressed { 1.2 } else { 1.0 }).hover(look().scale(1.2)));
}
