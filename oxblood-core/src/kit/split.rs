//! The line between two parts of a window that can be dragged:
//!
//! ```ignore
//! ui.row(style().h(Len::Fill), |ui| {
//!     ui.col(style().w(app.side), |ui| ..);
//!     ui.splitter("Sidebar", &mut app.side, range(160.0, 400.0, Steps::DEFAULT), Splitting::DEFAULT.reset(240.0));
//!     ui.col(style().w(Len::Fill), |ui| ..);
//! });
//! ```

use crate::*;

options! {
    /// How a splitter works, after its label, value and limits.
    #[derive(Clone, Debug)]
    pub struct Splitting {
        /// The size is that of what comes after it, for a panel at the right or the bottom
        pub after: bool = false,
        /// What a double click or Enter goes back to, what it was at first when it isn't set
        pub reset: f32 = UNSET,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    struct SplitPlace {
        known: bool = false,
        first: f32 = 0.0,
        from: f32 = 0.0,
    }
}

/// How far an arrow key moves it, and Page Up and Page Down
const SPLIT_STEP: f32 = 8.0;

const SPLIT_PAGE: f32 = 64.0;

impl Ui {
    /// Changes `size`, in points, of the part before it, by dragging or with arrow keys, Home and End. In a row it stands,
    /// in a column it lies. True when the user changed it.
    pub fn splitter(&mut self, label: &str, size: &mut f32, limits: Range, how: Splitting) -> bool {
        let t = self.theme;
        let beside = self.nodes[self.here() as usize].style.flow == Flow::Row;
        let mut line = Style {
            label: label.into(),
            role: Role::Separator,
            z: 1,
            bg: t.line,
            self_align: Some(Align::Stretch),
            focusable: true,
            ..Style::DEFAULT
        };
        if beside {
            line.w = Len::Px(1.0);
        } else {
            line.h = Len::Px(1.0);
        }
        let mut style = how.style;
        if style.key.is_empty() {
            style.key = label.into();
        }
        let s = self.dress(line, style);
        self.start(s);
        let was = *size;
        let place = self.state(SplitPlace::DEFAULT);
        if !place.known {
            *place = SplitPlace { known: true, first: *size, from: *size };
        }
        let mut st = *place;
        let reset = or_else(how.reset, st.first);
        split_keys(self, beside, size, limits, reset, how.after);

        self.start(split_zone(beside, -(t.gap * 0.5).round()));
        if self.double_clicked() {
            *size = reset;
        }
        let begins = self.drag_started();
        let step = self.drag();
        let total = self.drag_total();
        let held = self.pressed();
        let lit = held || self.hovered();
        if begins || step != Vec2::DEFAULT {
            if begins {
                st.from = *size;
            }
            let by = if beside { total.x } else { total.y };
            *size = st.from + (if how.after { -by } else { by });
        }
        self.shut();
        *size = limits.snap(size.clamp(limits.low(), limits.high()));
        if held {
            // What's beside it stays at the pointer
            let around = self.nodes[self.here() as usize].parent;
            if around != NIL {
                let kept = self.nodes[around as usize].kept;
                self.kept[kept as usize].snap = true;
            }
        }
        *self.state(SplitPlace::DEFAULT) = st;

        let shows_focus = self.shows_focus();
        let thick = self.animate("thick", if lit || shows_focus { 3.0 } else { 0.0 }, Motion::Default);
        if thick > 0.0 {
            let mut bar = Style {
                place: Place::Absolute,
                bg: if shows_focus { t.ring } else { t.accent },
                layout_motion: Motion::None,
                ghost: true,
                ..Style::DEFAULT
            };
            let out = 0.5 - thick * 0.5;
            if beside {
                (bar.left, bar.w, bar.top, bar.bottom) = (out, Len::Px(thick), 0.0, 0.0);
            } else {
                (bar.top, bar.h, bar.left, bar.right) = (out, Len::Px(thick), 0.0, 0.0);
            }
            self.block(bar);
        }
        self.describe(Meaning { now: *size, min: limits.low(), max: limits.high(), ..Meaning::DEFAULT });
        self.shut();
        if *size == was {
            return false;
        }
        self.declare_again();
        true
    }
}

/// What takes the pointer. Wider than the line, or nobody could hit it.
fn split_zone(beside: bool, out: f32) -> Style {
    let (x, y, cursor) = if beside { (out, 0.0, Cursor::ResizeX) } else { (0.0, out, Cursor::ResizeY) };
    Style {
        key: Str::from_static("zone"),
        place: Place::Absolute,
        keep_focus: true,
        cursor,
        left: x,
        right: x,
        top: y,
        bottom: y,
        ..Style::DEFAULT
    }
}

fn split_keys(ui: &mut Ui, beside: bool, size: &mut f32, limits: Range, reset: f32, after: bool) {
    let got = ui.take_key(|key, mods| {
        !mods.ctrl
            && !mods.alt
            && !mods.super_key
            && match key {
                Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Enter => true,
                Key::Left | Key::Right => beside,
                Key::Up | Key::Down => !beside,
                _ => false,
            }
    });
    let Some((key, _)) = got else { return };
    // The way the line goes
    let by = match key {
        Key::Home => {
            *size = if after { limits.high() } else { limits.low() };
            return;
        }
        Key::End => {
            *size = if after { limits.low() } else { limits.high() };
            return;
        }
        Key::Enter => {
            *size = reset;
            return;
        }
        Key::Left | Key::Up => -SPLIT_STEP,
        Key::Right | Key::Down => SPLIT_STEP,
        Key::PageUp => -SPLIT_PAGE,
        _ => SPLIT_PAGE,
    };
    *size += if after { -by } else { by };
}

#[cfg(test)]
mod tests;
