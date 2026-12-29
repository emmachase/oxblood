//! What all widgets share: laying the app's [`Style`] over a widget's own, colors by tone, focus rings, disabled looks,
//! heights that follow the text, and ranges of numbers. A widget usually starts with
//! ```ignore
//! let t = ui.theme;
//! let c = t.colors(style.tone);
//! let h = t.height(ui.text_size(style.size));
//! let s = ui.dress(Style { h: Len::Px(h), bg: c.bg, focus: t.ring_look(), ..Style::DEFAULT }, style);
//! ui.start(s);
//! ```

use crate::*;

/// The opacity of what's disabled
pub const OFF: f32 = 0.45;

impl Ui {
    /// A widget's own style with the app's over it, and faint when it or something around it is disabled.
    pub fn dress(&self, base: Style, over: Style) -> Style {
        let mut s = base.under(over);
        let mut off = s.disabled;
        for &n in self.open.iter().rev() {
            let around = &self.nodes[n as usize].style;
            // It fades everything inside already
            if around.disabled && around.opacity < 1.0 {
                s.cursor = Cursor::Default;
                return s;
            }
            off = off || around.disabled;
        }
        if off {
            s.opacity *= OFF;
            s.cursor = Cursor::Default;
        }
        s
    }
}

impl Style {
    /// `over` where it says something, `self` elsewhere. A field of `over` that's as in [`Style::DEFAULT`] counts as not
    /// said, so for no background over one of the widget's say `bg(t.bg.alpha(0.0))`, and for no gap a tiny one.
    ///
    /// What's said in general wins over what the widget says in detail: `pad` over its `pad_x`, `bg` over its `hover.bg`.
    pub fn under(self, over: Style) -> Style {
        let base = self;
        let mut s = over;
        if s.role == Role::None {
            s.role = base.role;
        }
        if s.tone == Tone::Plain {
            s.tone = base.tone;
        }
        under_size(&base, &mut s);
        under_place(&base, &mut s);
        // Before the looks are filled in, while it's known what the app said
        s.hover = under_state(&s, base.hover, 0.08).under(s.hover);
        s.press = under_state(&s, base.press, 0.16).under(s.press);
        s.focus = base.focus.under(s.focus);
        s.enter = base.enter.under(s.enter);
        s.exit = base.exit.under(s.exit);
        under_looks(&base, &mut s);
        under_text(&base, &mut s);
        under_behavior(&base, &mut s);
        // Last, as they move out of `base`
        if s.key.is_empty() {
            s.key = base.key;
        }
        if s.label.is_empty() {
            s.label = base.label;
        }
        if s.font.is_empty() {
            s.font = base.font;
        }
        if s.features.is_empty() {
            s.features = base.features;
        }
        s
    }
}

/// A widget's look for a state, without what the app decided for all states.
fn under_state(over: &Style, look: Look, shade: f32) -> Look {
    let mut l = look;
    if !same_paint(over.bg, CLEAR) && l.bg.is_set() {
        l.bg = over.bg.pressed_by(shade);
    }
    if over.fg.is_set() {
        l.fg = NO_COLOR;
    }
    if over.border_color.is_set() {
        l.border_color = NO_COLOR;
    }
    if over.border != 0.0 {
        l.border = UNSET;
    }
    if over.radius != 0.0 {
        l.radius = UNSET;
    }
    l
}

fn under_size(base: &Style, s: &mut Style) {
    if s.flow == Flow::Default {
        s.flow = base.flow;
    }
    // A size of its own isn't held back by the widget's limits
    if !matches!(s.w, Len::Px(_)) {
        s.min_w = or_else(s.min_w, base.min_w);
        s.max_w = or_else(s.max_w, base.max_w);
    }
    if !matches!(s.h, Len::Px(_)) {
        s.min_h = or_else(s.min_h, base.min_h);
        s.max_h = or_else(s.max_h, base.max_h);
    }
    if matches!(s.w, Len::Fit) {
        s.w = base.w;
    }
    if matches!(s.h, Len::Fit) {
        s.h = base.h;
    }
    s.aspect = or_else(s.aspect, base.aspect);
    if s.gap == 0.0 {
        s.gap = base.gap;
        s.gap_cross = or_else(s.gap_cross, base.gap_cross);
    }
    if s.pad == 0.0 {
        if !is_set(s.pad_x) {
            s.pad_l = or_else(s.pad_l, base.pad_l);
            s.pad_r = or_else(s.pad_r, base.pad_r);
        }
        if !is_set(s.pad_y) {
            s.pad_t = or_else(s.pad_t, base.pad_t);
            s.pad_b = or_else(s.pad_b, base.pad_b);
        }
        s.pad = base.pad;
        s.pad_x = or_else(s.pad_x, base.pad_x);
        s.pad_y = or_else(s.pad_y, base.pad_y);
    }
    if s.align == Align::Stretch {
        s.align = base.align;
    }
    if s.justify == Justify::Start {
        s.justify = base.justify;
    }
    s.self_align = s.self_align.or(base.self_align);
    s.baseline |= base.baseline;
    s.wrap |= base.wrap;
    if s.cols == 0 {
        s.cols = base.cols;
    }
    s.col_min = or_else(s.col_min, base.col_min);
    s.scroll_x |= base.scroll_x;
    s.scroll_y |= base.scroll_y;
    s.clip |= base.clip;
    s.stick_end |= base.stick_end;
}

fn under_place(base: &Style, s: &mut Style) {
    if s.place == Place::Inline {
        s.place = base.place;
    }
    s.left = or_else(s.left, base.left);
    s.top = or_else(s.top, base.top);
    s.right = or_else(s.right, base.right);
    s.bottom = or_else(s.bottom, base.bottom);
    if s.anchor == 0 {
        s.anchor = base.anchor;
    }
    if s.offset == 0.0 {
        s.offset = base.offset;
    }
    if s.z == 0 {
        s.z = base.z;
    }
}

fn under_looks(base: &Style, s: &mut Style) {
    if !s.fg.is_set() {
        s.fg = base.fg;
        // The widget's text color was for the widget's background
        if s.bg.a == 1.0 && s.fg.is_set() && contrast(s.fg, s.bg) < 4.5 {
            s.fg = s.bg.readable();
        }
    }
    if same_paint(s.bg, CLEAR) {
        s.bg = base.bg;
    }
    if s.gradient.kind == GradientKind::None {
        s.gradient = base.gradient;
    }
    if s.borders.is_none() && s.border == 0.0 {
        s.borders = base.borders;
    }
    if s.border == 0.0 {
        s.border = base.border;
    }
    s.border_color = s.border_color.or_else(base.border_color);
    if s.corners.is_none() && s.radius == 0.0 {
        s.corners = base.corners;
    }
    if s.radius == 0.0 {
        s.radius = base.radius;
    }
    if s.opacity == 1.0 {
        s.opacity = base.opacity;
    }
    if s.scale == 1.0 {
        s.scale = base.scale;
    }
    if s.rotate == 0.0 {
        s.rotate = base.rotate;
    }
    if s.x == 0.0 {
        s.x = base.x;
    }
    if s.y == 0.0 {
        s.y = base.y;
    }
    if s.blur == 0.0 {
        s.blur = base.blur;
    }
    if !s.shadow.color.is_set() {
        s.shadow = base.shadow;
    }
    if s.smooth == 0.0 {
        s.smooth = base.smooth;
    }
    if s.backdrop == 0.0 {
        s.backdrop = base.backdrop;
    }
    if s.blur_by == BlurBy::DEFAULT {
        s.blur_by = base.blur_by;
    }
    s.blur_inside |= base.blur_inside;
    if s.outline.n == 0 {
        s.outline = base.outline;
    }
    if s.paints.is_empty() {
        s.paints = base.paints;
    }
    if s.fade == Edges::DEFAULT {
        s.fade = base.fade;
    }
    if s.fade_ends == 0.0 {
        s.fade_ends = base.fade_ends;
    }
    if s.mask.kind == GradientKind::None {
        s.mask = base.mask;
    }
    if s.image.n == 0 {
        s.image = base.image;
        s.fit = base.fit;
        s.image_at = base.image_at;
        s.beyond = base.beyond;
        s.silhouette = base.silhouette;
    }
}

fn under_text(base: &Style, s: &mut Style) {
    s.size = or_else(s.size, base.size);
    if s.weight == Weight::Theme {
        s.weight = base.weight;
    }
    s.italic |= base.italic;
    s.line_height = or_else(s.line_height, base.line_height);
    s.spacing = or_else(s.spacing, base.spacing);
    if s.text_align == Align::Start {
        s.text_align = base.text_align;
    }
    if s.lines == 0 {
        s.lines = base.lines;
    }
    s.nowrap |= base.nowrap;
    s.selectable |= base.selectable;
}

fn under_behavior(base: &Style, s: &mut Style) {
    if matches!(s.motion, Motion::Default) {
        s.motion = base.motion;
    }
    if matches!(s.layout_motion, Motion::Default) {
        s.layout_motion = base.layout_motion;
    }
    if matches!(s.enter_motion, Motion::Default) {
        s.enter_motion = base.enter_motion;
    }
    if matches!(s.exit_motion, Motion::Default) {
        s.exit_motion = base.exit_motion;
    }
    if s.delay == 0.0 {
        s.delay = base.delay;
    }
    s.enter_nested |= base.enter_nested;
    s.pressable |= base.pressable;
    s.focusable |= base.focusable;
    s.keep_focus |= base.keep_focus;
    s.disabled |= base.disabled;
    if s.cursor == Cursor::Default {
        s.cursor = base.cursor;
    }
    s.ghost |= base.ghost;
    s.modal |= base.modal;
    if s.arrows == Arrows::None {
        s.arrows = base.arrows;
    }
    if s.keep == 0 {
        s.keep = base.keep;
    }
}

pub(crate) fn same_paint(a: Color, b: Color) -> bool {
    a.r == b.r && a.g == b.g && a.b == b.b && a.a == b.a
}

/// The colors of something in a tone: at rest, under the pointer and pressed. `fg` can be read on all three.
#[derive(Clone, Copy, Debug)]
pub struct ToneColors {
    pub bg: Color,
    pub hover: Color,
    pub press: Color,
    pub fg: Color,
    /// Its border, the same as `bg` where there shouldn't be one
    pub line: Color,
}

impl Theme {
    pub fn colors(self, tone: Tone) -> ToneColors {
        match tone {
            Tone::Plain => {
                ToneColors { bg: self.raised, hover: self.hover, press: self.line, fg: self.text, line: self.line }
            }
            // See-through, so it looks right on anything
            Tone::Quiet => ToneColors {
                bg: self.text.alpha(0.0),
                hover: self.text.alpha(0.08),
                press: self.text.alpha(0.15),
                fg: self.text,
                line: self.text.alpha(0.0),
            },
            _ => {
                let bg = self.of(tone);
                let fg = if tone == Tone::Accent { self.accent_text } else { bg.readable() };
                ToneColors { bg, hover: bg.away_from(fg, 0.1), press: bg.away_from(fg, 0.22), fg, line: bg }
            }
        }
    }
}

impl Color {
    /// A little darker under light text and lighter under dark text, so what's on it gets easier to read, not harder.
    pub fn away_from(self, text: Color, by: f32) -> Color {
        if text.luminance() > self.luminance() { self.darken(by) } else { self.lighten(by) }
    }

    /// A background under the pointer or pressed, when only the one at rest is known.
    pub fn pressed_by(self, by: f32) -> Color {
        self.away_from(self.readable(), by)
    }
}

impl Theme {
    /// A `focus` look: a ring around the node. It's only seen when the focus came from the keyboard.
    pub fn ring_look(self) -> Look {
        Look { shadow: Shadow { color: self.ring, spread: 2.0, ..Shadow::DEFAULT }, ..Look::DEFAULT }
    }

    /// The same with a gap, for things filled with a strong color, where the ring alone wouldn't stand out.
    pub fn ring_gap(self) -> Look {
        Look { border: 2.0, border_color: self.bg, ..self.ring_look() }
    }

    /// A tone as text on the theme's backgrounds, moved toward the text color until it can be read there.
    pub fn ink(self, tone: Tone) -> Color {
        let c = self.of(tone);
        // Those that are see-through are what comes out on the background
        let panel = self.panel.on(self.bg);
        let behind = [self.bg, panel, self.raised.on(self.bg), self.raised.on(panel)];
        (0..10)
            .map(|i| c.mix(self.text, i as f32 * 0.1))
            .find(|&ink| behind.iter().all(|&b| contrast(ink, b) >= 4.5))
            .unwrap_or(self.text)
    }

    /// Light text on dark?
    pub fn is_dark(self) -> bool {
        self.text.luminance() > self.bg.luminance()
    }
}

impl Ui {
    /// While the open node is held down its looks jump, so a press is seen at once, and spring back afterwards.
    pub fn press_at_once(&mut self) {
        if !self.signals().pressed {
            return;
        }
        let n = self.here() as usize;
        let style = &mut self.nodes[n].style;
        if matches!(style.layout_motion, Motion::Default) {
            style.layout_motion = self.theme.layout_motion;
        }
        style.motion = Motion::None;
    }

    /// The focus is on the open node and came from the keyboard, for widgets that show the ring on something inside.
    pub fn shows_focus(&mut self) -> bool {
        self.focused() && self.focus_shown
    }

    /// The id that a node with this key gets when it's declared right in the open one.
    pub fn id_inside(&self, key: &str) -> u64 {
        id_of(self.id() ^ self.scope, key.as_bytes())
    }

    /// The text size in the open node, or `own` when that's set.
    pub fn text_size(&self, own: f32) -> f32 {
        if is_set(own) {
            return own;
        }
        let mut around = self.open.iter().rev().map(|&n| self.nodes[n as usize].style.size);
        around.find(|&size| is_set(size)).unwrap_or(self.theme.size)
    }
}

impl Theme {
    /// How high a control with text of this size is: `t.control` with the theme's size, and more or less in proportion.
    pub fn height(self, size: f32) -> f32 {
        (self.control * size / self.size).max(size * 1.5).round()
    }
}

defaults! {
    /// Numbers from `from` to `to`, which may be the smaller one, in steps when `step` is set. See [`range`].
    #[derive(Clone, Copy, Debug)]
    pub struct Range {
        pub from: f32 = 0.0,
        pub to: f32 = 1.0,
        pub step: f32 = UNSET,
    }
}

/// `range(0.0, 100.0, Steps::DEFAULT.step(5.0))`
pub fn range(from: f32, to: f32, how: Steps) -> Range {
    Range { from, to, step: how.step }
}

options! {
    /// The options of [`range`].
    #[derive(Clone, Copy, Debug)]
    pub struct Steps {
        pub step: f32 = UNSET,
    }
}

impl Range {
    pub fn low(self) -> f32 {
        self.from.min(self.to)
    }

    pub fn high(self) -> f32 {
        self.from.max(self.to)
    }

    /// The nearest value that's allowed. Both ends are, even if the last step is shorter.
    pub fn snap(self, value: f32) -> f32 {
        if value.is_nan() {
            return self.from;
        }
        let v = value.clamp(self.low(), self.high());
        if !self.has_steps() || v == self.to {
            return v;
        }
        let step = f64::from(self.step);
        let from = f64::from(self.from);
        let n = ((f64::from(v) - from) / step).round();
        let on = ((from + n * step) as f32).clamp(self.low(), self.high());
        if (self.to - v).abs() < (on - v).abs() { self.to } else { on }
    }

    /// `false` also when `step` isn't set, as that's NaN.
    fn has_steps(self) -> bool {
        self.step > 0.0
    }

    /// Where a value is, 0 at `from` and 1 at `to`.
    pub fn part(self, value: f32) -> f32 {
        if self.from == self.to || value.is_nan() {
            0.0
        } else {
            ((value - self.from) / (self.to - self.from)).clamp(0.0, 1.0)
        }
    }

    /// The allowed value nearest to a part of the way, the other way around.
    pub fn at(self, part: f32) -> f32 {
        self.snap(self.from + (self.to - self.from) * part.clamp(0.0, 1.0))
    }

    /// How much an arrow key changes: a step, or a hundredth when there are none.
    pub fn stride(self) -> f32 {
        if self.has_steps() { self.step } else { (self.to - self.from).abs() / 100.0 }
    }

    /// `value` moved by `steps` strides toward `to`, or `from` when it's less than 0.
    pub fn moved(self, value: f32, steps: f32) -> f32 {
        self.snap(value + self.stride() * steps * (if self.to < self.from { -1.0 } else { 1.0 }))
    }

    /// How many digits after the point it takes to tell two steps apart, and to show where they begin and end.
    pub fn decimals(self) -> usize {
        let digits = digits_after(self.stride());
        // Without steps, a hundredth of the range is enough
        if !self.has_steps() {
            return digits.min(2);
        }
        // Steps from 0.5 on are 1.5, 2.5 and so on, but nobody wants all the digits of a turn
        digits.max(digits_after(self.from).max(digits_after(self.to)).min(2))
    }

    /// A value as text, always with the same number of digits after the point, so it doesn't jump.
    pub fn text(self, value: f32) -> String {
        fixed(value, self.decimals())
    }
}

/// How many digits after the point `x` has, 6 at most.
pub(crate) fn digits_after(x: f32) -> usize {
    let mut at = f64::from(x).abs();
    let mut digits = 0;
    while digits < 6 && at > 0.0 && (at - at.round()).abs() > 0.001 * at.min(1.0) {
        at *= 10.0;
        digits += 1;
    }
    digits
}

/// `value` with this many digits after the point.
pub fn fixed(value: f32, digits: usize) -> String {
    let scale = (0..digits).fold(1.0f64, |scale, _| scale * 10.0);
    let all = (f64::from(value).abs() * scale).round();
    let whole = (all / scale).floor();
    let sign = if value < 0.0 && all > 0.0 { "-" } else { "" };
    if digits == 0 {
        return format!("{sign}{}", whole as u64);
    }
    let rest = (all - whole * scale).round() as u64;
    format!("{sign}{}.{rest:0digits$}", whole as u64)
}

#[cfg(test)]
mod tests;
