//! Dragging a border, as far as it goes on a desktop that's never shown: an overlay has no picture to begin with there.

use super::super::Options;
use super::super::tests::{HiddenDesktop, send_to};
use super::*;

fn small() -> Options {
    Options { title: "t".into(), w: 200.0, h: 100.0, ..Options::default() }
}

#[test]
fn a_title_bars_icon_text_and_buttons_are_where_windows_puts_them() {
    // At 200 %, where they were compared with Windows' own picture pixel by pixel
    assert_eq!(title_columns(192, 11, 13, 8, 32, 44), [15, 47, 57, 281]);
}

#[test]
fn a_drag_without_an_overlay_doesnt_wait() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(small());
    assert_eq!(w.drag().phase, DragPhase::None);
    assert!(!w.take_drag());
    let mut at = Box32::default();
    GetWindowRect(w.handle(), &mut at);
    // The pointer on the left border, pressed there, and the first step
    send_to(&w, WM_NCMOUSEMOVE, 10, 0);
    let began = seconds();
    send_to(&w, WM_SIZING, 1, &raw mut at as isize);
    assert!(seconds() - began < 0.3);
    assert_eq!(w.drag().phase, DragPhase::Refused);
    // The app can still say something late
    w.answer_drag(true);
    assert_eq!(w.drag().phase, DragPhase::Refused);
    send_to(&w, WM_EXITSIZEMOVE, 0, 0);
    assert_eq!(w.drag().phase, DragPhase::None);
}

#[test]
fn letting_go_while_the_overlay_goes_up_ends_the_drag() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(small());
    // A click that's over before the app looked
    w.shared.lock().drag.phase = DragPhase::Asked;
    send_to(&w, WM_EXITSIZEMOVE, 0, 0);
    assert_eq!(w.drag().phase, DragPhase::None);
    assert!(!w.take_drag());
    // One that's over while the app puts the overlay up, which then works or doesn't
    for works in [true, false] {
        w.shared.lock().drag.phase = DragPhase::Asked;
        assert!(w.take_drag());
        send_to(&w, WM_EXITSIZEMOVE, 0, 0);
        assert_eq!(w.drag().phase, DragPhase::Taken);
        w.answer_drag(works);
        assert_eq!(w.drag().phase, if works { DragPhase::Over } else { DragPhase::None });
        if works {
            w.end_drag();
        }
        assert_eq!(w.drag().phase, DragPhase::None);
    }
}
