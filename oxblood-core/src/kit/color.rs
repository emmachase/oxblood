//! Choosing colors: `ui.color_picker("Accent", &mut app.accent, Coloring::DEFAULT)` with everything in view, or the same behind a button
//! with `ui.color_field`.

use crate::*;

options! {
    /// How a color picker works, after its label and color.
    #[derive(Clone, Debug)]
    pub struct Coloring {
        /// Lets the user make it see-through
        pub alpha: bool = false,
        /// Colors to choose from with one press
        pub swatches: Vec<Color> = Vec::new(),
        pub words: ColorWords = ColorWords::DEFAULT,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    /// For other languages.
    #[derive(Clone, Debug)]
    pub struct ColorWords {
        pub area: Str = Str::from_static("Saturation and brightness"),
        pub hue: Str = Str::from_static("Hue"),
        pub alpha: Str = Str::from_static("Opacity"),
        pub hex: Str = Str::from_static("Hex"),
    }
}

/// A color as people choose one. The hue is in turns, everything else 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

defaults! {
    /// Remembers what the color alone doesn't say: the hue of grey, and the saturation of black.
    #[derive(Clone, Debug)]
    struct ColorPlace {
        known: bool = false,
        h: f32 = 0.0,
        s: f32 = 0.0,
        v: f32 = 0.0,
        /// The color these are for
        r: f32 = 0.0,
        g: f32 = 0.0,
        b: f32 = 0.0,
        /// What's in the hex field while it has the focus
        text: String = String::new(),
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    struct ColorOpen {
        open: bool = false,
    }
}

const COLOR_AREA_H: f32 = 160.0;

const COLOR_THUMB: f32 = 16.0;

/// Strips look half as high as they are, so they're easy to hit
const COLOR_STRIP_H: f32 = 24.0;

impl Ui {
    /// An area for saturation and brightness, a strip for the hue, and the color as hex to type or paste. True when the
    /// user changed it. 240 wide when nothing else is said.
    pub fn color_picker(&mut self, label: &str, color: &mut Color, how: Coloring) -> bool {
        let t = self.theme;
        let mut style = how.style;
        if style.key.is_empty() {
            style.key = label.into();
        }
        let base =
            Style { label: label.into(), role: Role::Group, w: Len::Px(240.0), gap: t.gap * 0.5, ..Style::DEFAULT };
        let s = self.dress(base, style);
        self.start(s);
        let was = *color;
        let mut p = std::mem::take(self.state(ColorPlace::DEFAULT));
        if !p.known || p.r != color.r || p.g != color.g || p.b != color.b {
            p.learn(*color);
        }
        let mut c = Hsv { h: p.h, s: p.s, v: p.v };

        color_area(self, &how.words.area, &mut c);
        let mut deg = c.h * 360.0;
        let pure = Hsv { h: c.h, s: 1.0, v: 1.0 }.color();
        if color_strip(self, &how.words.hue, &mut deg, whole_steps(360.0), pure, &hue_colors) {
            c.h = deg / 360.0;
        }
        if c != (Hsv { h: p.h, s: p.s, v: p.v }) {
            *color = Color { a: if color.is_set() { color.a } else { 1.0 }, ..c.color() };
            (p.h, p.s, p.v) = (c.h, c.s, c.v);
        }
        if how.alpha {
            let mut part = (color.a * 100.0).round();
            let solid = Color { a: 1.0, ..*color };
            let hit = color_strip(self, &how.words.alpha, &mut part, whole_steps(100.0), *color, &|ui| {
                checkers(ui);
                ui.block(Style { gradient: linear(solid.alpha(0.0), solid, 0.0), ..all_over() });
            });
            if hit {
                color.a = part / 100.0;
            }
        }
        if let Some(typed) = hex_field(self, &how.words.hex, &mut p.text, *color, how.alpha) {
            *color = typed;
            p.learn(typed);
        }
        if !how.swatches.is_empty() {
            self.start(Style {
                flow: Flow::Row,
                wrap: true,
                gap: t.gap * 0.75,
                pad_t: t.gap * 0.5,
                role: Role::Group,
                arrows: Arrows::X,
                ..Style::DEFAULT
            });
            for (i, &k) in how.swatches.iter().enumerate() {
                if swatch(self, k, i, same_paint(k, *color)) {
                    *color = k;
                    p.learn(k);
                }
            }
            self.shut();
        }
        p.known = true;
        (p.r, p.g, p.b) = (color.r, color.g, color.b);
        *self.state(ColorPlace::DEFAULT) = p;
        self.shut();
        // It's still no color when nothing was chosen
        if same_paint(was, *color) || !color.is_set() {
            return false;
        }
        self.declare_again();
        true
    }

    /// A button that shows the color and opens a [`Ui::color_picker`]. True when the user changed the color.
    pub fn color_field(&mut self, label: &str, color: &mut Color, mut how: Coloring) -> bool {
        let mut style = std::mem::take(&mut how.style);
        let key = if style.key.is_empty() { label } else { &*style.key };
        self.start(Style {
            key: format!("color {key}").into(),
            flow: Flow::Row,
            align: Align::Start,
            ..Style::DEFAULT
        });
        let was = self.state(ColorOpen::DEFAULT).open;
        let mut open = was;
        if style.label.is_empty() {
            style.label = label.into();
        }
        let side = self.text_size(style.size) * 1.3;
        self.start_button("", false, false, style);
        self.color_face(*color, &color_hex(*color, how.alpha), side, open);
        if self.end_button() {
            open = !open;
        }
        let mut changed = false;
        let place = Popover { anchor: self.last_id(), ..Popover::DEFAULT };
        if self.popover(open, place, |ui| changed = ui.color_picker(label, color, how)).is_some() {
            open = false;
        }
        if open != was {
            self.state(ColorOpen::DEFAULT).open = open;
        }
        self.shut();
        changed
    }

    /// What's in the button of a color field.
    fn color_face(&mut self, shown: Color, hex: &str, side: f32, open: bool) {
        self.describe(Meaning {
            value: hex.into(),
            expanded: if open { Expanded::Open } else { Expanded::Closed },
            ..Meaning::DEFAULT
        });
        let line = self.theme.text.alpha(0.25);
        self.start(Style {
            flow: Flow::Stack,
            w: Len::Px(side),
            h: Len::Px(side),
            radius: side * 0.25,
            clip: true,
            ..Style::DEFAULT
        });
        if shown.a < 1.0 {
            checkers(self);
        }
        self.block(Style { bg: shown, radius: side * 0.25, border: 1.0, border_color: line, ..all_over() });
        self.shut();
        self.text(hex, Style { lines: 1, features: Str::from_static("tnum"), ..Style::DEFAULT });
    }
}

impl ColorPlace {
    fn learn(&mut self, color: Color) {
        let c = color.to_hsv();
        if c.s > 0.0 && c.v > 0.0 {
            self.h = c.h;
        }
        // Colors may be brighter than what can be chosen here, and stay so until another one is
        if c.v > 0.0 {
            self.s = c.s.min(1.0);
        }
        self.v = c.v.max(0.0).min(1.0);
    }
}

impl Color {
    /// The hue is 0 for greys.
    pub fn to_hsv(self) -> Hsv {
        let most = self.r.max(self.g).max(self.b);
        let wide = most - self.r.min(self.g).min(self.b);
        if wide <= 0.0 {
            return Hsv { h: 0.0, s: 0.0, v: most };
        }
        let six = if most == self.r {
            (self.g - self.b) / wide
        } else if most == self.g {
            (self.b - self.r) / wide + 2.0
        } else {
            (self.r - self.g) / wide + 4.0
        };
        Hsv { h: (six / 6.0 + 1.0).fract(), s: wide / most, v: most }
    }
}

impl Hsv {
    pub fn color(self) -> Color {
        Color { r: self.channel(5.0), g: self.channel(3.0), b: self.channel(1.0), a: 1.0 }
    }

    /// Red, green and blue are the same curve over the hue, `n` sixths apart.
    fn channel(self, n: f32) -> f32 {
        let k = ((n + self.h * 6.0) / 6.0).fract() * 6.0;
        self.v - self.v * self.s * k.min(4.0 - k).clamp(0.0, 1.0)
    }
}

/// `#d11f3a`, and with `alpha` `#d11f3a80` when it isn't solid.
pub fn color_hex(c: Color, alpha: bool) -> String {
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let (r, g, b) = (byte(c.r), byte(c.g), byte(c.b));
    if alpha && c.a < 1.0 {
        format!("#{r:02x}{g:02x}{b:02x}{:02x}", byte(c.a))
    } else {
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

/// Reads `#d11f3a`, with or without the `#`, with alpha at the end, or short like `#d13`.
pub fn parse_color(text: &str) -> Option<Color> {
    let mut digits = [0.0f32; 8];
    let mut n = 0;
    for c in text.trim().trim_start_matches('#').chars() {
        *digits.get_mut(n)? = c.to_digit(16)? as f32;
        n += 1;
    }
    let mut parts = [0.0, 0.0, 0.0, 1.0];
    match n {
        3 | 4 => {
            for (part, d) in parts.iter_mut().zip(&digits[..n]) {
                *part = d / 15.0;
            }
        }
        6 | 8 => {
            for (part, d) in parts.iter_mut().zip(digits[..n].as_chunks::<2>().0) {
                *part = (d[0] * 16.0 + d[1]) / 255.0;
            }
        }
        _ => return None,
    }
    let [r, g, b, a] = parts;
    Some(Color { r, g, b, a })
}

// The parts

fn whole_steps(to: f32) -> Range {
    range(0.0, to, Steps { step: 1.0 })
}

/// Covers what it's in.
fn all_over() -> Style {
    Style { place: Place::Absolute, left: 0.0, top: 0.0, right: 0.0, bottom: 0.0, ..Style::DEFAULT }
}

/// Saturation to the right, brightness up.
fn color_area(ui: &mut Ui, label: &Str, c: &mut Hsv) {
    let t = ui.theme;
    ui.start(Style {
        key: Str::from_static("area"),
        label: label.clone(),
        role: Role::Slider,
        h: Len::Px(COLOR_AREA_H),
        radius: t.radius * 0.75,
        focusable: true,
        cursor: Cursor::Crosshair,
        focus: t.ring_gap(),
        // In one, as nothing of the hue shows at the round corners then
        gradient: corner_colors(WHITE, Hsv { h: c.h, s: 1.0, v: 1.0 }.color(), BLACK, BLACK),
        ..Style::DEFAULT
    });
    let size = ui.laid();
    let s = ui.signals();
    ui.drag();
    if (s.pressed || s.drag != Vec2::DEFAULT) && size.w > 0.0 && size.h > 0.0 {
        c.s = (s.at.x / size.w).clamp(0.0, 1.0);
        c.v = 1.0 - (s.at.y / size.h).clamp(0.0, 1.0);
    }
    let by = 0.01;
    let far = 0.1;
    if ui.key(Key::Left) {
        c.s -= by;
    }
    if ui.key(Key::Right) {
        c.s += by;
    }
    if ui.key(Key::Up) {
        c.v += by;
    }
    if ui.key(Key::Down) {
        c.v -= by;
    }
    if ui.key(Key::PageUp) {
        c.v += far;
    }
    if ui.key(Key::PageDown) {
        c.v -= far;
    }
    if ui.key(Key::Home) {
        c.s = 0.0;
    }
    if ui.key(Key::End) {
        c.s = 1.0;
    }
    c.s = c.s.clamp(0.0, 1.0);
    c.v = c.v.clamp(0.0, 1.0);
    let value = format!("{}%, {}%", fixed(c.s * 100.0, 0), fixed(c.v * 100.0, 0));
    ui.describe(Meaning { value: value.into(), ..Meaning::DEFAULT });
    if size.w > 0.0 {
        color_thumb(ui, vec2(c.s * size.w, (1.0 - c.v) * size.h), c.color());
    }
    ui.shut();
}

/// White with a dark line around it, so it's seen on every color.
fn color_thumb(ui: &mut Ui, at: Vec2, color: Color) {
    ui.block(Style {
        key: Str::from_static("thumb"),
        place: Place::Absolute,
        left: at.x - COLOR_THUMB * 0.5,
        top: at.y - COLOR_THUMB * 0.5,
        w: Len::Px(COLOR_THUMB),
        h: Len::Px(COLOR_THUMB),
        radius: COLOR_THUMB * 0.5,
        bg: Color { a: 1.0, ..color },
        border: 2.5,
        border_color: WHITE,
        layout_motion: Motion::None,
        motion: Motion::None,
        ghost: true,
        shadow: Shadow { color: BLACK.alpha(0.55), blur: 3.0, spread: 0.5, ..Shadow::DEFAULT },
        z: 1,
        ..Style::DEFAULT
    });
}

/// A slider over the colors that `body` puts on it.
fn color_strip(ui: &mut Ui, label: &Str, value: &mut f32, r: Range, color: Color, body: &dyn Fn(&mut Ui)) -> bool {
    let t = ui.theme;
    ui.start(Style {
        key: label.clone(),
        label: label.clone(),
        role: Role::Slider,
        h: Len::Px(COLOR_STRIP_H),
        radius: COLOR_STRIP_H * 0.5,
        focusable: true,
        cursor: Cursor::Pointer,
        focus: t.ring_gap(),
        ..Style::DEFAULT
    });
    let was = *value;
    let size = ui.laid();
    let s = ui.signals();
    ui.drag();
    if (s.pressed || s.drag != Vec2::DEFAULT) && size.w > 0.0 {
        *value = r.at(s.at.x / size.w);
    }
    ui.slide_by_keys(value, r);
    ui.slide_by_wheel(value, r);
    ui.tell_value(*value, r, 0, 0);
    ui.start(Style {
        place: Place::Absolute,
        left: 0.0,
        right: 0.0,
        top: COLOR_STRIP_H * 0.25,
        h: Len::Px(COLOR_STRIP_H * 0.5),
        flow: Flow::Row,
        radius: COLOR_STRIP_H * 0.25,
        clip: true,
        ghost: true,
        ..Style::DEFAULT
    });
    body(ui);
    ui.shut();
    if size.w > 0.0 {
        color_thumb(ui, vec2(r.part(*value) * size.w, COLOR_STRIP_H * 0.5), color);
    }
    ui.shut();
    !same_value(*value, was)
}

/// All hues, in two halves because a gradient has four colors at most.
fn hue_colors(ui: &mut Ui) {
    let (red, yellow, green) = (rgb(0xff0000), rgb(0xffff00), rgb(0x00ff00));
    let (cyan, blue, pink) = (rgb(0x00ffff), rgb(0x0000ff), rgb(0xff00ff));
    for [c0, c1, c2, c3] in [[red, yellow, green, cyan], [cyan, blue, pink, red]] {
        let gradient = Gradient { kind: GradientKind::Linear, angle: 0.0, c0, c1, c2, c3, ..Gradient::DEFAULT };
        ui.block(Style { w: Len::Fill, h: Len::Fill, gradient, ..Style::DEFAULT });
    }
}

/// What's behind colors that can be seen through.
fn checkers(ui: &mut Ui) {
    ui.canvas(Style { bg: WHITE, keep: 1, ..all_over() }, |p| {
        let side = 6.0;
        let grey = Ink { color: rgb(0xc4c4c4), ..Ink::DEFAULT };
        for y in 0..(p.size.y / side).ceil() as u32 {
            for x in 0..(p.size.x / side).ceil() as u32 {
                if (x + y) % 2 == 1 {
                    p.rect(rect(x as f32 * side, y as f32 * side, side, side), grey);
                }
            }
        }
    });
}

/// The color once what's typed is one.
fn hex_field(ui: &mut Ui, label: &str, text: &mut String, color: Color, alpha: bool) -> Option<Color> {
    let id = ui.field_id(label);
    ui.input.read_focus = true;
    if ui.focus != id {
        *text = color_hex(color, alpha);
    }
    let style = Style { w: Len::Fill, features: Str::from_static("tnum"), ..Style::DEFAULT };
    if !ui.text_field(label, text, FieldOptions { limit: 9, style, ..FieldOptions::DEFAULT }) {
        return None;
    }
    let mut c = parse_color(text)?;
    if !alpha {
        c.a = color.a;
    }
    Some(c)
}

fn swatch(ui: &mut Ui, c: Color, i: usize, on: bool) -> bool {
    let t = ui.theme;
    let side = (t.control * 0.7).round();
    ui.start(Style {
        key: format!("swatch {i}").into(),
        label: color_hex(c, true).into(),
        role: Role::Radio,
        w: Len::Px(side),
        h: Len::Px(side),
        radius: side * 0.25,
        bg: c,
        border: if on { 2.0 } else { 1.0 },
        border_color: if on { t.text } else { t.text.alpha(0.25) },
        pressable: true,
        focusable: true,
        cursor: Cursor::Pointer,
        hover: Look { scale: 1.1, ..Look::DEFAULT },
        press: Look { scale: 0.95, ..Look::DEFAULT },
        focus: t.ring_gap(),
        ..Style::DEFAULT
    });
    ui.describe(Meaning { checked: on_or_off(on), ..Meaning::DEFAULT });
    let hit = ui.clicked();
    ui.shut();
    hit && !on
}

#[cfg(test)]
mod tests;
