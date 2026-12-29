//! Numbers chosen by moving something: sliders, ranges, steppers. All of them say `true` when the user changed the value,
//! take arrow keys, Page Up and Down, Home and End, and the wheel while they have the focus. See [`range`] for steps.

use crate::*;

/// How many strides Page Up and Page Down go
const PAGE_STRIDES: f32 = 10.0;

/// How far to scroll with a touchpad for one stride, in points
const STRIDE_SCROLL: f32 = 24.0;

/// The first repeat of a button that's held down, and the time between the ones after it, in seconds
const HOLD_FIRST: f64 = 0.4;

const HOLD_NEXT: f64 = 0.06;

defaults! {
    /// What's going on in a slider or the like while it's used.
    #[derive(Clone, Debug)]
    struct Sliding {
        /// How far from the middle of the thumb it was taken
        grab: f32 = 0.0,
        /// The value before it's rounded to a step, for dragging that isn't tied to a place
        exact: f32 = 0.0,
        /// What was scrolled and didn't make a stride yet
        scrolled: f32 = 0.0,
        /// Which of two thumbs is held, 0 for none
        held: u32 = 0,
    }
}

impl Ui {
    /// `ui.slider("Volume", &mut app.volume, range(0.0, 100.0, Steps::DEFAULT.step(5.0)), style())`. The label isn't shown,
    /// it's the name for screen readers. As wide as there's room.
    pub fn slider(&mut self, label: &str, value: &mut f32, r: Range, style: Style) -> bool {
        self.slide(label, value, r, false, style)
    }

    /// A slider that goes up, as high as there's room.
    pub fn slider_up(&mut self, label: &str, value: &mut f32, r: Range, style: Style) -> bool {
        self.slide(label, value, r, true, style)
    }

    fn slide(&mut self, label: &str, value: &mut f32, r: Range, tall: bool, style: Style) -> bool {
        let size = self.text_size(style.size);
        let thumb = thumb_side(size);
        let look = self.track_look(style.tone, thumb, tall);
        self.start_track(label, Role::Slider, true, size, tall, style);
        let was = *value;
        let s = self.signals();
        self.drag();
        if s.pressed {
            let (at, room) = self.along_track(s.at, tall);
            let room = room - thumb;
            let at = at - thumb * 0.5;
            let middle = r.part(*value) * room;
            let now = self.state(Sliding::DEFAULT);
            // Taken by the thumb, it stays where it is under the finger. Anywhere else, the thumb comes.
            if s.press_started {
                now.grab = if (at - middle).abs() <= thumb * 0.5 { at - middle } else { 0.0 };
            }
            *value = r.slid(*value, at - now.grab, room);
            // Pressed beside the thumb it comes gliding, but dragged it stays with the pointer
            if !s.press_started && *value != was {
                self.snap();
            }
        }
        self.slide_by_keys(value, r);
        self.slide_by_wheel(value, r);
        self.tell_value(*value, r, 0, 0);

        let shown = ThumbState { hovered: self.hovered(), pressed: s.pressed, focused: self.shows_focus() };
        let part = r.part(*value);
        if tall {
            self.track_piece(look, 1.0 - part, false, true, false);
            self.thumb(look, shown);
            self.track_piece(look, part, true, false, true);
        } else {
            self.track_piece(look, part, true, true, false);
            self.thumb(look, shown);
            self.track_piece(look, 1.0 - part, false, false, true);
        }
        self.shut();
        self.changed_from(was, *value)
    }

    /// Two values that stay in order:
    /// `ui.range_slider("Price", &mut app.least, &mut app.most, range(0.0, 500.0, Steps::DEFAULT), style())`.
    pub fn range_slider(&mut self, label: &str, low: &mut f32, high: &mut f32, r: Range, style: Style) -> bool {
        let size = self.text_size(style.size);
        let thumb = thumb_side(size);
        let look = self.track_look(style.tone, thumb, false);
        self.start_track(label, Role::Group, false, size, false, style);
        let was = (*low, *high);
        let s = self.signals();
        self.drag();
        let mut held = 0;
        if s.pressed {
            let (at, room) = self.along_track(s.at, false);
            let room = room - thumb * 2.0;
            // Where the middle of each thumb is. The second one is behind the first, also when both have the same value.
            let first = thumb * 0.5 + r.part(*low) * room;
            let second = thumb * 1.5 + r.part(*high) * room;
            let now = self.state(Sliding::DEFAULT);
            if s.press_started {
                now.held = if (at - first).abs() <= (at - second).abs() { 1 } else { 2 };
                let off = at - (if now.held == 1 { first } else { second });
                now.grab = if off.abs() <= thumb * 0.5 { off } else { 0.0 };
            }
            let grab = now.grab;
            held = now.held;
            if held == 1 {
                *low = r.before(r.slid(*low, at - grab - thumb * 0.5, room), *high);
            } else if held == 2 {
                *high = r.after(r.slid(*high, at - grab - thumb * 1.5, room), *low);
            }
            if s.press_started {
                self.set_focus(self.id_inside(if held == 1 { "low" } else { "high" }));
            } else if (*low, *high) != was {
                self.snap();
            }
        }
        // The wheel is for the thumb with the focus, wherever the pointer is on the track
        let turns = if self.focus_within() { self.wheel_strides(r) } else { 0.0 };

        let hovered = self.hovered();
        let a = r.part(*low);
        // The app may have them the wrong way around, and that stays until the user moves one
        let b = r.part(*high).max(a);
        self.track_piece(look, a, false, true, false);
        self.start_end("low", label, low, r, turns);
        if *low != was.0 {
            *low = r.before(*low, *high);
        }
        self.tell_value(*low, r, 1, 2);
        let focused = self.shows_focus();
        self.thumb(look, ThumbState { hovered, pressed: held == 1, focused });
        self.shut();
        self.track_piece(look, b - a, true, false, false);
        self.start_end("high", label, high, r, turns);
        if *high != was.1 {
            *high = r.after(*high, *low);
        }
        self.tell_value(*high, r, 2, 2);
        let focused = self.shows_focus();
        self.thumb(look, ThumbState { hovered, pressed: held == 2, focused });
        self.shut();
        self.track_piece(look, 1.0 - b, false, false, true);
        self.shut();
        let first = self.changed_from(was.0, *low);
        let second = self.changed_from(was.1, *high);
        first || second
    }

    /// Opens the node of one of two thumbs, which has the focus and keys of its own.
    fn start_end(&mut self, key: &'static str, label: &str, value: &mut f32, r: Range, turns: f32) {
        self.start(Style {
            key: Str::from_static(key),
            label: label.into(),
            role: Role::Slider,
            focusable: true,
            ..Style::DEFAULT
        });
        self.slide_by_keys(value, r);
        if self.focused() {
            *value = r.moved(*value, turns);
        }
    }

    /// A number with a button on each side. Dragging the number sideways changes it too, ten times as fast with Shift.
    /// `ui.stepper("Copies", &mut app.copies, range(1.0, 99.0, Steps::DEFAULT.step(1.0)), style())`
    pub fn stepper(&mut self, label: &str, value: &mut f32, r: Range, style: Style) -> bool {
        let t = self.theme;
        let size = self.text_size(style.size);
        let h = t.height(size);
        let base = Style {
            key: label.into(),
            label: label.into(),
            role: Role::Slider,
            flow: Flow::Row,
            min_h: h,
            radius: t.radius,
            bg: t.raised,
            fg: t.text,
            border: 1.0,
            border_color: t.line,
            hover: Look { border_color: t.muted, ..Look::DEFAULT },
            focus: t.ring_look(),
            focusable: true,
            clip: true,
            cursor: Cursor::ResizeX,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        let was = *value;
        let s = self.signals();
        let by = self.drag();
        if s.pressed {
            let fast = if self.mods().shift { 10.0 } else { 1.0 };
            let by = (if r.to < r.from { 0.0 - by.x } else { by.x }) * r.per_point() * fast;
            self.slide_loose(s, value, by, r);
        }
        self.slide_by_keys(value, r);
        self.slide_by_wheel(value, r);
        if self.step_button("less", h, true, *value == r.from) {
            *value = r.moved(*value, -1.0);
        }
        // As wide as the longest number, so nothing moves while it changes
        let digits = r.text(r.from).len().max(r.text(r.to).len()) as f32;
        self.start(Style {
            flow: Flow::Row,
            w: Len::Fill,
            min_w: (digits * size * 0.62 + size).round(),
            align: Align::Center,
            justify: Justify::Center,
            ..Style::DEFAULT
        });
        self.text(&r.text(*value), Style { lines: 1, features: Str::from_static("tnum"), ..Style::DEFAULT });
        self.shut();
        if self.step_button("more", h, false, *value == r.to) {
            *value = r.moved(*value, 1.0);
        }
        self.tell_value(*value, r, 0, 0);
        self.shut();
        self.changed_from(was, *value)
    }

    /// Dragging that isn't tied to a place: the value goes `by` further, once the pointer moved enough to be dragging.
    fn slide_loose(&mut self, s: Signals, value: &mut f32, by: f32, r: Range) {
        let going = self.input.dragging;
        let now = self.state(Sliding::DEFAULT);
        if s.press_started || s.drag_started {
            now.exact = *value;
        }
        now.exact = (now.exact + by).clamp(r.low(), r.high());
        if going {
            *value = r.snap(now.exact);
        }
    }

    /// A dial: `ui.knob("Gain", &mut app.gain, range(-24.0, 24.0, Steps::DEFAULT), style())`. Dragging up or to the right
    /// turns it up, 200 points for all of it, and four times as fine with Shift. As high as one and a half controls, `w`
    /// makes it another size.
    pub fn knob(&mut self, label: &str, value: &mut f32, r: Range, style: Style) -> bool {
        let t = self.theme;
        let fill = t.of(if style.tone == Tone::Plain { Tone::Accent } else { style.tone });
        let side = own_side(&style).unwrap_or_else(|| t.height(self.text_size(style.size)) * 1.5);
        let base = Style {
            key: label.into(),
            label: label.into(),
            role: Role::Slider,
            w: Len::Px(side),
            h: Len::Px(side),
            radius: side * 0.5,
            cursor: Cursor::ResizeY,
            focus: t.ring_look(),
            focusable: true,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        let was = *value;
        let s = self.signals();
        let by = self.drag();
        if s.pressed {
            let fine = if self.mods().shift { 0.25 } else { 1.0 };
            self.slide_loose(s, value, (by.x - by.y) * (r.to - r.from) / 200.0 * fine, r);
        }
        self.slide_by_keys(value, r);
        self.slide_by_wheel(value, r);
        self.tell_value(*value, r, 0, 0);

        let at = self.animate("part", r.part(*value), if s.pressed { Motion::None } else { SNAPPY });
        // From 0 when that's inside, so left and right of the middle look different
        let zero = r.part(0.0f32.clamp(r.low(), r.high()));
        let cap = if s.pressed {
            t.line
        } else if self.hovered() {
            t.hover
        } else {
            t.raised
        };
        let all = Style { w: Len::Fill, h: Len::Fill, role: Role::Group, ..Style::DEFAULT };
        self.canvas(all, |p| draw_knob(p, at, zero, fill, cap));
        self.shut();
        self.changed_from(was, *value)
    }

    /// A minus or plus. `true` when it's pressed, and again and again while it's held.
    fn step_button(&mut self, key: &'static str, h: f32, minus: bool, at_end: bool) -> bool {
        let t = self.theme;
        let ink = if at_end { t.muted.alpha(0.5) } else { t.text };
        self.start(Style {
            key: Str::from_static(key),
            label: Str::from_static(if minus { "-" } else { "+" }),
            role: Role::Button,
            pressable: true,
            flow: Flow::Stack,
            w: Len::Px(h),
            align: Align::Center,
            justify: Justify::Center,
            cursor: Cursor::Pointer,
            disabled: at_end,
            fg: ink,
            bg: t.text.alpha(0.0),
            hover: Look { bg: t.hover, ..Look::DEFAULT },
            press: Look { bg: t.line, ..Look::DEFAULT },
            ..Style::DEFAULT
        });
        let mut hit = self.press_started();
        // A hand that shakes while it holds the button doesn't drag the number
        self.drag();
        self.press_at_once();
        let now = self.now;
        if hit {
            self.state(Holding::DEFAULT).next = now + HOLD_FIRST;
            self.wake_in(HOLD_FIRST);
        } else if self.pressed() {
            let held = self.state(Holding::DEFAULT);
            if now >= held.next {
                hit = true;
                held.next = now + HOLD_NEXT;
            }
            let next = held.next;
            self.wake_in(next - now);
        }
        let long = (h * 0.32).round();
        let thick = (h * 0.05).max(1.5);
        self.block(Style { w: Len::Px(long), h: Len::Px(thick), bg: ink, ..Style::DEFAULT });
        if !minus {
            self.block(Style { w: Len::Px(thick), h: Len::Px(long), bg: ink, ..Style::DEFAULT });
        }
        self.shut();
        hit
    }
}

/// A dial begins at the lower left and ends at the lower right, in turns.
const KNOB_FROM: f32 = 0.375;

const KNOB_SWEEP: f32 = 0.75;

fn draw_knob(p: &mut Painter, at: f32, zero: f32, fill: Color, cap: Color) {
    let t = p.theme;
    let (middle, radius, width) = ring_in(p.size);
    let ring = Ink { color: t.muted.alpha(0.35), width, cap: Cap::Round, ..Ink::DEFAULT };
    p.arc(middle, radius, KNOB_FROM, KNOB_SWEEP, ring);
    if at != zero {
        let from = KNOB_FROM + zero * KNOB_SWEEP;
        p.arc(middle, radius, from, (at - zero) * KNOB_SWEEP, Ink { color: fill, ..ring });
    }
    let inner = (radius - width * 1.4).max(1.0);
    p.circle(middle, inner, Ink { color: cap, ..Ink::DEFAULT });
    let turn = (KNOB_FROM + at * KNOB_SWEEP) * std::f32::consts::TAU;
    let way = vec2(turn.cos(), turn.sin());
    let hand = Ink { color: t.text, width: (width * 0.7).max(1.5), cap: Cap::Round, snap: false, ..Ink::DEFAULT };
    p.line(middle.add(way.scale(inner * 0.45)), middle.add(way.scale(inner * 0.85)), hand);
}

defaults! {
    /// When a button that's held down does it again.
    #[derive(Clone, Debug)]
    struct Holding {
        next: f64 = 0.0,
    }
}

// What they share

fn thumb_side(size: f32) -> f32 {
    (size * 1.15).round()
}

/// The colors and sizes of a track with its thumb.
#[derive(Clone, Copy, Debug)]
struct TrackLook {
    fill: Color,
    rest: Color,
    line: Color,
    thumb: f32,
    thick: f32,
    tall: bool,
    ring: Shadow,
}

#[derive(Clone, Copy, Debug)]
struct ThumbState {
    hovered: bool,
    pressed: bool,
    focused: bool,
}

impl Ui {
    fn track_look(&self, tone: Tone, thumb: f32, tall: bool) -> TrackLook {
        let t = self.theme;
        TrackLook {
            fill: t.of(if tone == Tone::Plain { Tone::Accent } else { tone }),
            rest: t.muted.alpha(0.35),
            line: t.line,
            thumb,
            thick: (thumb * 0.25).round().max(2.0),
            tall,
            ring: t.ring_look().shadow,
        }
    }

    /// Opens the node that has the track in it and takes the pointer.
    fn start_track(&mut self, label: &str, role: Role, focusable: bool, size: f32, tall: bool, style: Style) {
        let h = self.theme.height(size);
        let least = thumb_side(size) * 5.0;
        let mut base = Style {
            key: label.into(),
            label: label.into(),
            role,
            align: Align::Center,
            cursor: Cursor::Pointer,
            focusable,
            // So that a chain of thumb and pieces moves as one
            layout_motion: self.theme.layout_motion,
            ..Style::DEFAULT
        };
        if tall {
            base.h = Len::Fill;
            base.min_h = least;
            base.min_w = h;
        } else {
            base.flow = Flow::Row;
            base.w = Len::Fill;
            base.min_w = least;
            base.min_h = h;
        }
        let s = self.dress(base, style);
        self.start(s);
    }

    /// How far along the open node's track a point in it is, and how long the track is. Up is more in a tall one.
    fn along_track(&mut self, at: Vec2, tall: bool) -> (f32, f32) {
        let size = self.laid();
        let pad = self.nodes[self.here() as usize].style.padding();
        if tall { (size.h - pad.b - at.y, size.h - pad.t - pad.b) } else { (at.x - pad.l, size.w - pad.l - pad.r) }
    }

    /// A part of the track, `share` of its length. `first` and `last` have round ends.
    fn track_piece(&mut self, look: TrackLook, share: f32, filled: bool, first: bool, last: bool) {
        let r = look.thick * 0.5;
        let a = if first { r } else { 0.0 };
        let b = if last { r } else { 0.0 };
        let long = Len::Share(share.max(0.0));
        let thick = Len::Px(look.thick);
        let (w, h, corners) = if look.tall {
            (thick, long, Corners { tl: a, tr: a, bl: b, br: b })
        } else {
            (long, thick, Corners { tl: a, bl: a, tr: b, br: b })
        };
        self.block(Style {
            w,
            h,
            bg: if filled { look.fill } else { look.rest },
            layout_motion: SNAPPY,
            corners: Some(corners),
            ..Style::DEFAULT
        });
    }

    /// Grows under the pointer, and more under the finger. It has its size in the layout either way, so nothing else moves.
    fn thumb(&mut self, look: TrackLook, s: ThumbState) {
        self.block(Style {
            w: Len::Px(look.thumb),
            h: Len::Px(look.thumb),
            radius: look.thumb * 0.5,
            z: 1,
            layout_motion: SNAPPY,
            bg: WHITE,
            border: 1.0,
            border_color: look.line,
            scale: if s.pressed {
                1.25
            } else if s.hovered {
                1.12
            } else {
                1.0
            },
            shadow: if s.focused {
                look.ring
            } else {
                Shadow { color: BLACK.alpha(0.3), y: 1.0, blur: 3.0, ..Shadow::DEFAULT }
            },
            ..Style::DEFAULT
        });
    }

    /// Has the app declare again when the user moved the value.
    fn changed_from(&mut self, was: f32, value: f32) -> bool {
        if same_value(value, was) {
            return false;
        }
        self.declare_again();
        true
    }

    /// What screen readers and agents get to know. `pos` of `count` when there are several, otherwise 0.
    pub(crate) fn tell_value(&mut self, value: f32, r: Range, pos: u32, count: u32) {
        self.describe(Meaning {
            value: r.text(value).into(),
            now: value,
            min: r.low(),
            max: r.high(),
            step: r.step,
            pos,
            count,
            ..Meaning::DEFAULT
        });
    }

    /// Moves a value by the keys that sliders take, while the open node has the focus.
    pub fn slide_by_keys(&mut self, value: &mut f32, r: Range) -> bool {
        let was = *value;
        if self.key(Key::Right) || self.key(Key::Up) {
            *value = r.moved(*value, 1.0);
        }
        if self.key(Key::Left) || self.key(Key::Down) {
            *value = r.moved(*value, -1.0);
        }
        if self.key(Key::PageUp) {
            *value = r.moved(*value, PAGE_STRIDES);
        }
        if self.key(Key::PageDown) {
            *value = r.moved(*value, -PAGE_STRIDES);
        }
        if self.key(Key::Home) {
            *value = r.from;
        }
        if self.key(Key::End) {
            *value = r.to;
        }
        *value != was
    }

    /// Moves a value by the wheel. Only with the focus, otherwise scrolling a page would change what it passes.
    pub fn slide_by_wheel(&mut self, value: &mut f32, r: Range) -> bool {
        if !self.focused() {
            return false;
        }
        let turns = self.wheel_strides(r);
        if turns == 0.0 {
            return false;
        }
        let was = *value;
        *value = r.moved(*value, turns);
        *value != was
    }

    /// How many strides the wheel was turned over the open node, up is more. Touchpads add up until it's a whole one.
    fn wheel_strides(&mut self, r: Range) -> f32 {
        let w = self.wheel(WheelWays::DEFAULT);
        let d = if w.delta.y != 0.0 { 0.0 - w.delta.y } else { w.delta.x };
        if d == 0.0 {
            return 0.0;
        }
        if w.phase == Phase::Notch {
            // Without steps a stride is only a hundredth
            let far = if r.step > 0.0 { 1.0 } else { 3.0 };
            return if d > 0.0 { far } else { -far };
        }
        let now = self.state(Sliding::DEFAULT);
        now.scrolled += d;
        let turns = (now.scrolled / STRIDE_SCROLL).trunc();
        now.scrolled -= turns * STRIDE_SCROLL;
        turns
    }
}

/// NaN is the same as NaN here, or it would change all the time.
pub(crate) fn same_value(a: f32, b: f32) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

impl Range {
    /// The value `at` points along `room`. The same as before when the pointer didn't really move, so touching a thumb
    /// changes nothing.
    fn slid(self, value: f32, at: f32, room: f32) -> f32 {
        if room <= 0.0 || (at - self.part(value) * room).abs() < 0.01 { value } else { self.at(at / room) }
    }

    /// `value`, or `limit` when it's past it on the way from `from` to `to`.
    fn before(self, value: f32, limit: f32) -> f32 {
        if self.to < self.from { value.max(limit) } else { value.min(limit) }
    }

    fn after(self, value: f32, limit: f32) -> f32 {
        if self.to < self.from { value.min(limit) } else { value.max(limit) }
    }

    /// How much dragging by one point changes, when it isn't tied to a place: a stride every 5 points, or more when it
    /// would take over 400 points for all of it.
    fn per_point(self) -> f32 {
        (self.stride() / 5.0).max((self.to - self.from).abs() / 400.0)
    }
}

#[cfg(test)]
mod tests;
