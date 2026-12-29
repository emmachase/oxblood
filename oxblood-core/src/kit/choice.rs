//! Radio buttons, switches and checkboxes with anything in them: a picture, a description, a whole card. The row is
//! pressed as a whole, and what's called first in it says what it is.
//! ```ignore
//! ui.choices("Plan", style().gap(8.0), |ui| {
//!     for p in &app.plans {
//!         ui.choice(style().key(&p.name).pad(12.0).radius(8.0).border(1.0), |ui| {
//!             if ui.choose(&mut app.plan, p.id) { .. }
//!             ui.choice_mark();
//!             ui.icon(p.icon, style());
//!             ui.col(style(), |ui| {
//!                 ui.text(&p.name, style());
//!                 ui.text(&p.detail, style().fg(ui.theme.muted));
//!             });
//!         });
//!     }
//! });
//! ```

use crate::*;

/// A row of [`Ui::choice`] while it's declared.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenChoice {
    pub(crate) node: u32,
    pub(crate) row: ChoiceRow,
    pub(crate) checked: Checked,
}

impl OpenChoice {
    pub(crate) fn new(node: u32, row: ChoiceRow) -> Self {
        Self { node, row, checked: Checked::None }
    }
}

/// A group of [`Ui::choices`] while it's declared, with its items in [`Rolls::choice_items`] from `first` on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenChoices {
    pub(crate) first: usize,
    /// One of them is the chosen one
    pub(crate) any: bool,
    /// The arrow key that was pressed on an item
    pub(crate) key: Option<Key>,
    pub(crate) from: u64,
}

impl OpenChoices {
    pub(crate) fn new(first: usize) -> Self {
        Self { first, any: false, key: None, from: 0 }
    }
}

defaults! {
    /// An arrow key goes to this one, which chooses itself when it's declared.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ChoiceNote {
        pub(crate) id: u64 = 0,
        pub(crate) frame: u64 = 0,
    }
}

impl Ui {
    /// One of several: what's inside with [`Ui::choose`] belongs together, wherever it is in there. Tab stops once, at the
    /// chosen one, and arrow keys, Home and End choose another. `flow` and the rest of the style lay them out.
    pub fn choices(&mut self, label: &str, style: Style, body: impl FnOnce(&mut Ui)) {
        let base = Style { key: label.into(), label: label.into(), role: Role::RadioGroup, ..Style::DEFAULT };
        let s = self.dress(base, style);
        self.start(s);
        let first = self.rolls.choice_items.len();
        self.rolls.choice_groups.push(OpenChoices::new(first));
        body(self);
        if let Some(g) = self.rolls.choice_groups.pop() {
            self.end_choices(g);
        }
        self.rolls.choice_items.truncate(first);
        self.shut();
    }

    /// A row that's pressed as a whole, with anything in it. Call one of these first in it: [`Ui::choose`] for one of several,
    /// [`Ui::flip`] for a switch, [`Ui::check`] for a checkbox. Its name is the text inside, or `label` when there is none.
    /// It has no look of its own but the ring around it when it has the focus.
    pub fn choice(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        self.start_any_choice(style);
        body(self);
        self.rolls.choices.pop();
        self.shut();
    }

    fn start_any_choice(&mut self, style: Style) {
        let t = self.theme;
        let size = self.text_size(style.size);
        let colors = t.colors(if style.tone == Tone::Plain { Tone::Accent } else { style.tone });
        let base = Style {
            flow: Flow::Row,
            align: Align::Center,
            gap: (size * 0.6).round(),
            radius: t.radius,
            focus: t.ring_look(),
            cursor: Cursor::Pointer,
            pressable: true,
            focusable: true,
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        let node = self.start(s);
        // The ring is around the row, so the mark needs none
        let row =
            ChoiceRow { hovered: self.hovered(), pressed: self.pressed(), colors, gap: 0.0, ring: Shadow::DEFAULT };
        self.rolls.choices.push(OpenChoice::new(node, row));
    }

    /// First in a [`Ui::choice`]: it stands for `value`, and pressing it makes `chosen` that. `true` when it changed.
    pub fn choose<T: Eq>(&mut self, chosen: &mut T, value: T) -> bool {
        let hit = self.choice_hit();
        let was_on = *chosen == value;
        let changed = hit && !was_on;
        if changed {
            *chosen = value;
        }
        self.join_choices(was_on || changed, changed);
        changed
    }

    /// The open one was pressed, or an arrow key went to it.
    fn choice_hit(&mut self) -> bool {
        let hit = self.clicked();
        let note = self.rolls.choice_note;
        if note.id != self.id() {
            return hit;
        }
        self.rolls.choice_note = ChoiceNote::DEFAULT;
        // One that wasn't declared again doesn't come back later
        hit || self.frame - note.frame <= 2
    }

    fn join_choices(&mut self, on: bool, changed: bool) {
        let id = self.id();
        if changed {
            self.set_focus(id);
            self.declare_again();
        }
        self.is_choice(Role::Radio, on);
        if self.rolls.choice_groups.is_empty() {
            return;
        }
        let n = self.here();
        self.rolls.choice_items.push(n);
        self.nodes[n as usize].style.focusable = on;
        let mut pressed = None;
        for key in [Key::Down, Key::Right, Key::Up, Key::Left, Key::Home, Key::End] {
            if self.key(key) {
                pressed = Some(key);
            }
        }
        if let Some(g) = self.rolls.choice_groups.last_mut() {
            g.any |= on;
            if pressed.is_some() {
                g.key = pressed;
                g.from = id;
            }
        }
    }

    /// First in a [`Ui::choice`]: it's a switch, which takes effect at once. `true` when it changed.
    pub fn flip(&mut self, on: &mut bool) -> bool {
        self.turn(Role::Switch, on)
    }

    /// First in a [`Ui::choice`]: it's a checkbox. `true` when it changed.
    pub fn check(&mut self, on: &mut bool) -> bool {
        self.turn(Role::Checkbox, on)
    }

    fn turn(&mut self, role: Role, on: &mut bool) -> bool {
        let hit = self.clicked();
        *on ^= hit;
        self.is_choice(role, *on);
        hit
    }

    fn is_choice(&mut self, role: Role, on: bool) {
        let n = self.here();
        let checked = on_or_off(on);
        self.nodes[n as usize].style.role = role;
        self.describe(Meaning { checked, ..Meaning::DEFAULT });
        if let Some(c) = self.rolls.choices.last_mut()
            && c.node == n
        {
            c.checked = checked;
        }
    }

    /// The circle, box or switch of the [`Ui::choice`] around it, anywhere in there. Leave it out if the row shows by itself
    /// what's chosen.
    pub fn choice_mark(&mut self) {
        let Some(&open) = self.rolls.choices.last() else { return };
        let on = open.checked == Checked::On;
        let size = self.text_size(UNSET);
        match self.nodes[open.node as usize].style.role {
            Role::Switch => self.switch_track(size, open.row, on),
            Role::Checkbox => self.check_box(size, open.row, open.checked),
            _ => self.radio_box(size, open.row, on),
        }
    }

    /// All items are there, so it's known which one an arrow key goes to and which one Tab stops at.
    fn end_choices(&mut self, g: OpenChoices) {
        let end = self.rolls.choice_items.len();
        // Those that can be chosen move to the front of the group's part, the list is cut back after this anyway
        let mut can_end = g.first;
        for i in g.first..end {
            let n = self.rolls.choice_items[i];
            for said in self.said.iter_mut().filter(|said| said.node == n) {
                said.meaning.pos = (i - g.first) as u32 + 1;
                said.meaning.count = (end - g.first) as u32;
            }
            if !is_disabled(self, n) {
                self.rolls.choice_items[can_end] = n;
                can_end += 1;
            }
        }
        let can = &self.rolls.choice_items[g.first..can_end];
        if can.is_empty() {
            return;
        }
        if !g.any {
            self.nodes[can[0] as usize].style.focusable = true;
        }
        let Some(key) = g.key else { return };
        let Some(at) = can.iter().position(|&n| self.nodes[n as usize].id == g.from) else { return };
        let to = match key {
            Key::Down | Key::Right => (at + 1) % can.len(),
            Key::Up | Key::Left => (at + can.len() - 1) % can.len(),
            Key::Home => 0,
            _ => can.len() - 1,
        };
        if to == at {
            return;
        }
        self.rolls.choice_note = ChoiceNote { id: self.nodes[can[to] as usize].id, frame: self.frame };
        self.declare_again();
    }
}

#[cfg(test)]
mod tests;
