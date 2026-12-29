use oxblood_core::{Answer, Key, MouseButton};

use super::super::desk::Tray;
use super::super::translate::wide;
use super::*;

/// Without a window: only what a message leads to.
fn test_pane() -> Pane {
    let shared = Shared::new(None).unwrap();
    Pane::new(Arc::new(shared), How::new(&Options::default()))
}

#[test]
fn events_carry_what_they_should() {
    let pane = test_pane();
    pane.on_down(1, 0x0006_0005);
    pane.on_down(1, 0x0006_0005);
    pane.on_key(true, 0x41, 0x401e_0000);
    pane.dpi.set(144);
    pane.say_size(600, 450);
    let events = pane.shared.take_events();
    let [Event::Down { clicks: 1, .. }, down, key, size] = &events[..] else { panic!("{events:?}") };
    assert!(matches!(down, Event::Down { at, button: MouseButton::Right, clicks: 2, .. } if *at == vec2(5.0, 6.0)));
    assert!(matches!(key, Event::KeyDown { key: Key::A, repeat: true, .. }));
    assert!(matches!(size, Event::Resize { w: 400.0, h: 300.0, scale: 1.5 }));
}

#[test]
fn a_click_on_the_tray_icon_is_its_first_item() {
    let pane = test_pane();
    let items = vec![wide("Open"), wide("Quit")];
    pane.tray.replace(Some(Rc::new(Tray { key: "tray".into(), tip: wide("A tip"), items, icon: None })));
    pane.has_tray.set(true);
    pane.on_tray(TrayNews::Mouse(0x202));
    let events = pane.shared.take_events();
    assert!(matches!(&events[..], [Event::Answer { key, answer: Answer::Item(0) }] if key == "tray"));
    // Moving over it is nothing
    pane.on_tray(TrayNews::Mouse(0x200));
    assert!(pane.shared.take_events().is_empty());
}

#[test]
fn windows_of_tests_never_take_the_focus() {
    // SW_SHOW, SW_MAXIMIZE, SW_RESTORE, SW_MINIMIZE and SW_HIDE
    assert_eq!([5, 3, 9, 6, 0].map(calm_way), [4, 4, 4, 7, 0]);
}
