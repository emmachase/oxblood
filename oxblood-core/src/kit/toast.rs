//! Short messages at the edge of the window that go away on their own. They can be sent from anywhere there's a `ui`,
//! and the app keeps nothing:
//! ```ignore
//! if ui.button("Archive", style()) {
//!     archive(app);
//!     ui.toast("Archived", ToastOptions::DEFAULT.key("archived").action("Undo"));
//! }
//! if ui.toast_pressed("archived") { bring_back(app) }
//! ```
//! They stack at the bottom right, or where `ui.toast_place` says: `ui.toast_place = From::Top`, and as far from the edges as
//! `ui.toast_pad` says. For one with more in it than texts, a node with [`Place::Window`] does the same with whatever is in it.

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct ToastOptions {
        /// A toast with the same key is replaced and starts over. Without one, that's the text.
        pub key: Str = Str::EMPTY,
        /// The label of a button in it, see [`Ui::toast_pressed`]
        pub action: Str = Str::EMPTY,
        /// [`Tone::Danger`] is told to assistive technology at once
        pub tone: Tone = Tone::Plain,
        /// Before the text, as in [`Ui::icon`], in the color of the tone
        pub icon: Str = Str::EMPTY,
        /// Smaller, below the text
        pub detail: Str = Str::EMPTY,
        /// How long it's there while nobody looks at it. 0 for until it's closed. By default 4, or 8 with an action.
        pub secs: f32 = UNSET,
    }
}

defaults! {
    /// The messages that are there, the oldest first.
    #[derive(Clone, Debug)]
    pub(crate) struct Toasts {
        pub(crate) items: Vec<Toast> = Vec::new(),
        /// Key of the one whose action was pressed, and the pass that saw it
        pub(crate) pressed: Str = Str::EMPTY,
        pub(crate) pressed_in: u64 = 0,
        /// The pointer or the focus is on one, so time stands still
        pub(crate) held: bool = false,
        /// When time was last taken off
        pub(crate) at: f64 = 0.0,
        /// The box around them stays this long after the last, so that one can leave with motion
        pub(crate) until: f64 = 0.0,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Toast {
    pub(crate) key: Str,
    pub(crate) text: Str,
    pub(crate) detail: Str,
    pub(crate) icon: Str,
    pub(crate) action: Str,
    pub(crate) tone: Tone,
    pub(crate) left: f64,
    pub(crate) forever: bool,
}

pub(crate) const TOASTS_MOST: usize = 4;

pub(crate) const TOAST_WIDE: f32 = 380.0;

impl Ui {
    /// Shows a message at the edge of the window.
    pub fn toast(&mut self, text: &str, options: ToastOptions) {
        let ToastOptions { key, action, tone, icon, detail, secs } = options;
        let time = or_else(secs, if action.is_empty() { 4.0 } else { 8.0 });
        let text = Str::from(text);
        let new = Toast {
            key: if key.is_empty() { text.clone() } else { key },
            text,
            detail,
            icon,
            action,
            tone,
            left: f64::from(time),
            forever: time <= 0.0,
        };
        self.age_toasts();
        let items = &mut self.floats.toasts.items;
        match items.iter_mut().find(|t| t.key == new.key) {
            Some(same) => *same = new,
            None => items.push(new),
        }
        if items.len() > TOASTS_MOST {
            items.remove(0);
        }
    }

    /// The action of the toast with this key was pressed. True once.
    pub fn toast_pressed(&mut self, key: &str) -> bool {
        let toasts = &mut self.floats.toasts;
        if toasts.pressed_in == 0 || toasts.pressed != *key {
            return false;
        }
        toasts.pressed_in = 0;
        true
    }

    /// Takes a toast away before its time.
    pub fn close_toast(&mut self, key: &str) {
        let toasts = &mut self.floats.toasts;
        if let Some(i) = toasts.items.iter().position(|t| t.key == *key) {
            toasts.items.remove(i);
            toasts.until = self.now + 1.0;
        }
    }

    /// Declares the toasts, after everything else in a frame.
    pub(crate) fn show_toasts(&mut self) {
        // Nobody asked for it in a whole frame
        if self.floats.toasts.pressed_in + PASSES_OF_FRAME < self.frame {
            self.floats.toasts.pressed_in = 0;
        }
        self.age_toasts();
        if self.floats.toasts.items.is_empty() && self.now >= self.floats.toasts.until {
            return;
        }
        let (side, down) = toast_corner(self.toast_place);
        let pad = self.toast_pad;
        self.start(Style {
            key: Str::from_static("toasts"),
            place: Place::Window,
            left: 0.0,
            right: 0.0,
            top: if down == Align::End { UNSET } else { 0.0 },
            bottom: if down == Align::Start { UNSET } else { 0.0 },
            max_h: self.size.y,
            pad_l: pad.l,
            pad_t: pad.t,
            pad_r: pad.r,
            pad_b: pad.b,
            gap: 8.0,
            align: side,
            justify: if down == Align::Center { Justify::Center } else { Justify::Start },
            ghost: true,
            z: 1000,
            ..Style::DEFAULT
        });
        if self.appears() {
            // One that comes with its parent doesn't play `enter`
            self.awake = true;
            self.shut();
            return;
        }
        let mut gone = Vec::new();
        let mut held = false;
        let count = self.floats.toasts.items.len();
        for i in 0..count {
            // The newest is next to the edge
            let item = self.floats.toasts.items[if down == Align::Start { count - 1 - i } else { i }].clone();
            let (closes, holds) = self.toast_box(&item);
            held |= holds;
            if closes {
                gone.push(item.key);
            }
        }
        self.shut();
        self.floats.toasts.held = held;
        if !held {
            for item in self.floats.toasts.items.iter().filter(|item| !item.forever) {
                self.wake_at = self.wake_at.min(self.now + item.left);
            }
        }
        if !gone.is_empty() {
            self.declare_again();
        }
        for key in gone {
            self.close_toast(&key);
        }
    }

    /// Takes time off since the last pass, unless they're held.
    fn age_toasts(&mut self) {
        let now = self.now;
        let toasts = &mut self.floats.toasts;
        let passed = now - toasts.at;
        toasts.at = now;
        if toasts.held {
            return;
        }
        let count = toasts.items.len();
        toasts.items.retain_mut(|item| {
            item.left -= passed;
            item.left > 0.0 || item.forever
        });
        if toasts.items.len() < count {
            toasts.until = now + 1.0;
        }
    }

    /// One of them. Says whether it goes away now, and whether it's held.
    fn toast_box(&mut self, item: &Toast) -> (bool, bool) {
        let t = self.theme;
        let urgent = item.tone == Tone::Danger;
        let (side, down) = toast_corner(self.toast_place);
        let back = if side == Align::Start { -1.0 } else { 1.0 };
        let n = self.start(Style {
            key: item.key.clone(),
            role: if urgent { Role::Alert } else { Role::Status },
            flow: Flow::Row,
            align: Align::Center,
            gap: 8.0,
            pad_l: 14.0,
            pad_r: 6.0,
            pad_y: 6.0,
            max_w: TOAST_WIDE,
            enter: Look {
                opacity: 0.0,
                y: if down == Align::Start { -16.0 } else { 16.0 },
                scale: 0.97,
                ..Look::DEFAULT
            },
            exit: Look { opacity: 0.0, x: 40.0 * back, ..Look::DEFAULT },
            ..self.panel_style()
        }) as usize;
        self.describe(Meaning { live: if urgent { Live::Now } else { Live::Polite }, ..Meaning::DEFAULT });
        let colored = !matches!(item.tone, Tone::Plain | Tone::Quiet);
        if !item.icon.is_empty() {
            let fg = if colored { t.of(item.tone) } else { t.muted };
            self.icon(&item.icon, Style { w: Len::Px(20.0), h: Len::Px(20.0), fg, ..Style::DEFAULT });
        } else if colored {
            let bg = t.of(item.tone);
            self.block(Style { w: Len::Px(8.0), h: Len::Px(8.0), radius: 4.0, bg, ..Style::DEFAULT });
        }
        let room = Style { w: Len::Fill, min_w: 0.0, pad_y: 6.0, ..Style::DEFAULT };
        if item.detail.is_empty() {
            self.text(&item.text, room);
        } else {
            self.col(Style { gap: 2.0, ..room }, |ui| {
                ui.text(&item.text, Style { weight: Weight::Medium, ..Style::DEFAULT });
                ui.text(&item.detail, Style { fg: t.muted, size: t.size * 0.9, ..Style::DEFAULT });
            });
        }
        let mut closes = false;
        // Its label is shown whole. The text gives way, as that can take more lines
        if !item.action.is_empty() {
            let quiet = Style { tone: Tone::Quiet, fg: t.ink(Tone::Accent), ..Style::DEFAULT };
            if self.button_with(quiet, |ui| ui.text(&item.action, Style { nowrap: true, ..Style::DEFAULT })) {
                self.floats.toasts.pressed = item.key.clone();
                self.floats.toasts.pressed_in = self.frame;
                closes = true;
            }
        }
        closes |= self.toast_cross();
        let inside = self.focus_within();
        if inside && self.shortcut("Escape") {
            closes = true;
        }
        let wide = self.laid().w;
        if self.pushed_out(if side == Align::Start { Edge::Left } else { Edge::Right }, wide) {
            self.nodes[n].style.exit = Look { opacity: 0.0, x: wide * back, ..Look::DEFAULT };
            closes = true;
        }
        let holds = self.hovered() || inside || self.input.held == self.id();
        self.shut();
        (closes, holds)
    }

    /// The button that closes a toast. True when it was pressed.
    fn toast_cross(&mut self) -> bool {
        let t = self.theme;
        let high = Len::Px(t.height(self.text_size(UNSET)));
        self.start(Style {
            key: Str::from_static("close"),
            label: Str::from_static("Close"),
            role: Role::Button,
            align: Align::Center,
            justify: Justify::Center,
            w: high,
            h: high,
            radius: t.radius,
            fg: t.muted,
            hover: Look { bg: t.hover, fg: t.text, ..Look::DEFAULT },
            focus: t.ring_look(),
            pressable: true,
            focusable: true,
            ..Style::DEFAULT
        });
        self.menu_mark(CROSS_ICON, 16.0);
        let pressed = self.clicked();
        self.shut();
        pressed
    }
}

/// Across and down.
fn toast_corner(place: From) -> (Align, Align) {
    let side = match place {
        From::TopLeft | From::Left | From::BottomLeft => Align::Start,
        From::Top | From::Center | From::Bottom => Align::Center,
        _ => Align::End,
    };
    let down = match place {
        From::TopLeft | From::Top | From::TopRight => Align::Start,
        From::Left | From::Center | From::Right => Align::Center,
        _ => Align::End,
    };
    (side, down)
}

pub(crate) const PASSES_OF_FRAME: u64 = 4;

pub(crate) const CROSS_ICON: &str =
    "M6.4 5L12 10.6 17.6 5 19 6.4 13.4 12l5.6 5.6-1.4 1.4-5.6-5.6L6.4 19 5 17.6l5.6-5.6L5 6.4z";

#[cfg(test)]
mod tests;
