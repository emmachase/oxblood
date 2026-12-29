//! Things to press: buttons, buttons that stay down, groups of them, and links. All of them say `true` once when they're
//! pressed with the pointer, or with Enter or Space.

use crate::*;

impl Ui {
    /// `if ui.button("Save", style().accent()) { .. }`
    pub fn button(&mut self, label: &str, style: Style) -> bool {
        self.start_button(label, false, false, style);
        self.text(label, Style { lines: 1, ..Style::DEFAULT });
        self.end_button()
    }

    /// A button with anything in it: `if ui.button_with(style().key("go"), |ui| ..) { .. }`. Give it a `label` when there's
    /// no text inside, or a `key`.
    pub fn button_with(&mut self, style: Style, body: impl FnOnce(&mut Ui)) -> bool {
        self.start_button("", false, false, style);
        body(self);
        self.end_button()
    }

    /// Stays down while `on`: `ui.toggle_button("Bold", &mut app.bold, style())`. `true` when it changed.
    pub fn toggle_button(&mut self, label: &str, on: &mut bool, style: Style) -> bool {
        self.start_button(label, *on, false, style);
        self.describe(Meaning { checked: on_or_off(*on), ..Meaning::DEFAULT });
        self.text(label, Style { lines: 1, ..Style::DEFAULT });
        let hit = self.end_button();
        *on ^= hit;
        hit
    }

    /// A square button with a picture from SVG path text made for 24 x 24:
    /// `ui.icon_button("Star", STAR_PATH, style().tone(Tone::Quiet))`.
    /// The label isn't shown, it's the name for screen readers.
    pub fn icon_button(&mut self, label: &str, svg: &str, style: Style) -> bool {
        self.start_button(label, false, true, style);
        self.icon(svg, Style::DEFAULT);
        self.end_button()
    }

    /// An icon button that stays down while `on`.
    pub fn icon_toggle(&mut self, label: &str, svg: &str, on: &mut bool, style: Style) -> bool {
        self.start_button(label, *on, true, style);
        self.describe(Meaning { checked: on_or_off(*on), ..Meaning::DEFAULT });
        self.icon(svg, Style::DEFAULT);
        let hit = self.end_button();
        *on ^= hit;
        hit
    }

    /// Text that's pressed, in a paragraph's size: `if ui.link("Read more", style()) { .. }`
    pub fn link(&mut self, label: &str, style: Style) -> bool {
        let t = self.theme;
        let ink = t.ink(if style.tone == Tone::Plain { Tone::Accent } else { style.tone });
        let base = Style {
            label: label.into(),
            role: Role::Link,
            flow: Flow::Row,
            fg: ink,
            radius: 3.0,
            cursor: Cursor::Pointer,
            press: Look { fg: ink.mix(t.text, 0.5), ..Look::DEFAULT },
            focus: t.ring_look(),
            pressable: true,
            focusable: true,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        let hit = self.clicked();
        self.press_at_once();
        let underline = self.hovered();
        self.rich(Style::DEFAULT, |p| p.text(label, Span { underline, ..Span::DEFAULT }));
        self.shut();
        hit
    }

    /// Joins the buttons inside to one, with a line between them. Arrow keys move in it.
    /// ```ignore
    /// ui.button_group(style(), |ui| {
    ///     ui.toggle_button("Bold", &mut app.bold, style());
    ///     ui.toggle_button("Italic", &mut app.italic, style());
    /// });
    /// ```
    pub fn button_group(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        self.start_button_group(style);
        body(self);
        self.shut();
    }

    fn start_button_group(&mut self, style: Style) {
        let t = self.theme;
        let base = Style {
            role: Role::Toolbar,
            flow: Flow::Row,
            gap: 1.0,
            pad: 1.0,
            bg: t.line,
            radius: t.radius,
            clip: true,
            arrows: Arrows::X,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
    }

    /// Right inside of a [`Ui::button_group`].
    fn in_button_group(&self) -> bool {
        let s = &self.nodes[self.here() as usize].style;
        s.role == Role::Toolbar && s.clip && s.arrows == Arrows::X
    }

    /// Opens a button. `on` is held down for good, `square` as wide as it's high.
    pub(crate) fn start_button(&mut self, label: &str, on: bool, square: bool, style: Style) -> u32 {
        let t = self.theme;
        let mut c = t.colors(style.tone);
        if on {
            if style.tone == Tone::Plain {
                c = t.colors(Tone::Accent);
            } else {
                c.bg = c.press;
                c.hover = c.press;
            }
        }
        // Told from the background by a line, not by a strong color
        let plain = style.tone == Tone::Plain && !on;
        let h = t.height(self.text_size(style.size));
        let mut base = Style {
            label: label.into(),
            role: Role::Button,
            flow: Flow::Row,
            align: Align::Center,
            justify: Justify::Center,
            gap: (h * 0.25).round(),
            min_h: h,
            pad_x: if square { 0.0 } else { (h * 0.44).round() },
            weight: Weight::Medium,
            bg: c.bg,
            fg: c.fg,
            hover: Look { bg: c.hover, ..Look::DEFAULT },
            press: Look { bg: c.press, ..Look::DEFAULT },
            cursor: Cursor::Pointer,
            pressable: true,
            focusable: true,
            ..Style::DEFAULT
        };
        if square {
            base.w = Len::Px(h);
        }
        if self.in_button_group() {
            // The group's line around it is part of the height
            base.min_h = h - 2.0;
            // It's cut at the edge of the group, so the ring goes inside
            base.focus = Look { border: 2.0, border_color: if plain { t.ring } else { c.fg }, ..Look::DEFAULT };
        } else {
            base.radius = t.radius;
            // Filled ones are told from the background by their color, plain ones by a line
            if plain {
                base.border = 1.0;
                base.border_color = c.line;
            }
            base.focus = if style.tone == Tone::Quiet || plain { t.ring_look() } else { t.ring_gap() };
        }
        let s = self.dress(base, style);
        self.start(s)
    }

    /// Closes what [`Ui::start_button`] opened, `true` when it was pressed.
    pub(crate) fn end_button(&mut self) -> bool {
        let hit = self.clicked();
        self.press_at_once();
        self.shut();
        hit
    }
}

#[cfg(test)]
mod tests;
