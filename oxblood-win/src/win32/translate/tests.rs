use oxblood_core::rect;

use super::super::shared::{Part, area};
use super::super::sys::{HTCAPTION, HTMAXBUTTON};
use super::*;

#[test]
fn a_wheel_notch_is_100_points_and_a_touchpads_small_turns_keep_their_fractions() {
    assert_eq!(wheel_points(120, 3, 800.0).round(), 100.0);
    assert_eq!(wheel_points(-240, 3, 800.0).round(), -200.0);
    assert_eq!((wheel_points(30, 3, 800.0) * 100.0).round(), 2500.0);
    assert_eq!((wheel_points(1, 3, 800.0) * 1000.0).round(), 833.0);
    // One page a notch
    assert_eq!(wheel_points(120, PAGE_LINES, 800.0).round(), 720.0);
}

#[test]
fn pixels_and_points() {
    assert_eq!(points(150, 144), 100.0);
    assert_eq!(points(-3, 192), -1.5);
    assert_eq!(pixels(100.0, 144), 150);
    assert_eq!(pixels(33.3, 120), 42);
}

#[test]
fn positions_from_both_halves_of_an_lparam_keep_their_sign() {
    // Left of and above the main monitor
    assert_eq!(point_of(0xfff6_ffec), Point32 { x: -20, y: -10 });
    assert_eq!(point_of(0x0010_0020), Point32 { x: 32, y: 16 });
}

#[test]
fn letters_go_by_the_layout_punctuation_by_place() {
    // Z on a German keyboard is where Y is on a US one
    assert_eq!(key_of(0x5a, 0x15), Key::Z);
    assert_eq!((key_of(0x31, 0x02), key_of(0x69, 0x49)), (Key::D1, Key::D9));
    assert_eq!(key_of(0x7b, 0x58), Key::F12);
    assert_eq!((key_of(0x0d, 0x1c), key_of(0x25, 0x4b)), (Key::Enter, Key::Left));
    // Two layouts, one place, different numbers from Windows
    assert_eq!((key_of(0xba, 0x27), key_of(0xc0, 0x27)), (Key::Semicolon, Key::Semicolon));
    // The German plus is where a US keyboard has ]
    assert_eq!(key_of(0xbb, 0x1b), Key::Equal);
    assert_eq!(key_of(0x10, 0x2a), Key::Unknown);
}

#[test]
fn altgr_is_neither_ctrl_nor_alt() {
    assert_eq!(mod_bits(false, true, false, false, true, false), 0);
    assert_eq!(mod_bits(true, true, false, false, false, false), 3);
    assert_eq!(mod_bits(false, false, false, false, true, false), 4);
    assert_eq!(mod_bits(false, false, true, true, false, true), 14);
    assert_eq!(mods_of(14), Mods { ctrl: true, alt: true, super_key: true, ..Mods::DEFAULT });
}

#[test]
fn two_halves_make_one_character() {
    let mut high = 0;
    assert_eq!(next_char(&mut high, 0x61), 0x61);
    assert_eq!(next_char(&mut high, 0xd83d), 0);
    assert_eq!(next_char(&mut high, 0xde00), 0x1f600);
    assert_eq!(high, 0);
    // A second half alone
    assert_eq!(next_char(&mut high, 0xde00), 0xfffd);
    // A first half that never got its second
    assert_eq!(next_char(&mut high, 0xd83d), 0);
    assert_eq!(next_char(&mut high, 0x62), 0x62);
    assert_eq!((char_text(0x1f600), char_text(0xe9)), ("😀".into(), "é".into()));
    assert_eq!(char_text(0xd83d), "\u{fffd}");
}

#[test]
fn enter_ctrl_c_and_ctrl_backspace_are_no_text() {
    assert!(![13, 3, 0x7f, 0].into_iter().any(is_text));
    assert!([0x20, 0xe4, 0x1f600].into_iter().all(is_text));
}

#[test]
fn clicks_count_up_close_together_in_place_and_time() {
    let mut last = Clicks::default();
    let mut press = |button, x, time| count_click(&mut last, Clicks { button, x, y: 10, time, count: 0 }, 500, 4);
    assert_eq!(press(0, 10, 1000), 1);
    assert_eq!(press(0, 13, 1400), 2);
    assert_eq!(press(0, 13, 1900), 3);
    assert_eq!(press(0, 13, 2401), 1);
    assert_eq!(press(0, 30, 2500), 1);
    assert_eq!(press(1, 30, 2500), 1);
}

#[test]
fn clicks_survive_the_clock_starting_over() {
    let mut last = Clicks::default();
    assert_eq!(count_click(&mut last, Clicks { time: 0xffff_fff0, ..Clicks::default() }, 500, 4), 1);
    assert_eq!(count_click(&mut last, Clicks { time: 20, ..Clicks::default() }, 500, 4), 2);
}

#[test]
fn the_caret_of_a_composition_counts_bytes() {
    // a, ä, and a pair: 1, 2 and 4 bytes
    let units = [0x61, 0xe4, 0xd83d, 0xde00];
    assert_eq!([0, 2, 4, 99].map(|caret| caret_bytes(&units, caret)), [0, 3, 7, 7]);
    assert_eq!(narrow(&units), "aä😀");
}

#[test]
fn lines_end_in_two_characters_on_the_clipboard_only() {
    assert_eq!(clipboard_text("a\nb\r\nc"), "a\r\nb\r\nc");
    let units: Vec<u16> = "a\r\nb\rc".encode_utf16().collect();
    assert_eq!(from_clipboard(&units), "a\nb\nc");
}

#[test]
fn dropped_paths_come_apart() {
    let units: Vec<u16> = "a.b\0ä\0".encode_utf16().collect();
    assert_eq!(split_paths(&units), ["a.b", "ä"]);
}

#[test]
fn the_parts_of_an_own_title_bar() {
    let areas = [
        area(Part::Bar, rect(0.0, 0.0, 400.0, 32.0)),
        area(Part::Maximize, rect(300.0, 0.0, 50.0, 32.0)),
        area(Part::Inside, rect(20.0, 4.0, 60.0, 24.0)),
    ];
    let hit = |x, y, edge| hit_area(&areas, x, y, 400.0, edge);
    assert_eq!(hit(200.0, 20.0, 8.0), HTCAPTION);
    assert_eq!(hit(320.0, 20.0, 8.0), HTMAXBUTTON);
    assert_eq!(hit(40.0, 20.0, 8.0), HTCLIENT);
    assert_eq!(hit(200.0, 100.0, 8.0), HTCLIENT);
    // The top edge resizes, unless there is none because it's maximized
    assert_eq!(hit(200.0, 3.0, 8.0), HTTOP);
    assert_eq!(hit(3.0, 3.0, 8.0), HTTOPLEFT);
    assert_eq!(hit(398.0, 3.0, 8.0), HTTOPRIGHT);
    assert_eq!(hit(320.0, 3.0, 0.0), HTMAXBUTTON);
}

#[test]
fn a_window_moves_onto_the_screen_thats_left_and_shrinks_when_it_has_to() {
    let boxed = |l, t, r, b| Box32 { l, t, r, b };
    let room = boxed(0, 0, 1920, 1040);
    assert_eq!(fit_into(boxed(100, 50, 900, 650), room), boxed(100, 50, 900, 650));
    assert_eq!(fit_into(boxed(1800, -300, 2600, 300), room), boxed(1120, 0, 1920, 600));
    assert_eq!(fit_into(boxed(-5000, 900, -2000, 3000), room), room);
}

#[test]
fn answers_have_their_key_first() {
    let handed = |text: &str| match handed_event(&text.encode_utf16().collect::<Vec<_>>()) {
        Event::Answer { key, answer: Answer::Paths(paths) } => (key, paths),
        other => panic!("{other:?}"),
    };
    assert_eq!(handed("k\0a\0b c\0"), ("k".into(), vec!["a".into(), "b c".into()]));
    assert_eq!(handed("k\0"), ("k".into(), vec![]));
    assert_eq!(handed("k"), ("k".into(), vec![]));
}

#[test]
fn two_notches_zoom_as_far_as_one_of_two() {
    let twice = pinch_scale(120) * pinch_scale(120);
    assert!((twice - pinch_scale(240)).abs() < 0.0001);
    assert!((pinch_scale(-120) * 1.1 - 1.0).abs() < 0.0001);
}
