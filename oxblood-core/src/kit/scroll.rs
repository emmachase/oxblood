//! Scroll areas with bars: `ui.scroll(style().h(Len::Fill), |ui| ..)`.
//!
//! A node with `scroll_y` scrolls by itself, with the wheel, fingers, keys and [`Ui::scroll_to`]. The bars are asked for
//! with `ui.scroll`, for three reasons: they're nodes that have to stand still beside what scrolls, so there has to be a
//! box around both. Lists only know themselves where they are among millions of rows. And an app without bars doesn't
//! contain them.

use crate::*;

impl Ui {
    /// A scroll area with bars where there's more than fits. Scrolls up and down when the style doesn't say how. Size,
    /// place and looks of the style are for the box around it, and how things flow for what's inside.
    pub fn scroll(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        self.start_scroll(style);
        body(self);
        self.shut();
        self.shut();
    }

    /// Opens the box with its bars, and the area in it.
    fn start_scroll(&mut self, mut style: Style) {
        if !style.scroll_x && !style.scroll_y {
            style.scroll_y = true;
        }
        let area = take_area_style(&mut style);
        if style.focusable {
            style.focus = self.theme.ring_look().under(style.focus);
        }
        self.start(style);
        let id = self.area_id();
        scroll_bars(self, id, area.scroll_x, area.scroll_y);
        self.start(area);
    }
}

/// The key of the node that scrolls inside of a widget
pub(crate) const AREA_KEY: &str = "area";

impl Ui {
    /// The id the area in the open node has or will have.
    pub(crate) fn area_id(&self) -> u64 {
        self.id_inside(AREA_KEY)
    }
}

/// Takes what's about the inside out of a style.
pub(crate) fn take_area_style(s: &mut Style) -> Style {
    let area = Style {
        key: Str::from_static(AREA_KEY),
        role: Role::ScrollArea,
        w: Len::Fill,
        h: Len::Fill,
        flow: s.flow,
        gap: s.gap,
        gap_cross: s.gap_cross,
        pad: s.pad,
        pad_x: s.pad_x,
        pad_y: s.pad_y,
        pad_l: s.pad_l,
        pad_t: s.pad_t,
        pad_r: s.pad_r,
        pad_b: s.pad_b,
        align: s.align,
        justify: s.justify,
        wrap: s.wrap,
        cols: s.cols,
        col_min: s.col_min,
        columns: std::mem::take(&mut s.columns),
        scroll_x: s.scroll_x,
        scroll_y: s.scroll_y,
        stick_end: s.stick_end,
        fade: s.fade,
        fade_ends: s.fade_ends,
        ..Style::DEFAULT
    };
    s.flow = Flow::Default;
    s.gap = 0.0;
    s.gap_cross = UNSET;
    clear_padding(s);
    s.align = Align::Stretch;
    s.justify = Justify::Start;
    s.wrap = false;
    s.cols = 0;
    s.col_min = UNSET;
    s.scroll_x = false;
    s.scroll_y = false;
    s.stick_end = false;
    s.fade = Edges::DEFAULT;
    s.fade_ends = 0.0;
    area
}

/// Bars for the area `id`, which is declared after them in the same box. They come first so that rows are declared for
/// where the bar was dragged to, and are above it by `z`.
pub(crate) fn scroll_bars(ui: &mut Ui, id: u64, x: bool, y: bool) {
    let s = ui.scroll_of(id);
    if y && s.max.y > 0.0 {
        let v = BarView { at: s.at.y.into(), room: s.size.y.into(), all: (s.size.y + s.max.y).into() };
        match scroll_bar(ui, false, v, s.size.y, x && s.max.x > 0.0, id) {
            BarMove::To(at) => ui.jump_scroll(id, vec2(s.to.x, at as f32)),
            BarMove::By(by) => ui.set_scroll(id, within_scroll(s.to.add(vec2(0.0, by)), s.max)),
            BarMove::Stay => {}
        }
    }
    if x && s.max.x > 0.0 {
        bar_across(ui, id, s, y && s.max.y > 0.0);
    }
}

/// The bar at the bottom.
pub(crate) fn bar_across(ui: &mut Ui, id: u64, s: Scrolled, both: bool) {
    let v = BarView { at: s.at.x.into(), room: s.size.x.into(), all: (s.size.x + s.max.x).into() };
    match scroll_bar(ui, true, v, s.size.x, both, id) {
        BarMove::To(at) => ui.jump_scroll(id, vec2(at as f32, ui.scroll_now(id).to.y)),
        BarMove::By(by) => ui.set_scroll(id, within_scroll(ui.scroll_now(id).to.add(vec2(by, 0.0)), s.max)),
        BarMove::Stay => {}
    }
}

/// What a bar shows, all in the same unit: where the start of what's seen is, how much is seen, and how much there is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarView {
    pub(crate) at: f64,
    pub(crate) room: f64,
    pub(crate) all: f64,
}

/// What the user did with a bar. `To` is in the unit of its [`BarView`] and `By` in points.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BarMove {
    Stay,
    To(f64),
    By(f32),
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct BarHold {
        pub(crate) from: f64 = 0.0,
        pub(crate) next: f64 = 0.0,
        pub(crate) down: bool = false,
    }
}

/// Seconds until a press on the track pages again, first and then
const PAGE_WAIT: f64 = 0.35;
const PAGE_AGAIN: f64 = 0.07;

/// One bar at the edge of the open node, `length` long. `both` leaves the corner free for the other one.
pub(crate) fn scroll_bar(ui: &mut Ui, sideways: bool, v: BarView, length: f32, both: bool, area: u64) -> BarMove {
    let t = ui.theme;
    let thin = t.gap * 0.5;
    let edge = (t.gap * 0.25).round();
    let zone = t.gap + edge * 2.0;
    let track = length - if both { zone } else { 0.0 };
    let thumb = ((v.room / v.all) as f32 * track).max(t.control * 0.75).min(track);
    let hidden = (v.all - v.room).max(0.0001);
    let way = track - thumb;
    let start = (v.at / hidden).clamp(0.0, 1.0) as f32 * way;
    let mut zone_style = Style {
        place: Place::Absolute,
        right: 0.0,
        bottom: 0.0,
        z: 1,
        keep_focus: true,
        layout_motion: Motion::None,
        ..Style::DEFAULT
    };
    if sideways {
        zone_style.left = 0.0;
        zone_style.w = Len::Px(track);
        zone_style.h = Len::Px(zone);
    } else {
        zone_style.top = 0.0;
        zone_style.w = Len::Px(zone);
        zone_style.h = Len::Px(track);
    }
    ui.start(zone_style);
    let mut moved = page_by_press(ui, sideways, ThumbAt { start, thumb, way, length, hidden });
    pass_wheel(ui, area);

    let near = ui.signals().hovered || ui.signals().pressed;
    let mut style = Style {
        place: Place::Absolute,
        layout_motion: Motion::None,
        radius: t.gap,
        bg: t.text.alpha(0.28),
        hover: look().bg(t.text.alpha(0.45)),
        press: look().bg(t.text.alpha(0.6)),
        ..Style::DEFAULT
    };
    let thick = ui.animate("thick", if near { t.gap } else { thin }, Motion::Default);
    if sideways {
        style.left = start;
        style.bottom = edge;
        style.w = Len::Px(thumb);
        style.h = Len::Px(thick);
    } else {
        style.top = start;
        style.right = edge;
        style.w = Len::Px(thick);
        style.h = Len::Px(thumb);
    }
    ui.start(style);
    let begins = ui.drag_started();
    let total = ui.drag_total();
    let step = ui.signals().drag;
    // Also when it was let go in the same moment
    if begins || step != vec2(0.0, 0.0) {
        let h = ui.state(BarHold::DEFAULT);
        if begins {
            h.from = v.at;
        }
        let by = if sideways { total.x } else { total.y };
        if way > 0.0 {
            moved = BarMove::To((h.from + f64::from(by / way) * hidden).clamp(0.0, hidden));
        }
    }
    ui.shut();
    ui.shut();
    moved
}

/// Where the thumb is on its track and how far it can go, the length of what's seen, and how much isn't.
#[derive(Clone, Copy, Debug)]
struct ThumbAt {
    start: f32,
    thumb: f32,
    way: f32,
    length: f32,
    hidden: f64,
}

/// A press beside the thumb goes on by a page, again and again until the thumb is under the pointer. With Shift it
/// goes right there.
fn page_by_press(ui: &mut Ui, sideways: bool, b: ThumbAt) -> BarMove {
    let begins = ui.press_started();
    if !begins && !ui.pressed() {
        return BarMove::Stay;
    }
    let p = ui.at();
    let at = if sideways { p.x } else { p.y };
    let now = ui.now;
    let shift = ui.mods().shift;
    let mut out = BarMove::Stay;
    let h = ui.state(BarHold::DEFAULT);
    if begins {
        h.down = at > b.start + b.thumb;
    }
    let there = if h.down { at <= b.start + b.thumb } else { at >= b.start };
    if begins && shift {
        h.next = NEVER;
        out = BarMove::To(f64::from(((at - b.thumb * 0.5) / b.way.max(0.0001)).clamp(0.0, 1.0)) * b.hidden);
    } else if (begins || now >= h.next) && !there {
        h.next = now + if begins { PAGE_WAIT } else { PAGE_AGAIN };
        out = BarMove::By(b.length * if h.down { 0.9 } else { -0.9 });
    }
    let wait = h.next - now;
    if wait < NEVER * 0.5 {
        ui.wake_in(wait);
    }
    out
}

/// Turning the wheel over a bar scrolls its area.
fn pass_wheel(ui: &mut Ui, area: u64) {
    let w = ui.wheel(WheelWays::DEFAULT);
    if w.delta == vec2(0.0, 0.0) {
        return;
    }
    let s = ui.scroll_now(area);
    let to = within_scroll(s.to.add(w.delta), s.max);
    if w.phase == Phase::Notch {
        ui.set_scroll(area, to);
    } else {
        ui.jump_scroll(area, to);
    }
}

#[cfg(test)]
mod tests;
