use oxblood_core::{Event, Key, Mods, vec2};

use super::*;
use crate::{headless, window};

/// Presses these keys while a menu is open, and returns what it answered and how many frames it was there.
fn choose_with(keys: &[Key]) -> (Option<Answer>, usize) {
    let mut win = headless(window("", 300.0, 200.0));
    let items = ["&Copy", "", "Cut && go"].map(String::from);
    for i in 0..20_usize {
        if let Some(&key) = i.checked_sub(2).and_then(|i| keys.get(i)) {
            win.send(Event::KeyDown { key, mods: Mods::default(), repeat: false });
        }
        assert!(win.frame());
        if let Some(answer) = drawn_menu(&mut win.ui, &items, vec2(20.0, 20.0)) {
            return (Some(answer), i);
        }
    }
    (None, 20)
}

#[test]
fn a_drawn_menu_answers_with_the_place_of_its_item_lines_counted() {
    assert!(matches!(choose_with(&[Key::Down, Key::Enter]).0, Some(Answer::Item(0))));
    assert!(matches!(choose_with(&[Key::Down, Key::Down, Key::Enter]).0, Some(Answer::Item(2))));
}

#[test]
fn a_drawn_menu_stays_until_its_closed() {
    let (left, frames) = choose_with(&[Key::Down, Key::Down, Key::Escape]);
    assert!(matches!(left, Some(Answer::Cancelled)) && frames >= 4);
    assert!(choose_with(&[Key::Down]).0.is_none());
}

#[test]
fn the_mark_for_a_key_isnt_shown() {
    assert_eq!([item_label("&Copy"), item_label("Cut && go"), item_label("a")], ["Copy", "Cut & go", "a"]);
}
