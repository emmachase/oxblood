//! From Linux's key codes and XKB's symbols to [`Key`].

use oxblood_core::Key::{self, *};

const LETTERS: [Key; 26] = [A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z];
const DIGITS: [Key; 10] = [D0, D1, D2, D3, D4, D5, D6, D7, D8, D9];
/// Codes 1 to 88, from Escape to F12, where they are on a US keyboard
#[rustfmt::skip]
pub(super) const BY_CODE: [Key; 89] = [
    Unknown, Escape, D1, D2, D3, D4, D5, D6, D7, D8, D9, D0, Minus, Equal, Backspace, Tab,
    Q, W, E, R, T, Y, U, I, O, P, BracketLeft, BracketRight, Enter, Unknown, A, S,
    D, F, G, H, J, K, L, Semicolon, Quote, Backquote, Unknown, Backslash, Z, X, C, V,
    B, N, M, Comma, Period, Slash, Unknown, Unknown, Unknown, Space, Unknown, F1, F2, F3, F4, F5,
    F6, F7, F8, F9, F10, Unknown, Unknown, D7, D8, D9, Minus, D4, D5, D6, Unknown, D1,
    D2, D3, D0, Period, Unknown, Unknown, Backslash, F11, F12,
];

/// `plain` is what the key types without modifiers in the user's layout, `now` with them, `code` where it is.
/// Letters and digits go by the layout, so Ctrl Z is where the user's Z is, like on Windows. Layouts without
/// Latin letters go by the place, so shortcuts work there too.
pub(super) fn key_of(plain: u32, now: u32, code: u32) -> Key {
    // XKB's symbols are the characters themselves in ASCII
    match u8::try_from(plain).unwrap_or(0) {
        c @ b'a'..=b'z' => return LETTERS[usize::from(c - b'a')],
        c @ b'0'..=b'9' => return DIGITS[usize::from(c - b'0')],
        b'-' => return Minus,
        b'=' => return Equal,
        b'[' => return BracketLeft,
        b']' => return BracketRight,
        b'\\' => return Backslash,
        b';' => return Semicolon,
        b'\'' => return Quote,
        b',' => return Comma,
        b'.' => return Period,
        b'/' => return Slash,
        b'`' => return Backquote,
        _ => {}
    }
    // Keys that do something, the number pad's without Num Lock among them
    match now {
        0xff08 => Backspace,
        0xff09 | 0xfe20 => Tab,
        0xff0d | 0xff8d => Enter,
        0xff1b => Escape,
        0xff50 | 0xff95 => Home,
        0xff51 | 0xff96 => Left,
        0xff52 | 0xff97 => Up,
        0xff53 | 0xff98 => Right,
        0xff54 | 0xff99 => Down,
        0xff55 | 0xff9a => PageUp,
        0xff56 | 0xff9b => PageDown,
        0xff57 | 0xff9c => End,
        0xff63 | 0xff9e => Insert,
        0xffff | 0xff9f => Delete,
        0xff67 => Menu,
        _ => BY_CODE.get(code as usize).copied().unwrap_or(Unknown),
    }
}

/// Whether what a key typed is text, not one of the control characters that Ctrl makes.
pub(super) fn is_typed(text: &str) -> bool {
    text.bytes().next().is_some_and(|b| b >= 0x20 && b != 0x7f)
}
