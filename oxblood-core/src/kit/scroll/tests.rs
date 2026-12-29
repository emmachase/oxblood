use crate::{test_support::*, *};

/// 1000 points in an area of 200 by 100 at the top left.
fn kit_long(ui: &mut Ui) {
    kit_high(ui, 1000.0);
}

fn kit_high(ui: &mut Ui, h: f32) {
    ui.scroll(style().key("long").w(200.0).h(100.0), |ui| ui.block(style().h(h)));
}

fn kit_scrolled(ui: &Ui) -> Scrolled {
    ui.scroll_now(id_of(top_id("long"), AREA_KEY.as_bytes()))
}

#[test]
fn a_scroll_area_has_a_bar_only_when_theres_more_than_fits() {
    let ui = &mut kit_ui(400.0, 300.0);
    kit_frame(ui, vec![], 0.0, kit_long);
    // Window, box, track, thumb, area, block
    assert_eq!(ui.nodes.len(), 6);
    // A tenth of 100, but not smaller than 24
    assert!(ui.nodes[3].rect.h == 24.0 && ui.nodes[3].rect.y == 0.0);
    assert!(ui.nodes[4].rect.w == 200.0 && ui.nodes[4].rect.h == 100.0);
    kit_frame(ui, vec![], 0.1, |ui| kit_high(ui, 90.0));
    assert_eq!(ui.nodes.len(), 4);
}

#[test]
fn dragging_the_thumb_scrolls_and_it_follows_the_wheel() {
    let ui = &mut kit_ui(400.0, 300.0);
    kit_frame(ui, vec![], 0.0, kit_long);
    kit_frame(ui, vec![kit_press(195.0, 10.0, Mods::DEFAULT)], 0.1, kit_long);
    // Half of the 76 points it can go
    kit_frame(ui, vec![Event::Move(vec2(150.0, 48.0))], 0.2, kit_long);
    assert!((kit_scrolled(ui).at.y - 450.0).abs() < 0.01);
    assert!((ui.nodes[3].rect.y - 38.0).abs() < 0.01);
    let events = vec![Event::Move(vec2(150.0, 500.0)), kit_let_go(150.0, 500.0, Mods::DEFAULT)];
    kit_frame(ui, events, 0.3, kit_long);
    assert_eq!(kit_scrolled(ui).at.y, 900.0);
    kit_frame(ui, vec![wheel_at(50.0, 50.0, -450.0, true)], 0.4, kit_long);
    assert!(kit_scrolled(ui).at.y == 450.0 && (ui.nodes[3].rect.y - 38.0).abs() < 0.01);
}

#[test]
fn pressing_the_track_goes_on_by_pages_until_the_pointer_is_reached() {
    let ui = &mut kit_ui(400.0, 300.0);
    kit_frame(ui, vec![], 0.0, kit_long);
    kit_frame(ui, vec![kit_press(195.0, 60.0, Mods::DEFAULT)], 1.0, kit_long);
    assert!(kit_scrolled(ui).to.y == 90.0 && ui.wake_at < 1.5);
    let mut now = 1.0;
    for _ in 0..60 {
        now += 0.1;
        kit_frame(ui, vec![], now, kit_long);
    }
    // The thumb is 24 long, so it holds 60 from 36 on, which is 426
    assert_eq!(kit_scrolled(ui).at.y, 450.0);
    kit_frame(ui, vec![kit_let_go(195.0, 60.0, Mods::DEFAULT)], now, kit_long);
    kit_frame(ui, vec![kit_press(195.0, 88.0, WITH_SHIFT)], now + 0.1, kit_long);
    assert_eq!(kit_scrolled(ui).at.y, 900.0);
}

#[test]
fn keys_nobody_takes_scroll() {
    let ui = &mut kit_ui(400.0, 300.0);
    kit_frame(ui, vec![], 0.0, kit_long);
    let steps = [
        (Key::PageDown, 90.0),
        (Key::Down, 130.0),
        (Key::Up, 90.0),
        (Key::End, 900.0),
        (Key::PageUp, 810.0),
        (Key::Home, 0.0),
    ];
    for (key, at) in steps {
        kit_frame(ui, vec![type_key(key, Mods::DEFAULT)], ui.now + 0.1, kit_long);
        kit_frame(ui, vec![], ui.now + 0.1, kit_long);
        assert_eq!(kit_scrolled(ui).at.y, at, "{key:?}");
    }
}

#[test]
fn the_bar_grows_when_the_pointer_is_near() {
    let ui = &mut kit_ui(400.0, 300.0);
    kit_frame(ui, vec![], 0.0, kit_long);
    assert_eq!(ui.nodes[3].rect.w, 4.0);
    kit_frame(ui, vec![Event::Move(vec2(195.0, 80.0))], 0.1, kit_long);
    assert_eq!(ui.nodes[3].rect.w, 8.0);
}
