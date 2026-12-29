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
    /// same: `if ui.shortcut("Ctrl+S") { save(mut app) }`. `Ctrl` is Command on a Mac. While a text field has the focus,
    /// keys that edit text belong to it. Text that isn't a shortcut ends the program, use [`Shortcut::parse`] for what
    /// users write.
    pub fn shortcut(&mut self, keys: &str) -> bool {
        todo!()
    }

    pub fn shortcut_of(&mut self, keys: Shortcut) -> bool {
        todo!()
    }
}

impl Shortcut {
    /// Case doesn't matter. Modifiers are Ctrl, Shift, Alt and Super (also Win or Cmd), keys are written as they are on
    /// the keyboard or like in [`Key`].
    pub fn parse(text: &str) -> Option<Shortcut> {
        todo!()
    }

    /// As people write it, `Ctrl+Shift+S`. [`Shortcut::parse`] reads it.
    pub fn text(self) -> String {
        todo!()
    }
}

impl Mods {
    /// `Ctrl+Shift+`, with a plus after each, or nothing.
    pub fn text(self) -> String {
        todo!()
    }
}

impl Key {
    /// What's written on a key, `?` for an unknown one.
    pub fn name(self) -> String {
        todo!()
    }
}

pub(crate) const LETTER_KEYS: [Key; 26] = [
    Key::A,
    Key::B,
    Key::C,
    Key::D,
    Key::E,
    Key::F,
    Key::G,
    Key::H,
    Key::I,
    Key::J,
    Key::K,
    Key::L,
    Key::M,
    Key::N,
    Key::O,
    Key::P,
    Key::Q,
    Key::R,
    Key::S,
    Key::T,
    Key::U,
    Key::V,
    Key::W,
    Key::X,
    Key::Y,
    Key::Z,
];

pub(crate) const DIGIT_KEYS: [Key; 10] =
    [Key::D0, Key::D1, Key::D2, Key::D3, Key::D4, Key::D5, Key::D6, Key::D7, Key::D8, Key::D9];

pub(crate) const F_KEYS: [Key; 12] =
    [Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10, Key::F11, Key::F12];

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

impl Mods {
    /// Whether `mods` were held as a shortcut wants it.
    pub(crate) fn fit(self, want: Mods) -> bool {
        todo!()
    }

    pub(crate) fn is_plain(self) -> bool {
        todo!()
    }
}

/// Whether a key usually makes a letter, sign or space.
pub(crate) fn key_types(key: Key) -> bool {
    todo!()
}

/// Whether a text field that has the focus needs this key itself.
pub(crate) fn edits_text(key: Key, mods: Mods, lines: bool) -> bool {
    todo!()
}

/// A key goes to the first that wants it: something being carried or a popover (Escape), the text field with the
/// focus, shortcuts, moving the focus, pressing what has it, and then whoever has it can read it with [`Ui::key`].
pub(crate) fn key_down(ui: &mut Ui, key: Key, mods: Mods, repeat: bool) {
    todo!()
}

/// Of all nodes that want this shortcut the innermost around the focus, otherwise the topmost one.
pub(crate) fn shortcut_for(ui: &Ui, key: Key, mods: Mods, focus: u32) -> Option<InputShortcut> {
    todo!()
}

pub(crate) fn is_disabled(ui: &Ui, n: u32) -> bool {
    todo!()
}
