//! With [`MonoFonts`] at size 10, so every character is 6 wide and a line is 12 high.

use super::*;
use crate::test_support::*;

/// A bare line 60 wide at 10, 10 without padding.
fn test_line(ui: &mut Ui, text: &mut String) {
    let line = style().key("line").role(Role::TextField).focusable(true).place(Place::Absolute);
    ui.start(line.left(10.0).top(10.0).w(60.0).flow(Flow::Row));
    ui.edit_line(text, Editing::DEFAULT);
    ui.shut();
}

fn click(x: f32) -> Vec<Event> {
    click_on(vec2(x, 15.0))
}

/// Where the caret is after each batch.
fn carets(ui: &mut Ui, text: &mut String, batches: impl IntoIterator<Item = Vec<Event>>) -> Vec<f32> {
    let caret_after = |batch| {
        live_frame(ui, batch, 0.0, |ui| test_line(ui, text));
        test_caret_x(ui)
    };
    batches.into_iter().map(caret_after).collect()
}

#[test]
fn a_line_is_typed_into_and_its_caret_is_never_late() {
    let mut ui = mono_ui();
    let mut text = String::new();
    let batches = [
        vec![],
        click(15.0),
        vec![typed("a")],
        vec![typed("bc")],
        vec![plain_key(Key::Left)],
        vec![plain_key(Key::Backspace)],
    ];
    let xs = carets(&mut ui, &mut text, batches);
    assert_eq!(text, "ac");
    assert_eq!(ui.focus, top_id("line"));
    // The middle of the caret, which begins where the letter before it ends
    assert_eq!(xs, [-1.0, 10.75, 16.75, 28.75, 22.75, 16.75]);
    assert!(ui.input.ime.is_some());
}

#[test]
fn a_line_scrolls_sideways_to_the_caret() {
    let mut ui = mono_ui();
    let mut text = String::from("0123456789abcdef");
    let batches =
        [vec![], click(11.0), vec![plain_key(Key::End)], vec![plain_key(Key::Left)], vec![plain_key(Key::Home)]];
    let xs = carets(&mut ui, &mut text, batches);
    // 16 letters are 96 wide and the caret 1.5, in 60. Home shows it from the start.
    assert!((xs[2] - 69.25).abs() < 0.01);
    assert!((xs[3] - 63.25).abs() < 0.01);
    assert_eq!(xs[4], 10.75);
}

#[test]
fn a_line_thats_selected_past_its_edge_scrolls_on_and_the_wheel_goes_to_the_page() {
    let mut ui = mono_ui();
    let mut text = String::from("0123456789abcdefghijklmnopqrstuvwxyz");
    let mut frame = |ui: &mut Ui, events, now| live_frame(ui, events, now, |ui| test_line(ui, &mut text));
    frame(&mut ui, vec![], 0.0);
    frame(&mut ui, vec![wheel_at(20.0, 15.0, 50.0, false)], 0.1);
    let area = ui.nodes.iter().find(|n| n.style.scroll_x).expect("the line scrolls").kept as usize;
    assert_eq!(ui.kept[area].scroll_to.x, 0.0);
    frame(&mut ui, vec![press_at(11.0, 15.0, 1), Event::Move(vec2(90.0, 15.0))], 0.2);
    for i in 0..40 {
        frame(&mut ui, vec![], 0.3 + f64::from(i) * 0.05);
    }
    assert_eq!(ui.kept[area].scroll.x, ui.kept[area].scroll_max.x);
    assert!(ui.kept[area].scroll.x > 100.0);
    assert_eq!(ui.input.fields[0].editor.anchor, 0);
    assert_eq!(ui.input.fields[0].editor.caret, 36);
}
