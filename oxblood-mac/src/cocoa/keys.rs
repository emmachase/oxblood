//! From the key codes of macOS to [`Key`].

use oxblood_core::{Key, Key::*, Mods};

const LETTERS: [Key; 26] = [A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z];
const DIGITS: [Key; 10] = [D0, D1, D2, D3, D4, D5, D6, D7, D8, D9];

/// Codes 0 to 126, where they are on a US keyboard. 10 is the key next to the left Shift of European ones.
#[rustfmt::skip]
const BY_CODE: [Key; 127] = [
    A, S, D, F, H, G, Z, X, C, V,
    Backslash, B, Q, W, E, R, Y, T, D1, D2,
    D3, D4, D6, D5, Equal, D9, D7, Minus, D8, D0,
    BracketRight, O, U, BracketLeft, I, P, Enter, L, J, Quote,
    K, Semicolon, Backslash, Comma, Slash, N, M, Period, Tab, Space,
    Backquote, Backspace, Unknown, Escape, Unknown, Unknown, Unknown, Unknown, Unknown, Unknown,
    Unknown, Unknown, Unknown, Unknown, Unknown, Period, Unknown, Unknown, Unknown, Equal,
    Unknown, Unknown, Unknown, Unknown, Unknown, Slash, Enter, Unknown, Minus, Unknown,
    Unknown, Equal, D0, D1, D2, D3, D4, D5, D6, D7,
    Unknown, D8, D9, Unknown, Unknown, Unknown, F5, F6, F7, F3,
    F8, F9, Unknown, F11, Unknown, Unknown, Unknown, Unknown, Unknown, F10,
    Menu, F12, Unknown, Unknown, Insert, Home, PageUp, Delete, F4, End,
    F2, PageDown, F1, Left, Right, Down, Up,
];

/// `plain` is what the key types without modifiers in the user's layout, 0 for nothing, and `code` where it is. Letters and
/// digits go by the layout, so Command Z is where the user's Z is. Punctuation does too when a US keyboard has it. Layouts
/// without Latin letters go by the place, so shortcuts work there as well.
pub fn key_of(plain: char, code: u16) -> Key {
    let by_code = || BY_CODE.get(usize::from(code)).copied().unwrap_or(Unknown);
    // Keys that do something, and those of the number pad
    if matches!(code, 36 | 48 | 49 | 51 | 53 | 65..127) {
        return by_code();
    }
    match plain {
        'a'..='z' => LETTERS[plain as usize - 'a' as usize],
        'A'..='Z' => LETTERS[plain as usize - 'A' as usize],
        '0'..='9' => DIGITS[plain as usize - '0' as usize],
        '-' => Minus,
        '=' => Equal,
        '[' => BracketLeft,
        ']' => BracketRight,
        '\\' => Backslash,
        ';' => Semicolon,
        '\'' => Quote,
        ',' => Comma,
        '.' => Period,
        '/' => Slash,
        '`' => Backquote,
        _ => by_code(),
    }
}

/// From `NSEvent.modifierFlags`: shift, control, option and command are its bits 17 to 20.
pub fn mods_of(flags: u64) -> Mods {
    let bit = |i: u32| flags >> i & 1 != 0;
    Mods { shift: bit(17), ctrl: bit(18), alt: bit(19), super_key: bit(20) }
}

/// Not the characters of keys like Enter, nor the private ones AppKit has for arrows and F keys.
fn is_text(c: char) -> bool {
    !matches!(c, '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{f700}'..='\u{f8ff}')
}

/// Typed text without what isn't text.
pub fn only_text(text: &str) -> String {
    text.chars().filter(|c| is_text(*c)).collect()
}

#[cfg(test)]
mod tests;
