use oxblood_core::Event;

use super::super::Options;
use super::super::tests::{HiddenDesktop, events_until};
use super::*;

fn answer_in(w: &Window) -> (String, Answer) {
    match events_until(w, |e| matches!(e, Event::Answer { .. })).pop() {
        Some(Event::Answer { key, answer }) => (key, answer),
        _ => unreachable!(),
    }
}

#[test]
fn what_another_instance_hands_over_is_an_answer() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    let text = wide(&joined("app", ["C:\\ä", "--new"]));
    assert!(send_text(w.handle(), HANDED, &text));
    let (key, answer) = answer_in(&w);
    assert_eq!(key, "app");
    assert!(matches!(answer, Answer::Paths(paths) if paths == ["C:\\ä", "--new"]));
    // Not one of ours
    assert!(!send_text(w.handle(), 5, &text));
}

#[test]
fn the_list_of_programs_that_start_at_login() {
    // SAFETY: the name and types are those of the headers
    #[link(name = "advapi32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn RegDeleteTreeW(root: isize, key: *const u16) -> i32;
    }
    // The real list stays alone
    let key = "Software\\oxblood-tests";
    assert!(!has_login(key, "app"));
    assert!(set_login(key, "app", true, "--hidden"));
    assert!(has_login(key, "app"));
    assert!(set_login(key, "app", false, "") && !has_login(key, "app"));
    assert!(set_login(key, "app", false, ""));
    // SAFETY: the name ends in a 0
    assert_eq!(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr()) }, 0);
}
