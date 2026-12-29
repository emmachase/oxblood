//! A field to choose a shortcut by pressing it.

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct ShortcutOptions {
        /// Shows the name above the field
        pub titled: bool = false,
        /// Below the field. An error takes the helper's place and makes the field red, for shortcuts that are taken.
        pub helper: Str = Str::EMPTY,
        pub error: Str = Str::EMPTY,
        /// Seen while there's no shortcut, and while it waits for keys
        pub hint: Str = Str::from_static("None"),
        pub waiting: Str = Str::from_static("Press keys"),
        /// What the button that empties it is called
        pub clear: Str = Str::from_static("Clear"),
        pub style: Style = Style::DEFAULT,
    }
}

impl Ui {
    /// `if ui.shortcut_field("Save", &mut app.save_keys, ShortcutOptions::DEFAULT) { .. }` is `true` when the user chose
    /// another one or none. A click, Enter or Space makes it wait for keys, and the next one counts with its modifiers.
    /// Escape keeps what was, Backspace empties it, and Tab moves on. Use the value with [`Ui::shortcut_of`].
    pub fn shortcut_field(&mut self, name: &str, keys: &mut Option<Shortcut>, options: ShortcutOptions) -> bool {
        let o = options;
        let t = self.theme;
        let was = *keys;
        let invalid = !o.error.is_empty();
        let node = self.open_field(name, o.style, FieldFrame { titled: o.titled, error: invalid, area: false });
        let off = is_disabled(self, node);
        let Node { id, style, .. } = &mut self.nodes[node as usize];
        style.role = Role::Button;
        style.pressable = true;
        if !off {
            style.cursor = Cursor::Pointer;
        }
        let id = *id;
        let mut f = self.take_field(id);
        if !self.focused() || !self.active || off {
            f.listening = false;
        }
        if f.listening {
            for e in self.take_all_keys() {
                // A repeated one is held since it was pressed to start
                if let Event::KeyDown { key, mods, repeat: false } = e
                    && f.listening
                {
                    f.hear(keys, key, mods);
                }
            }
        }
        if self.clicked() {
            f.listening = !f.listening;
        }
        if f.listening {
            // From now on, before anybody else gets a key
            self.wants_input(ASK_ALL_KEYS);
            self.nodes[node as usize].style.border_color = t.ring;
        }
        let text: Str = if f.listening {
            let held = self.input.mods.text();
            if held.is_empty() { o.waiting } else { held.into() }
        } else {
            keys.map_or(o.hint, |k| k.text().into())
        };
        let fg = if f.listening || keys.is_none() { t.muted } else { t.text };
        self.text(&text, Style { w: Len::Fill, lines: 1, fg, ..Style::DEFAULT });
        if keys.is_some() && !f.listening && self.clear_button(&o.clear) {
            *keys = None;
        }
        let busy = f.listening;
        self.keep_field(f);
        self.shut();
        let below = self.field_below(&o.helper, &o.error, None, 0);
        let meaning = Meaning {
            value: text,
            busy,
            invalid,
            described_by: below,
            live: if busy { Live::Polite } else { Live::Off },
            ..Meaning::DEFAULT
        };
        self.said.push(Said { node, meaning });
        self.shut();
        *keys != was
    }
}

impl EditField {
    /// A key while it waits for one.
    fn hear(&mut self, keys: &mut Option<Shortcut>, key: Key, mods: Mods) {
        // Modifiers alone, and keys without a name
        if key == Key::Unknown {
            return;
        }
        self.listening = false;
        if mods.is_plain() && !mods.shift {
            if key == Key::Escape {
                return;
            }
            if key == Key::Backspace {
                *keys = None;
                return;
            }
        }
        *keys = Some(Shortcut { key, mods });
    }
}

#[cfg(test)]
mod tests;
