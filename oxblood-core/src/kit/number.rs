//! A field for a number.

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct NumberOptions {
        /// Shows the name above the field
        pub titled: bool = false,
        /// Below the field. An error takes the helper's place and makes the field red.
        pub helper: Str = Str::EMPTY,
        pub error: Str = Str::EMPTY,
        /// Short text before and after the number, like a unit
        pub before: Str = Str::EMPTY,
        pub after: Str = Str::EMPTY,
        /// Shows buttons for less and more
        pub buttons: bool = true,
        pub read_only: bool = false,
        pub required: bool = false,
        /// Takes the focus when it appears, with all of it selected
        pub autofocus: bool = false,
        /// What the buttons are called
        pub less: Str = Str::from_static("Less"),
        pub more: Str = Str::from_static("More"),
        pub style: Style = Style::DEFAULT,
    }
}

/// How many steps Page Up, Page Down and an arrow with Shift go
pub(crate) const NUMBER_PAGE: f32 = 10.0;

/// How far to scroll for a step, in points. A notch of the wheel is always one.
pub(crate) const NUMBER_SCROLL: f32 = 24.0;

/// A button that's held down goes on after this long, and then again after each of these, in seconds
pub(crate) const NUMBER_HOLD: f64 = 0.4;

pub(crate) const NUMBER_NEXT: f64 = 0.06;

pub(crate) const MINUS_PATH: &str = "M6 11h12v2H6z";

pub(crate) const PLUS_PATH: &str = "M11 6h2v5h5v2h-5v5h-2v-5H6v-2h5z";

impl Ui {
    /// `if ui.number_field("Width", &mut app.width, range(0.0, 500.0, Steps::DEFAULT.step(1.0)), NumberOptions::DEFAULT.after("px"))`
    /// is `true` when the user changed the value. Arrow keys, Page Up and Down, the wheel while it has the focus, and
    /// buttons go in steps.
    /// `value` is always allowed: what's typed stays as it is, red while it's no number of the range, and counts as soon as
    /// it is one. When the field is left or with Enter, the nearest value that's allowed is taken, or the last one that was.
    pub fn number_field(&mut self, name: &str, value: &mut f32, r: Range, options: NumberOptions) -> bool {
        let o = options;
        let was = *value;
        let (align, fg) = (o.style.text_align, o.style.fg);
        let id = self.field_id(if o.style.key.is_empty() { name } else { &o.style.key });
        let bad = self.draft_is_bad(id, *value, r);
        let invalid = bad || !o.error.is_empty();
        let node = self.open_field(name, o.style, FieldFrame { titled: o.titled, error: invalid, area: false });
        if o.autofocus {
            self.focus_new();
        }
        let mut f = self.take_field(id);
        // The app set another one meanwhile
        if !same_value(f.draft_of, *value) {
            f.draft = None;
        }
        let works = !o.read_only && !is_disabled(self, node);
        if works {
            let steps = self.number_keys() + f.number_wheel(self);
            if steps != 0.0 {
                f.step_number(value, r, steps);
            }
        }
        if !self.focused() || !works {
            f.settle_number(value, r);
        }

        self.field_text(&o.before);
        let mut shown = f.draft.clone().unwrap_or_else(|| number_text(*value, r));
        // `edit_line` takes it again
        self.keep_field(f);
        let how = Editing { read_only: o.read_only, text_align: align, fg, ..Editing::DEFAULT };
        let e = self.edit_line(&mut shown, how);
        let mut f = self.take_field(id);
        if e.changed {
            if let Some(v) = number_typed(&shown, r) {
                *value = r.snap(v);
            }
            f.draft = Some(shown);
            f.draft_of = *value;
        }
        if e.submitted {
            f.settle_number(value, r);
        }
        self.field_text(&o.after);
        if o.buttons && !o.read_only {
            let mut steps = 0.0;
            let mut held = false;
            for (called, face, end, way) in [(&o.less, MINUS_PATH, r.low(), -1.0), (&o.more, PLUS_PATH, r.high(), 1.0)]
            {
                self.open_field_button(called, false, *value == end && f.draft.is_none());
                self.icon(face, Style::DEFAULT);
                steps += way * f.hold_button(self);
                held |= self.signals_here().pressed;
                self.shut();
            }
            if !held {
                f.again_at = 0.0;
            }
            if steps != 0.0 {
                f.step_number(value, r, steps);
            }
        }
        // Whoever reads the screen hears what's typed
        let says = f.draft.as_deref().map_or_else(|| number_text(*value, r).into(), Str::from);
        self.keep_field(f);
        self.shut();
        let below = self.field_below(&o.helper, &o.error, None, 0);
        let meaning = Meaning {
            value: says,
            now: *value,
            min: r.low(),
            max: r.high(),
            step: r.step,
            read_only: o.read_only,
            required: o.required,
            invalid,
            described_by: below,
            ..Meaning::DEFAULT
        };
        self.said.push(Said { node, meaning });
        self.shut();
        !same_value(*value, was)
    }

    /// What's being typed isn't a value yet.
    fn draft_is_bad(&self, id: u64, value: f32, r: Range) -> bool {
        self.focus == id
            && self.input.fields.iter().find(|f| f.id == id).is_some_and(|f| {
                f.draft.as_ref().is_some_and(|t| same_value(f.draft_of, value) && number_typed(t, r).is_none())
            })
    }

    /// Steps from keys, more is up.
    fn number_keys(&mut self) -> f32 {
        let mut steps = 0.0;
        let arrow = if self.input.mods.shift { NUMBER_PAGE } else { 1.0 };
        let keys = [(Key::Up, arrow), (Key::Down, -arrow), (Key::PageUp, NUMBER_PAGE), (Key::PageDown, -NUMBER_PAGE)];
        for (key, by) in keys {
            while self.key(key) {
                steps += by;
            }
        }
        steps
    }
}

/// Without steps any number may have been typed, so there are up to two digits more than a slider would show.
fn number_text(value: f32, r: Range) -> String {
    if r.step > 0.0 {
        return r.text(value);
    }
    let digits = r.decimals();
    fixed(value, digits.max(digits_after(value).min(digits + 2)))
}

/// The number that was typed, if it's one of the range. A comma is a point too.
fn number_typed(text: &str, r: Range) -> Option<f32> {
    parse_number(text).filter(|&v| v >= r.low() && v <= r.high())
}

fn parse_number(text: &str) -> Option<f32> {
    let plain = text.trim().replace(',', ".").replace('\u{2212}', "-");
    plain.parse().ok().filter(|v: &f32| v.is_finite())
}

impl EditField {
    /// Ends typing: the nearest value of the range, or the one from before when it isn't a number.
    fn settle_number(&mut self, value: &mut f32, r: Range) {
        if let Some(v) = self.draft.take().as_deref().and_then(parse_number) {
            *value = r.snap(v);
        }
    }

    fn step_number(&mut self, value: &mut f32, r: Range, steps: f32) {
        self.settle_number(value, r);
        *value = r.snap(*value + r.stride() * steps);
    }

    /// Steps from the wheel, only while the field has the focus, so that scrolling a page changes nothing.
    fn number_wheel(&mut self, ui: &mut Ui) -> f32 {
        if !ui.focused() {
            self.rolled = 0.0;
            return 0.0;
        }
        let w = ui.wheel(WheelWays::DEFAULT);
        let dy = w.delta.y;
        if dy == 0.0 {
            return 0.0;
        }
        if w.phase == Phase::Notch {
            return if dy > 0.0 { -1.0 } else { 1.0 };
        }
        self.rolled += dy;
        let steps = (self.rolled / NUMBER_SCROLL).trunc();
        self.rolled -= steps * NUMBER_SCROLL;
        -steps
    }

    /// How often the open button does its thing now: when it's pressed, and again and again while it's held.
    fn hold_button(&mut self, ui: &mut Ui) -> f32 {
        let s = ui.signals_here();
        if s.press_started {
            self.again_at = ui.now + NUMBER_HOLD;
            ui.used(true);
            return 1.0;
        }
        // Pressed by a tool for people who don't use the pointer
        if ui.clicked() && self.again_at == 0.0 {
            return 1.0;
        }
        if !s.pressed || self.again_at == 0.0 {
            return 0.0;
        }
        let due = ui.now >= self.again_at;
        if due {
            self.again_at = ui.now + NUMBER_NEXT;
        }
        ui.wake_in(self.again_at - ui.now);
        if due { 1.0 } else { 0.0 }
    }
}

#[cfg(test)]
mod tests;
