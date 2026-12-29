//! Small things: badges, chips, avatars, separators, cards, keyboard hints.

use crate::*;

impl Ui {
    /// A short word or number that stands out a little: `ui.badge("3", style().tone(Tone::Danger))`
    pub fn badge(&mut self, text: &str, mut style: Style) {
        let t = self.theme;
        let c = t.colors(if style.tone == Tone::Quiet { Tone::Plain } else { style.tone });
        let size = (self.text_size(style.size) * 0.82).round();
        let h = (size * 1.6).round();
        let own = std::mem::replace(&mut style.size, UNSET);
        let base = Style {
            role: Role::Status,
            flow: Flow::Row,
            align: Align::Center,
            justify: Justify::Center,
            min_w: h,
            h: Len::Px(h),
            pad_x: (h * 0.3).round(),
            radius: h * 0.5,
            bg: c.bg,
            fg: c.fg,
            size: or_else(own, size),
            weight: Weight::Semibold,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        // Numbers that count don't change its width with every step
        self.text(text, Style { lines: 1, features: Str::from_static("tnum"), ..Style::DEFAULT });
        self.shut();
    }

    /// A filter that's on or off: `ui.chip("Unread", &mut app.unread, style())`. `true` when it changed.
    pub fn chip(&mut self, label: &str, on: &mut bool, style: Style) -> bool {
        let t = self.theme;
        let c = t.colors(if *on && style.tone == Tone::Plain { Tone::Accent } else { style.tone });
        let mut base = chip_style(t, self.text_size(style.size), label, c);
        base.pressable = true;
        base.focusable = true;
        let s = self.dress(base, style);
        let n = self.start(s);
        if !*on {
            self.nodes[n as usize].style.border = 1.0;
        }
        let hit = self.clicked();
        self.press_at_once();
        *on ^= hit;
        self.describe(Meaning { checked: on_or_off(*on), ..Meaning::DEFAULT });
        self.text(label, Style { lines: 1, ..Style::DEFAULT });
        self.shut();
        hit
    }

    /// Something chosen that can be taken away again, by its cross or with Delete:
    /// `if ui.tag(name, style()) { app.names.remove(i); }`
    pub fn tag(&mut self, label: &str, style: Style) -> bool {
        let t = self.theme;
        let size = self.text_size(style.size);
        let c = t.colors(style.tone);
        let base = Style {
            pad_r: 2.0,
            key: label.into(),
            focusable: true,
            role: Role::ListItem,
            cursor: Cursor::Default,
            hover: Look::DEFAULT,
            press: Look::DEFAULT,
            ..chip_style(t, size, label, c)
        };
        let s = self.dress(base, style);
        self.start(s);
        let mut gone = self.key(Key::Delete) || self.key(Key::Backspace);
        self.text(label, Style { lines: 1, ..Style::DEFAULT });
        let side = (size * 1.4).round();
        self.start(Style {
            key: Str::from_static("x"),
            label: Str::from_static("×"),
            role: Role::Button,
            flow: Flow::Stack,
            w: Len::Px(side),
            h: Len::Px(side),
            radius: side * 0.5,
            align: Align::Center,
            justify: Justify::Center,
            pressable: true,
            cursor: Cursor::Pointer,
            bg: c.fg.alpha(0.0),
            hover: Look { bg: c.fg.alpha(0.14), ..Look::DEFAULT },
            press: Look { bg: c.fg.alpha(0.26), ..Look::DEFAULT },
            ..Style::DEFAULT
        });
        gone |= self.clicked();
        self.press_at_once();
        self.cross((size * 0.7).round(), c.fg);
        self.shut();
        self.shut();
        gone
    }

    /// Two crossed lines in a box of `side`, for things that close.
    pub fn cross(&mut self, side: f32, color: Color) {
        let thick = (side * 0.14).max(1.5);
        self.start(Style {
            flow: Flow::Stack,
            w: Len::Px(side),
            h: Len::Px(side),
            align: Align::Center,
            justify: Justify::Center,
            ghost: true,
            ..Style::DEFAULT
        });
        for rotate in [0.125, -0.125] {
            self.block(Style {
                w: Len::Px(side),
                h: Len::Px(thick),
                radius: thick * 0.5,
                bg: color,
                rotate,
                ..Style::DEFAULT
            });
        }
        self.shut();
    }

    /// A person: a picture with `image`, or the first letters of the name on a color that always is the same for it.
    /// As high as a control, `w` makes it another size.
    pub fn avatar(&mut self, name: &str, style: Style) {
        let t = self.theme;
        let side = own_side(&style).unwrap_or_else(|| t.height(self.text_size(style.size)));
        let hue = name_hue(name);
        let bg = if t.is_dark() { oklch(0.42, 0.08, hue) } else { oklch(0.86, 0.06, hue) };
        let pictured = style.image.n != 0;
        let base = Style {
            label: name.into(),
            role: Role::Image,
            flow: Flow::Stack,
            w: Len::Px(side),
            h: Len::Px(side),
            radius: side * 0.5,
            align: Align::Center,
            justify: Justify::Center,
            clip: true,
            bg,
            fg: bg.readable(),
            size: (side * 0.4).round(),
            weight: Weight::Semibold,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        if !pictured {
            self.text(&initials(name), Style { nowrap: true, ..Style::DEFAULT });
        }
        self.shut();
    }

    /// A line across a column.
    pub fn separator(&mut self, style: Style) {
        self.line(Len::Fill, Len::Px(1.0), style);
    }

    /// A line between things in a row, as high as the row.
    pub fn separator_up(&mut self, style: Style) {
        self.line(Len::Px(1.0), Len::Fill, style);
    }

    fn line(&mut self, w: Len, h: Len, style: Style) {
        let base = Style { role: Role::Separator, w, h, bg: self.theme.line, ..Style::DEFAULT };
        self.block(base.under(style));
    }

    /// A panel for things that belong together.
    pub fn card(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        let s = self.dress(card_style(self.theme), style);
        self.start(s);
        body(self);
        self.shut();
    }

    /// A card that's pressed as a whole. Needs a `key` or a `label`.
    pub fn card_button(&mut self, style: Style, body: impl FnOnce(&mut Ui)) -> bool {
        let hit = self.start_card_button(style);
        body(self);
        self.shut();
        hit
    }

    fn start_card_button(&mut self, style: Style) -> bool {
        let t = self.theme;
        let lifted = Shadow { color: BLACK.alpha(0.25), y: 4.0, blur: 14.0, ..Shadow::DEFAULT };
        let pushed = Shadow { color: BLACK.alpha(0.2), y: 1.0, blur: 3.0, ..Shadow::DEFAULT };
        let base = Style {
            role: Role::Button,
            cursor: Cursor::Pointer,
            pressable: true,
            focusable: true,
            hover: Look { border_color: t.muted, shadow: lifted, ..Look::DEFAULT },
            press: Look { bg: t.raised, shadow: pushed, ..Look::DEFAULT },
            focus: t.ring_look(),
            ..card_style(t)
        };
        let s = self.dress(base, style);
        self.start(s);
        let hit = self.clicked();
        self.press_at_once();
        hit
    }

    /// Stars, 0 to `most` of them: `ui.rating("Quality", &mut app.stars, 5, style())`. Pressing the last one again takes it
    /// back, and so do arrow keys. `true` when it changed.
    pub fn rating(&mut self, label: &str, stars: &mut usize, most: usize, style: Style) -> bool {
        let t = self.theme;
        let side = (self.text_size(style.size) * 1.5).round();
        let fill = t.of(if style.tone == Tone::Plain { Tone::Accent } else { style.tone });
        let base = Style {
            key: label.into(),
            label: label.into(),
            role: Role::Slider,
            flow: Flow::Row,
            h: Len::Px(side),
            radius: 4.0,
            cursor: Cursor::Pointer,
            focus: t.ring_look(),
            focusable: true,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        let was = *stars;
        let r = range(0.0, most as f32, Steps { step: 1.0 });
        let mut value = *stars as f32;
        if self.slide_by_keys(&mut value, r) || self.slide_by_wheel(&mut value, r) {
            *stars = value as usize;
        }
        for i in 0..most {
            self.start(Style {
                w: Len::Px(side),
                h: Len::Px(side),
                flow: Flow::Stack,
                align: Align::Center,
                justify: Justify::Center,
                ..Style::DEFAULT
            });
            if self.clicked() {
                *stars = if *stars == i + 1 { i } else { i + 1 };
            }
            let over = self.hovered();
            let held = self.pressed();
            let star = Style {
                w: Len::Px(side * 0.86),
                h: Len::Px(side * 0.86),
                fg: if i < *stars { fill } else { t.muted.alpha(0.35) },
                scale: if held {
                    0.85
                } else if over {
                    1.15
                } else {
                    1.0
                },
                role: Role::Group,
                ..Style::DEFAULT
            };
            self.icon(STAR_PATH, star);
            self.shut();
        }
        self.tell_value(*stars as f32, r, 0, 0);
        self.shut();
        *stars != was
    }

    /// Which keys to press: `ui.key_hint("Ctrl+Shift+P", style())`
    pub fn key_hint(&mut self, keys: &str, style: Style) {
        let t = self.theme;
        let size = if is_set(style.size) { style.size } else { (self.text_size(UNSET) * 0.82).round() };
        let h = (size * 1.65).round();
        let base = Style {
            label: keys.into(),
            role: Role::Text,
            flow: Flow::Row,
            gap: 3.0,
            align: Align::Center,
            size,
            fg: t.muted,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        let mut from = 0;
        for i in 0..=keys.len() {
            // "Ctrl++" ends with the plus key itself
            let ends = i == keys.len() || (keys.as_bytes()[i] == b'+' && i > from);
            if !ends {
                continue;
            }
            if i > from {
                self.start(Style {
                    flow: Flow::Row,
                    min_w: h,
                    h: Len::Px(h),
                    pad_x: (size * 0.4).round(),
                    radius: 4.0,
                    align: Align::Center,
                    justify: Justify::Center,
                    bg: t.raised,
                    borders: Some(Edges { l: 1.0, t: 1.0, r: 1.0, b: 2.0 }),
                    border_color: t.line,
                    ..Style::DEFAULT
                });
                self.text(&keys[from..i], Style { lines: 1, ..Style::DEFAULT });
                self.shut();
            }
            from = i + 1;
        }
        self.shut();
    }
}

/// For [`Ui::icon`], as all of these made for 24 x 24
pub const STAR_PATH: &str =
    "M12 2.5l2.94 5.96 6.56.95-4.75 4.63 1.12 6.55L12 17.5l-5.87 3.09 1.12-6.55L2.5 9.41l6.56-.95z";

fn chip_style(t: Theme, size: f32, label: &str, c: ToneColors) -> Style {
    let h = (t.height(size) * 0.82).round();
    Style {
        label: label.into(),
        role: Role::Checkbox,
        flow: Flow::Row,
        align: Align::Center,
        justify: Justify::Center,
        gap: (size * 0.3).round(),
        h: Len::Px(h),
        pad_x: (h * 0.42).round(),
        radius: h * 0.5,
        bg: c.bg,
        fg: c.fg,
        border_color: c.line,
        hover: Look { bg: c.hover, ..Look::DEFAULT },
        press: Look { bg: c.press, ..Look::DEFAULT },
        focus: t.ring_gap(),
        cursor: Cursor::Pointer,
        ..Style::DEFAULT
    }
}

fn card_style(t: Theme) -> Style {
    Style {
        role: Role::Group,
        bg: t.panel,
        border: 1.0,
        border_color: t.line,
        radius: t.radius * 1.5,
        pad: t.gap * 2.0,
        gap: t.gap,
        ..Style::DEFAULT
    }
}

/// Turns of the color wheel, from the name.
fn name_hue(name: &str) -> f32 {
    (id_of(0, name.as_bytes()) % 360) as f32 / 360.0
}

/// The capital of a letter, or the letter itself when it has none that's a single one, like ß.
fn capital(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

/// The first letters of the first and the last word.
fn initials(name: &str) -> String {
    let mut starts = name.split(' ').filter_map(|word| word.chars().next());
    let first = starts.next();
    let last = starts.next_back();
    first.into_iter().chain(last).map(capital).collect()
}

#[cfg(test)]
mod tests;
