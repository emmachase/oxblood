//! Keys: who gets them, and shortcuts written as text.

use crate::*;

/// A key with modifiers, like `Ctrl+Shift+S`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shortcut {
    pub key: Key,
    pub mods: Mods,
}

impl Shortcut {
    pub fn new(key: Key) -> Self {
        Self { key, mods: Mods::DEFAULT }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct InputShortcut {
    pub(crate) node: u64,
    pub(crate) keys: Shortcut,
}

impl Ui {
    /// The user pressed this while the focus was in the open node, or anywhere if nothing nearer to the focus wants the
    /// same: `if ui.shortcut("Ctrl+S") { save(app); }`. `Ctrl` is Command on a Mac. While a text field has the focus,
    /// keys that edit text belong to it. Panics when the text isn't a shortcut, use [`Shortcut::parse`] for what
    /// users write.
    pub fn shortcut(&mut self, keys: &str) -> bool {
        let Some(keys) = Shortcut::parse(keys) else { panic!("{keys:?} isn't a shortcut") };
        self.shortcut_of(keys)
    }

    pub fn shortcut_of(&mut self, keys: Shortcut) -> bool {
        let id = self.id();
        self.input.shortcuts.push(InputShortcut { node: id, keys });
        self.used(self.input.fired.is_some_and(|f| f.node == id && f.keys == keys))
    }
}

impl Shortcut {
    /// Case doesn't matter. Modifiers are Ctrl, Shift, Alt and Super (also Win or Cmd), keys are written as they are on
    /// the keyboard or like in [`Key`].
    pub fn parse(text: &str) -> Option<Shortcut> {
        let mut mods = Mods::DEFAULT;
        let mut rest = text;
        // A plus at the start or the end is no separator
        while let Some(cut) = rest.bytes().skip(1).position(|b| b == b'+').map(|i| i + 1)
            && cut + 1 < rest.len()
        {
            let name = rest[..cut].trim();
            if eq_fold(name, "ctrl") {
                mods.ctrl = true;
            } else if eq_fold(name, "shift") {
                mods.shift = true;
            } else if eq_fold(name, "alt") {
                mods.alt = true;
            } else if ["super", "win", "cmd"].iter().any(|sup| eq_fold(name, sup)) {
                mods.super_key = true;
            } else {
                return None;
            }
            rest = &rest[cut + 1..];
        }
        let key = key_named(rest.trim());
        (key != Key::Unknown).then_some(Shortcut { key, mods })
    }

    /// As people write it, `Ctrl+Shift+S`. [`Shortcut::parse`] reads it.
    pub fn text(self) -> String {
        self.mods.text() + self.key.name()
    }
}

impl Mods {
    /// `Ctrl+Shift+`, with a plus after each, or nothing.
    pub fn text(self) -> String {
        let mut out = String::new();
        for (held, name) in
            [(self.ctrl, "Ctrl+"), (self.super_key, "Super+"), (self.alt, "Alt+"), (self.shift, "Shift+")]
        {
            if held {
                out.push_str(name);
            }
        }
        out
    }

    /// Whether `self` was held as a shortcut wants it.
    pub(crate) fn fit(self, want: Mods) -> bool {
        if self.shift != want.shift || self.alt != want.alt {
            return false;
        }
        if want.ctrl && !want.super_key {
            return self.ctrl != self.super_key;
        }
        self.ctrl == want.ctrl && self.super_key == want.super_key
    }

    pub(crate) fn is_plain(self) -> bool {
        !self.ctrl && !self.alt && !self.super_key
    }
}

impl Key {
    /// What's written on a key, `?` for an unknown one.
    pub fn name(self) -> &'static str {
        let place = |keys: &[Key]| keys.iter().position(|k| *k == self);
        if let Some(i) = place(&LETTER_KEYS) {
            return &"ABCDEFGHIJKLMNOPQRSTUVWXYZ"[i..i + 1];
        }
        if let Some(i) = place(&DIGIT_KEYS) {
            return &"0123456789"[i..i + 1];
        }
        if let Some(i) = place(&F_KEYS) {
            return ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"][i];
        }
        SIGN_KEYS.iter().chain(&KEY_NAMES).find(|(_, k)| *k == self).map_or("?", |(name, _)| name)
    }
}

#[rustfmt::skip]
pub(crate) const LETTER_KEYS: [Key; 26] = [
    Key::A, Key::B, Key::C, Key::D, Key::E, Key::F, Key::G, Key::H, Key::I, Key::J, Key::K, Key::L, Key::M,
    Key::N, Key::O, Key::P, Key::Q, Key::R, Key::S, Key::T, Key::U, Key::V, Key::W, Key::X, Key::Y, Key::Z,
];

pub(crate) const DIGIT_KEYS: [Key; 10] =
    [Key::D0, Key::D1, Key::D2, Key::D3, Key::D4, Key::D5, Key::D6, Key::D7, Key::D8, Key::D9];

pub(crate) const F_KEYS: [Key; 12] =
    [Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10, Key::F11, Key::F12];

const SIGN_KEYS: [(&str, Key); 11] = [
    ("-", Key::Minus),
    ("=", Key::Equal),
    ("[", Key::BracketLeft),
    ("]", Key::BracketRight),
    ("\\", Key::Backslash),
    (";", Key::Semicolon),
    ("\'", Key::Quote),
    (",", Key::Comma),
    (".", Key::Period),
    ("/", Key::Slash),
    ("`", Key::Backquote),
];

/// The first name of a key is the one that's shown
pub(crate) const KEY_NAMES: [(&str, Key); 21] = [
    ("Enter", Key::Enter),
    ("Escape", Key::Escape),
    ("Esc", Key::Escape),
    ("Tab", Key::Tab),
    ("Space", Key::Space),
    ("Backspace", Key::Backspace),
    ("Delete", Key::Delete),
    ("Del", Key::Delete),
    ("Insert", Key::Insert),
    ("Home", Key::Home),
    ("End", Key::End),
    ("PageUp", Key::PageUp),
    ("PageDown", Key::PageDown),
    ("Left", Key::Left),
    ("Right", Key::Right),
    ("Up", Key::Up),
    ("Down", Key::Down),
    ("Menu", Key::Menu),
    ("Minus", Key::Minus),
    ("Equal", Key::Equal),
    ("Comma", Key::Comma),
];

fn key_named(name: &str) -> Key {
    match *name.as_bytes() {
        [] => return Key::Unknown,
        [c @ b'a'..=b'z'] => return LETTER_KEYS[usize::from(c - b'a')],
        [c @ b'A'..=b'Z'] => return LETTER_KEYS[usize::from(c - b'A')],
        [c @ b'0'..=b'9'] => return DIGIT_KEYS[usize::from(c - b'0')],
        [_] => return SIGN_KEYS.iter().find(|(sign, _)| *sign == name).map_or(Key::Unknown, |(_, key)| *key),
        [b'f' | b'F', ..] => {
            if let Ok(n @ 1..=12) = name[1..].parse::<usize>() {
                return F_KEYS[n - 1];
            }
        }
        _ => {}
    }
    KEY_NAMES.iter().find(|(known, _)| eq_fold(known, name)).map_or(Key::Unknown, |(_, key)| *key)
}

/// Whether a key usually makes a letter, sign or space.
#[rustfmt::skip]
pub(crate) fn key_types(key: Key) -> bool {
    use Key::*;
    !matches!(
        key,
        F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12
            | Enter | Escape | Tab | Backspace | Delete | Insert | Home | End | PageUp | PageDown
            | Left | Right | Up | Down | Menu
    )
}

/// Whether a text field that has the focus needs this key itself.
pub(crate) fn edits_text(key: Key, mods: Mods, lines: bool) -> bool {
    use Key::*;
    if mods.is_plain() {
        return match key {
            Backspace | Delete | Left | Right | Home | End | Insert => true,
            Up | Down | Enter | PageUp | PageDown => lines,
            _ => key_types(key),
        };
    }
    if mods.alt {
        return false;
    }
    match key {
        A | C | X | V | Z | Y | Backspace | Delete | Left | Right | Home | End | Insert => true,
        Up | Down => lines,
        _ => false,
    }
}

/// A key goes to the first that wants it: something being carried or a popover (Escape), the text field with the
/// focus, shortcuts, moving the focus, pressing what has it, and then whoever has it can read it with [`Ui::key`].
pub(crate) fn key_down(ui: &mut Ui, key: Key, mods: Mods, repeat: bool) {
    let focus = ui.find_node(ui.focus);
    let asks = if focus == NIL { 0 } else { ui.nodes[focus as usize].asks };
    let leaves = key == Key::Tab && mods.is_plain();
    if !leaves && (asks & ASK_ALL_KEYS) != 0 {
        ui.input.keys.push(Event::KeyDown { key, mods, repeat });
        return;
    }
    let shortcut = shortcut_for(ui, key, mods, focus);
    if key == Key::Escape {
        if ui.input.carry.take().is_some() {
            return;
        }
        let popover = top_popover(ui, ASK_ESCAPE);
        if popover != NIL {
            let nearer = shortcut.is_some_and(|s| {
                let n = ui.find_node(s.node);
                is_inside(ui, focus, n) && is_inside(ui, n, popover)
            });
            if !nearer {
                ui.input.signal(ui.nodes[popover as usize].id, |s| s.escaped = true);
                return;
            }
        }
    }
    let edits = (asks & ASK_KEYS) != 0;
    let tabs = (asks & ASK_TABS) != 0 && leaves && !mods.shift;
    if edits && (tabs || edits_text(key, mods, (asks & ASK_LINES) != 0)) {
        ui.input.keys.push(Event::KeyDown { key, mods, repeat });
        return;
    }
    if !edits && copies_selection(ui, key, mods) {
        return;
    }
    if shortcut.is_some() {
        ui.input.fired = shortcut;
        return;
    }
    if leaves {
        focus_step(ui, mods.shift);
        return;
    }
    // Without a focus nobody reads it, but it may scroll
    if focus != NIL {
        if mods.is_plain() && !mods.shift && focus_in_group(ui, key) {
            return;
        }
        let presses = matches!(key, Key::Enter | Key::Space) && mods.is_plain();
        if !edits && presses && wants(&ui.nodes[focus as usize], ASK_PRESS) {
            // Holding the key down isn't pressing it again
            if !repeat && target_of(ui, focus, ASK_PRESS) == focus {
                ui.input.signal(ui.focus, |s| s.clicked = true);
            }
            return;
        }
    }
    ui.input.keys.push(Event::KeyDown { key, mods, repeat });
}

/// Of all nodes that want this shortcut the innermost around the focus, otherwise the topmost one.
pub(crate) fn shortcut_for(ui: &Ui, key: Key, mods: Mods, focus: u32) -> Option<InputShortcut> {
    if ui.input.shortcuts.is_empty() {
        return None;
    }
    let ranks = reachable_ranks(ui);
    let mut best = None;
    let mut best_node = NIL;
    let mut best_near = false;
    for &s in &ui.input.shortcuts {
        if s.keys.key != key || !mods.fit(s.keys.mods) {
            continue;
        }
        let n = ui.find_node(s.node);
        if n == NIL || ranks[n as usize] == NIL || is_disabled(ui, n) {
            continue;
        }
        let near = focus != NIL && is_inside(ui, focus, n);
        let better = if best_node == NIL {
            true
        } else if near != best_near {
            near
        } else if near {
            n > best_node
        } else {
            ranks[n as usize] > ranks[best_node as usize]
        };
        if better {
            best = Some(s);
            best_node = n;
            best_near = near;
        }
    }
    best
}

pub(crate) fn is_disabled(ui: &Ui, n: u32) -> bool {
    ui.outward(n).any(|(_, node)| node.style.disabled)
}
