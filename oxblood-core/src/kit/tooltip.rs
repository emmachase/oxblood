//! A few words about what's under the pointer or has the keyboard focus.
//! ```ignore
//! if ui.button("Save", style()) { save(app) }
//! ui.tip("Saves the file", TipOptions::DEFAULT.anchor(ui.last_id()));
//! ui.row(style(), |ui| ui.tip("About the whole row", TipOptions::DEFAULT));
//! ```

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct TipOptions {
        pub place: Place = Place::Above,
        /// What it's about, the open node when 0. See [`Ui::last_id`].
        pub anchor: u64 = 0,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    /// What tooltips remember. Only one is there at a time.
    #[derive(Clone, Debug)]
    pub(crate) struct TipTime {
        /// The node it's about, 0 for none, and since when
        pub(crate) owner: u64 = 0,
        pub(crate) since: f64 = 0.0,
        pub(crate) shown: bool = false,
        /// It doesn't wait, because another one was there just before or it came by keyboard
        pub(crate) at_once: bool = false,
        /// Was pressed, so it's known what it does
        pub(crate) pressed: bool = false,
        /// When one was last taken away
        pub(crate) hidden_at: f64 = -10.0,
        /// The nodes with a tooltip that have the pointer on them, in this pass and in the last one, with their depth
        pub(crate) pass: u64 = 0,
        pub(crate) over: Vec<TipOver> = Vec::new(),
        pub(crate) before: Vec<TipOver> = Vec::new(),
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TipOver {
    pub(crate) id: u64,
    pub(crate) depth: u32,
}

pub(crate) const TIP_WAIT: f64 = 0.5;

/// So long after one is gone, the next one comes at once
pub(crate) const TIP_AGAIN: f64 = 0.4;

pub(crate) const TIP_WIDE: f32 = 280.0;

impl Ui {
    /// Says something about the open node or `anchor` when the pointer rests on it, or when it gets the focus by keyboard.
    /// The pointer goes through it, and of nodes in each other the innermost one's is shown.
    pub fn tip(&mut self, text: &str, options: TipOptions) {
        let TipOptions { place, anchor, style } = options;
        let owner = if anchor == 0 { self.id() } else { anchor };
        if text.is_empty() || !self.tip_is_due(owner) {
            return;
        }
        let t = self.theme;
        let base = Style {
            key: Str::from_static("tip"),
            role: Role::Tooltip,
            place,
            anchor: owner,
            self_align: Some(Align::Center),
            ghost: true,
            bg: t.text,
            fg: t.bg,
            radius: (t.radius - 2.0).max(0.0),
            pad_x: 8.0,
            pad_y: 5.0,
            offset: 6.0,
            max_w: TIP_WIDE,
            size: t.size * 0.92,
            motion: t.motion,
            enter: Look { opacity: 0.0, scale: 0.95, ..Look::DEFAULT },
            exit: Look { opacity: 0.0, ..Look::DEFAULT },
            ..Style::DEFAULT
        };
        let mut s = self.dress(base, style);
        // Nothing in it gets the pointer. Only now, so it isn't made paler.
        s.disabled = true;
        self.start_float(s, false);
        let id = self.id();
        self.text(text, Style::DEFAULT);
        self.shut();
        let n = self.find_node(owner);
        if n != NIL {
            let i = self.said_of(n);
            self.said[i].meaning.described_by = id;
        }
    }

    /// Whether the tooltip of `owner` is there now. Counts the time, and wakes the app when it's due.
    fn tip_is_due(&mut self, owner: u64) -> bool {
        self.input.read_hover = true;
        self.input.read_focus = true;
        let tip = &mut self.floats.tip;
        if tip.pass != self.frame {
            tip.pass = self.frame;
            std::mem::swap(&mut tip.before, &mut tip.over);
            tip.over.clear();
        }
        let n = self.find_node(owner);
        let s = self.input.signals.get(&owner).copied().unwrap_or_default();
        let by_key = self.focus == owner && self.focus_shown;
        let mut wanted = n != NIL && (s.hovered || by_key) && !is_disabled(self, n);
        if wanted {
            // The pointer counts more than the focus
            let depth = if s.hovered { self.depth_of(n) } else { 0 };
            self.floats.tip.over.push(TipOver { id: owner, depth });
            if !self.floats.tip.before.iter().any(|o| o.id == owner && o.depth == depth) {
                self.declare_again();
            }
            if self.floats.tip.before.iter().any(|o| o.depth > depth && o.id != owner) {
                wanted = false;
            }
        }
        let pressed = s.pressed || s.clicked || s.press_started;
        let left = self.floats.tip.wait_for(owner, wanted, by_key, pressed, self.now);
        if left > 0.0 && left < NEVER {
            self.wake_in(left);
        }
        left <= 0.0
    }

    /// How many nodes are around `n`, and one more.
    fn depth_of(&self, n: u32) -> u32 {
        let mut depth = 0;
        let mut at = n;
        while at != NIL {
            depth += 1;
            at = self.nodes[at as usize].parent;
        }
        depth
    }
}

impl TipTime {
    /// How long until the tooltip of `owner` is there, 0 when it is, and [`NEVER`] when nobody wants it.
    fn wait_for(&mut self, owner: u64, wanted: bool, by_key: bool, pressed: bool, now: f64) -> f64 {
        if !wanted {
            if self.owner == owner {
                if self.shown {
                    self.hidden_at = now;
                }
                self.owner = 0;
                self.shown = false;
            }
            return NEVER;
        }
        if self.owner != owner {
            self.at_once = by_key || (self.owner != 0 && self.shown) || now - self.hidden_at < TIP_AGAIN;
            self.owner = owner;
            self.since = now;
            self.shown = false;
            self.pressed = false;
        }
        if pressed {
            self.pressed = true;
        }
        let left = if self.at_once { 0.0 } else { (self.since + TIP_WAIT - now).max(0.0) };
        self.shown = !self.pressed && left <= 0.0;
        if self.pressed { NEVER } else { left }
    }
}

#[cfg(test)]
mod tests;
