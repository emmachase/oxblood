use std::thread::sleep;
use std::time::Duration;

use super::super::tests::{HiddenDesktop, drawing_objects, is_alone, send_to};
use super::super::{Options, seconds};
use super::*;

#[test]
fn the_icon_thats_scaled_down_least_is_taken_and_the_largest_when_all_are_too_small() {
    let icon = |w| Icon { w, h: w, rgba: Vec::new() };
    let icons = [32, 256, 16, 48].map(icon);
    for (size, w) in [(16, 16), (20, 32), (32, 32), (40, 48), (64, 256), (300, 256)] {
        assert_eq!(best_icon(&icons, size).unwrap().w, w);
    }
    assert_eq!(best_icon(&[icon(8)], 16).unwrap().w, 8);
}

#[test]
fn a_window_gets_its_icons_and_gives_them_back() {
    if !is_alone("win32::icon::tests::a_window_gets_its_icons_and_gives_them_back") {
        return;
    }
    let desktop = HiddenDesktop::new();
    let white = |w: u32| Icon { w, h: w, rgba: vec![255; (w * w * 4) as usize] };
    let icons = [white(16), white(64)];
    let mut before = 0;
    for round in 0..6 {
        let w = desktop.open(Options::default());
        let icon_of = |kind| send_to(&w, WM_GETICON, kind, 0);
        assert_eq!(icon_of(0), 0);
        w.icon(&icons);
        // Another one takes its place
        w.icon(&icons);
        let until = seconds() + 2.0;
        while icon_of(1) == 0 && seconds() < until {
            sleep(Duration::from_millis(5));
        }
        assert!(icon_of(0) != 0 && icon_of(1) != 0);
        // Pixels that don't fit the size are no icon
        w.icon(&[Icon { w: 16, h: 16, rgba: vec![1, 2, 3] }]);
        drop(w);
        // An icon is two bitmaps
        if round == 1 {
            before = drawing_objects();
        }
    }
    let after = drawing_objects();
    assert!(after <= before + 2, "{before} {after}");
}
