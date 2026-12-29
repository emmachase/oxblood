//! Things that are on or off, and one of several: checkboxes, switches, radio groups and segmented controls.
//! All of them say `true` when the user changed them.

use crate::*;

/// The space between lines of a label, so its first line is known to be as high as the box beside it
pub(crate) const LABEL_LINE: f32 = 1.4;

pub(crate) fn on_or_off(on: bool) -> Checked {
    if on { Checked::On } else { Checked::Off }
}

/// What's said about the `i`th of `count` when one of them is chosen.
fn one_of(on: bool, i: usize, count: usize) -> Meaning {
    Meaning { checked: on_or_off(on), pos: i as u32 + 1, count: count as u32, ..Meaning::DEFAULT }
}

impl Ui {
    /// `ui.checkbox("Remember me", &mut app.remember, style())`. With an empty text and a `label` it's only the box.
    pub fn checkbox(&mut self, label: &str, on: &mut bool, style: Style) -> bool {
        let mut state = on_or_off(*on);
        if !self.checkbox_mixed(label, &mut state, style) {
            return false;
        }
        *on = state == Checked::On;
        true
    }

    /// A checkbox that can also be [`Checked::Mixed`], for one that stands for several. Pressing it then turns all of them on.
    pub fn checkbox_mixed(&mut self, label: &str, state: &mut Checked, style: Style) -> bool {
        let size = self.text_size(style.size);
        let row = self.start_choice(label, Role::Checkbox, style);
        let hit = self.clicked();
        if hit {
            *state = on_or_off(*state != Checked::On);
        }
        let checked = if *state == Checked::None { Checked::Off } else { *state };
        self.describe(Meaning { checked, ..Meaning::DEFAULT });
        self.check_box(size, row, *state);
        self.choice_label(label);
        self.shut();
        hit
    }

    /// One of several, all of them seen: `ui.radio_group("Size", &mut app.size, &["Small", "Large"], style())`.
    /// `flow(Flow::Row)` puts them beside each other. An index that's none of the items chooses none. For more than texts
    /// see [`Ui::choices`].
    pub fn radio_group(&mut self, label: &str, chosen: &mut usize, items: &[impl AsRef<str>], style: Style) -> bool {
        self.radio_items(label, chosen, items.len(), &|i| items[i].as_ref(), style)
    }

    fn radio_items<'a>(
        &mut self,
        label: &str,
        chosen: &mut usize,
        count: usize,
        item: &dyn Fn(usize) -> &'a str,
        style: Style,
    ) -> bool {
        let size = self.text_size(style.size);
        let row = style.flow == Flow::Row;
        let tone = style.tone;
        let base = Style {
            key: label.into(),
            label: label.into(),
            role: Role::RadioGroup,
            gap: if row { self.theme.gap * 2.0 } else { 0.0 },
            wrap: row,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        let group = ChoiceGroup { id: self.id(), scope: self.scope, count };
        let mut changed = false;
        for i in 0..count {
            self.each(i as u64, |ui| {
                let state = ui.start_choice(item(i), Role::Radio, Style { key: ITEM.into(), tone, ..Style::DEFAULT });
                changed |= ui.choose_one(chosen, i, group);
                let on = *chosen == i;
                ui.describe(one_of(on, i, count));
                ui.radio_box(size, state, on);
                ui.choice_label(item(i));
                ui.shut();
            });
        }
        self.shut();
        changed
    }

    /// On or off, with its label in front. Takes effect at once, otherwise a checkbox is the right one.
    /// `w(Len::Fill)` puts the label and the switch at the two ends.
    pub fn switch(&mut self, label: &str, on: &mut bool, style: Style) -> bool {
        let size = self.text_size(style.size);
        let base = Style { justify: Justify::Between, ..Style::DEFAULT };
        let row = self.start_choice(label, Role::Switch, base.under(style));
        let hit = self.clicked();
        *on ^= hit;
        self.describe(Meaning { checked: on_or_off(*on), ..Meaning::DEFAULT });
        self.choice_label(label);
        self.switch_track(size, row, *on);
        self.shut();
        hit
    }

    /// The part of a switch that moves.
    pub(crate) fn switch_track(&mut self, size: f32, row: ChoiceRow, on: bool) {
        let t = self.theme;
        let h = (size * 1.45).round();
        let gap = (h * 0.15).round();
        let thumb = h - gap * 2.0;
        let off_bg = t.muted.alpha(if row.hovered { 0.65 } else { 0.5 });
        self.start(Style {
            flow: Flow::Row,
            h: Len::Px((size * LABEL_LINE).round().max(h)),
            align: Align::Center,
            ..Style::DEFAULT
        });
        self.start(Style {
            flow: Flow::Row,
            w: Len::Px((h * 1.8).round()),
            h: Len::Px(h),
            pad: gap,
            radius: h * 0.5,
            align: Align::Center,
            justify: if on { Justify::End } else { Justify::Start },
            bg: if on { row.colors.bg } else { off_bg },
            border: if on { row.gap } else { 0.0 },
            border_color: t.bg,
            shadow: row.ring,
            ..Style::DEFAULT
        });
        // Moves by itself, and gets longer under the finger
        self.block(Style {
            key: Str::from_static("thumb"),
            h: Len::Px(thumb),
            w: Len::Px(if row.pressed { (thumb * 1.3).round() } else { thumb }),
            radius: thumb * 0.5,
            bg: WHITE,
            shadow: Shadow { color: BLACK.alpha(0.3), y: 1.0, blur: 2.0, ..Shadow::DEFAULT },
            layout_motion: SNAPPY,
            ..Style::DEFAULT
        });
        self.shut();
        self.shut();
    }

    /// One of a few, beside each other and as wide as the widest:
    /// `ui.segmented("View", &mut app.view, &["List", "Grid"], style())`. The marker slides to the chosen one.
    pub fn segmented(&mut self, label: &str, chosen: &mut usize, items: &[impl AsRef<str>], style: Style) -> bool {
        self.segments(label, chosen, items.len(), &|i| items[i].as_ref(), style)
    }

    fn segments<'a>(
        &mut self,
        label: &str,
        chosen: &mut usize,
        count: usize,
        item: &dyn Fn(usize) -> &'a str,
        style: Style,
    ) -> bool {
        let t = self.theme;
        let size = self.text_size(style.size);
        let h = t.height(size);
        let edge = (h * 0.1).round();
        let tone = style.tone;
        let base = Style {
            key: label.into(),
            label: label.into(),
            role: Role::RadioGroup,
            flow: Flow::Row,
            min_h: h,
            pad: edge,
            radius: t.radius,
            bg: t.raised,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        let radius = (s.radius - edge).max(2.0);
        self.start(s);
        let group = ChoiceGroup { id: self.id(), scope: self.scope, count };
        let mut c = t.colors(tone);
        if tone == Tone::Plain {
            c.bg = if t.is_dark() { t.line } else { t.panel };
        }
        if *chosen < count {
            self.segment_marker(edge, radius, c.bg, *chosen as f32, (count - 1 - *chosen) as f32);
        }
        let mut changed = false;
        for i in 0..count {
            self.each(i as u64, |ui| {
                ui.start(Style {
                    key: ITEM.into(),
                    label: item(i).into(),
                    role: Role::Radio,
                    w: Len::Fill,
                    flow: Flow::Row,
                    align: Align::Center,
                    justify: Justify::Center,
                    pad_x: (h * 0.4).round(),
                    radius,
                    weight: Weight::Medium,
                    fg: t.muted,
                    cursor: Cursor::Pointer,
                    hover: Look { fg: t.text, ..Look::DEFAULT },
                    focus: t.ring_look(),
                    pressable: true,
                    ..Style::DEFAULT
                });
                // The marker goes there when the button goes down, not when it's let go
                changed |= ui.press_started() && ui.chose(chosen, i);
                changed |= ui.choose_one(chosen, i, group);
                let on = *chosen == i;
                if on {
                    let n = ui.here() as usize;
                    ui.nodes[n].style.fg = c.fg;
                    ui.nodes[n].style.hover.fg = c.fg;
                }
                ui.describe(one_of(on, i, count));
                ui.text(item(i), Style { lines: 1, ..Style::DEFAULT });
                ui.shut();
            });
        }
        self.shut();
        changed
    }

    /// What's behind the chosen one, with room for `before` and `after` others at its sides.
    fn segment_marker(&mut self, edge: f32, radius: f32, bg: Color, before: f32, after: f32) {
        self.start(Style {
            key: Str::from_static("marker"),
            flow: Flow::Row,
            place: Place::Absolute,
            left: edge,
            right: edge,
            top: edge,
            bottom: edge,
            ..Style::DEFAULT
        });
        self.block(Style { w: Len::Share(before), ..Style::DEFAULT });
        self.block(Style {
            key: Str::from_static("at"),
            w: Len::Fill,
            bg,
            radius,
            layout_motion: SNAPPY,
            shadow: Shadow { color: BLACK.alpha(0.2), y: 1.0, blur: 3.0, ..Shadow::DEFAULT },
            ..Style::DEFAULT
        });
        self.block(Style { w: Len::Share(after), ..Style::DEFAULT });
        self.shut();
    }
}

// What they're made of

/// What the parts of a checkbox and the like need to know about the row they're in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChoiceRow {
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    /// Around the box, when the row has the focus
    pub(crate) ring: Shadow,
    /// Between the ring and what's filled with a strong color, as in [`Theme::ring_gap`]
    pub(crate) gap: f32,
    pub(crate) colors: ToneColors,
}

/// How big the box is beside text of this size.
fn choice_side(size: f32) -> f32 {
    (size * 1.28).round()
}

impl Ui {
    /// Opens a row that's pressed as a whole, with a box and a label in it.
    pub(crate) fn start_choice(&mut self, label: &str, role: Role, style: Style) -> ChoiceRow {
        let t = self.theme;
        let colors = t.colors(if style.tone == Tone::Plain { Tone::Accent } else { style.tone });
        let size = self.text_size(style.size);
        let base = Style {
            label: label.into(),
            role,
            flow: Flow::Row,
            gap: (size * 0.6).round(),
            pad_y: (size * 0.3).round(),
            cursor: Cursor::Pointer,
            pressable: true,
            focusable: role != Role::Radio,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        let ring = if self.shows_focus() { t.ring_gap() } else { Look { border: 0.0, ..Look::DEFAULT } };
        ChoiceRow { hovered: self.hovered(), pressed: self.pressed(), ring: ring.shadow, gap: ring.border, colors }
    }

    /// Opens the box of a checkbox or radio button, in the middle of the first line of the label.
    fn start_choice_box(&mut self, size: f32, row: ChoiceRow, on: bool, round: bool) {
        let t = self.theme;
        let side = choice_side(size);
        self.start(Style {
            h: Len::Px((size * LABEL_LINE).round().max(side)),
            justify: Justify::Center,
            ..Style::DEFAULT
        });
        self.start(Style {
            flow: Flow::Stack,
            w: Len::Px(side),
            h: Len::Px(side),
            align: Align::Center,
            justify: Justify::Center,
            radius: if round { side * 0.5 } else { (side * 0.28).round() },
            bg: match (on, row.pressed) {
                (true, true) => row.colors.press,
                (true, false) => row.colors.bg,
                (false, true) => t.hover,
                (false, false) => t.text.alpha(0.0),
            },
            border: if on { row.gap } else { 1.5 },
            border_color: if on {
                t.bg
            } else if row.hovered {
                t.text
            } else {
                t.muted
            },
            shadow: row.ring,
            ..Style::DEFAULT
        });
    }

    fn end_choice_box(&mut self) {
        self.shut();
        self.shut();
    }

    /// The box of a checkbox with what's in it.
    pub(crate) fn check_box(&mut self, size: f32, row: ChoiceRow, state: Checked) {
        let mixed = state == Checked::Mixed;
        self.start_choice_box(size, row, state == Checked::On || mixed, false);
        let side = choice_side(size);
        self.check_mark(side, row.colors.fg, state == Checked::On);
        self.block(Style {
            place: Place::Absolute,
            left: side * 0.25,
            top: (side * 0.5).round() - 1.0,
            w: Len::Px(side * 0.5),
            h: Len::Px(2.0),
            radius: 1.0,
            bg: row.colors.fg,
            scale: if mixed { 1.0 } else { 0.3 },
            opacity: if mixed { 1.0 } else { 0.0 },
            ..Style::DEFAULT
        });
        self.end_choice_box();
    }

    /// The circle of a radio button.
    pub(crate) fn radio_box(&mut self, size: f32, row: ChoiceRow, on: bool) {
        self.start_choice_box(size, row, on, true);
        let dot = (choice_side(size) * 0.4).round();
        self.block(Style {
            w: Len::Px(dot),
            h: Len::Px(dot),
            radius: dot * 0.5,
            bg: row.colors.fg,
            scale: if on { 1.0 } else { 0.0 },
            ..Style::DEFAULT
        });
        self.end_choice_box();
    }

    /// Two sides of a box, turned. It grows into view.
    pub(crate) fn check_mark(&mut self, side: f32, color: Color, shown: bool) {
        let line = (side * 0.12).max(1.5);
        self.block(Style {
            w: Len::Px(side * 0.34),
            h: Len::Px(side * 0.6),
            borders: Some(Edges { r: line, b: line, ..Edges::DEFAULT }),
            border_color: color,
            rotate: 0.125,
            y: 0.0 - side * 0.07,
            scale: if shown { 1.0 } else { 0.4 },
            opacity: if shown { 1.0 } else { 0.0 },
            ..Style::DEFAULT
        });
    }

    fn choice_label(&mut self, label: &str) {
        if !label.is_empty() {
            self.text(label, Style { line_height: LABEL_LINE, ..Style::DEFAULT });
        }
    }
}

/// The key of each one in a group
const ITEM: &str = "item";

/// The group that a radio button is in: its id, the scope around it and how many there are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChoiceGroup {
    pub(crate) id: u64,
    pub(crate) scope: u64,
    pub(crate) count: usize,
}

impl ChoiceGroup {
    /// The id of what's declared with the key [`ITEM`] in `ui.each(i)` right in the group.
    pub(crate) fn item(self, i: usize) -> u64 {
        id_of(self.id ^ id_nth(self.scope, 0x11, i as u64), ITEM.as_bytes())
    }
}

impl Ui {
    /// Chooses the open one, and gives it the focus.
    pub(crate) fn chose(&mut self, chosen: &mut usize, i: usize) -> bool {
        if *chosen == i {
            return false;
        }
        *chosen = i;
        self.set_focus(self.id());
        self.declare_again();
        true
    }

    /// For the open one of several, the `i`th: chooses it when it's pressed, or another one by arrow keys. Only the chosen
    /// one can have the focus, so Tab goes to it and past the others. `true` when the choice changed.
    pub(crate) fn choose_one(&mut self, chosen: &mut usize, i: usize, g: ChoiceGroup) -> bool {
        if self.clicked() && self.chose(chosen, i) {
            self.may_focus(true);
            return true;
        }
        let has_it = *chosen == i || (i == 0 && *chosen >= g.count);
        self.may_focus(has_it);
        if !has_it {
            return false;
        }
        let mut to = i;
        if self.key(Key::Down) || self.key(Key::Right) {
            to = (i + 1) % g.count;
        }
        if self.key(Key::Up) || self.key(Key::Left) {
            to = (i + g.count - 1) % g.count;
        }
        if self.key(Key::Home) {
            to = 0;
        }
        if self.key(Key::End) {
            to = g.count - 1;
        }
        if to == i {
            return false;
        }
        *chosen = to;
        self.set_focus(g.item(to));
        true
    }

    fn may_focus(&mut self, may: bool) {
        let n = self.here() as usize;
        self.nodes[n].style.focusable = may;
    }
}

#[cfg(test)]
mod tests;
