use super::*;

#[test]
fn letters_go_by_the_layout_and_other_keys_by_their_place() {
    // On a German keyboard the key with code 6, Z on a US one, types y.
    assert_eq!(key_of('y', 6), Y);
    assert_eq!(key_of('z', 16), Z);
    assert_eq!(key_of('Q', 12), Q);
    // French keyboards have a on the place of Q, and & on that of 1.
    assert_eq!(key_of('a', 12), A);
    assert_eq!(key_of('&', 18), D1);
    assert_eq!(key_of('1', 18), D1);
    // Russian: no Latin letters, so it's the place
    assert_eq!(key_of('\u{44f}', 6), Z);
    assert_eq!(key_of('\u{444}', 0), A);
    assert_eq!(key_of(';', 41), Semicolon);
    assert_eq!(key_of('\u{f6}', 41), Semicolon);
}

#[test]
fn keys_that_type_nothing_have_their_codes() {
    // Return makes a character 13, Backspace 127, and arrows ones from 0xf700 on.
    for (plain, code, key) in [
        ('\r', 36, Enter),
        ('\x03', 76, Enter),
        ('\x7f', 51, Backspace),
        ('\u{f728}', 117, Delete),
        ('\t', 48, Tab),
        (' ', 49, Space),
        ('\x1b', 53, Escape),
        ('\u{f702}', 123, Left),
        ('\u{f703}', 124, Right),
        ('\u{f701}', 125, Down),
        ('\u{f700}', 126, Up),
        ('\u{f729}', 115, Home),
        ('\u{f72b}', 119, End),
        ('\u{f72c}', 116, PageUp),
        ('\u{f72d}', 121, PageDown),
        ('\u{f704}', 122, F1),
        ('\u{f705}', 120, F2),
        ('\u{f706}', 99, F3),
        ('\u{f707}', 118, F4),
        ('\u{f708}', 96, F5),
        ('\u{f709}', 97, F6),
        ('\u{f70a}', 98, F7),
        ('\u{f70b}', 100, F8),
        ('\u{f70c}', 101, F9),
        ('\u{f70d}', 109, F10),
        ('\u{f70e}', 103, F11),
        ('\u{f70f}', 111, F12),
        ('\0', 110, Menu),
        ('\u{a7}', 10, Backslash),
        ('5', 87, D5),
        ('9', 92, D9),
        ('\0', 200, Unknown),
        ('\0', 55, Unknown),
    ] {
        assert_eq!(key_of(plain, code), key, "{code}");
    }
}

#[test]
fn modifiers_are_bits_of_appkits_flags() {
    let none = Mods::DEFAULT;
    assert_eq!(mods_of(0), none);
    // Shift, Control, Option and Command, and Caps Lock and which side they're on, which don't count
    assert_eq!(mods_of(0x20000), Mods { shift: true, ..none });
    assert_eq!(mods_of(0x40000), Mods { ctrl: true, ..none });
    assert_eq!(mods_of(0x80000), Mods { alt: true, ..none });
    assert_eq!(mods_of(0x100108), Mods { super_key: true, ..none });
    assert_eq!(mods_of(0x10000), none);
    assert_eq!(mods_of(0x120000), Mods { shift: true, super_key: true, ..none });
}

#[test]
fn text_leaves_out_what_keys_do() {
    assert_eq!(only_text("a\r\u{f700}\u{7f}\u{e9}\u{1f600}\u{1b}"), "a\u{e9}\u{1f600}");
    assert_eq!(only_text("\r"), "");
}
