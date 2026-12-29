use std::rc::Rc;

use crate::{test_support::*, *};

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

const WHOLE: Range = Range { from: 0.0, to: 100.0, step: UNSET };

const FIVES: Range = Range { step: 5.0, ..WHOLE };

/// A slider in a row of 216 points: the thumb is 16, so it goes along 200 of them.
fn slider_view(ui: &mut Ui, v: &mut f32, r: Range, changes: &mut u32) {
    ui.row(style().w(216.0), |ui| *changes += u32::from(ui.slider("Volume", v, r, style())));
}

#[test]
fn a_slider_goes_to_where_its_pressed_and_follows_the_pointer() {
    let mut ui = mono();
    let mut v = 50.0;
    let mut changes = 0;
    kit_run(&mut ui, Vec::new(), |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    assert_eq!(kit_sem(&ui, Role::Slider, "Volume", 0).bounds, rect(0.0, 0.0, 216.0, 32.0));
    kit_run(&mut ui, vec![press_at(58.0, 3.0, 1)], |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    assert!(v == 25.0 && changes == 1);
    kit_run(&mut ui, vec![Event::Move(vec2(158.0, 90.0))], |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    assert!(v == 75.0 && changes == 2);
    kit_run(&mut ui, vec![Event::Move(vec2(900.0, 3.0))], |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    kit_run(&mut ui, vec![release_at(900.0, 3.0)], |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    assert!(v == 100.0 && changes == 3);
    kit_run(&mut ui, vec![Event::Move(vec2(10.0, 3.0))], |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    assert!(v == 100.0 && changes == 3 && kit_sem(&ui, Role::Slider, "Volume", 0).focused);
}

#[test]
fn taking_the_thumb_off_its_middle_doesnt_move_it() {
    let mut ui = mono();
    let mut v = 50.0;
    let mut changes = 0;
    kit_run(&mut ui, Vec::new(), |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    kit_run(&mut ui, vec![press_at(113.0, 16.0, 1)], |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    assert!(v == 50.0 && changes == 0);
    kit_run(&mut ui, vec![Event::Move(vec2(133.0, 16.0))], |ui| slider_view(ui, &mut v, WHOLE, &mut changes));
    assert!(near(v, 60.0, 0.001) && changes == 1);
}

#[test]
fn a_slider_takes_keys_and_snaps_to_steps() {
    let mut ui = mono();
    let mut v = 50.0;
    let mut changes = 0;
    let mut seen = String::new();
    let keys = [
        Key::Tab,
        Key::Right,
        Key::Up,
        Key::Left,
        Key::Down,
        Key::PageDown,
        Key::Home,
        Key::Left,
        Key::End,
        Key::PageUp,
    ];
    for key in keys {
        kit_key(&mut ui, key, |ui| slider_view(ui, &mut v, FIVES, &mut changes));
        seen += &format!("{} ", FIVES.text(v));
    }
    assert_eq!(seen, "50 55 60 55 50 0 0 0 100 100 ");
    assert_eq!(changes, 6);
    let at = press_at(8.0 + 2.0 * 33.0, 16.0, 1);
    kit_run(&mut ui, vec![at], |ui| slider_view(ui, &mut v, FIVES, &mut changes));
    assert_eq!(v, 35.0);
    let said = kit_said(&ui, Role::Slider, "Volume", 0);
    assert!(said.now == 35.0 && said.min == 0.0 && said.max == 100.0 && said.step == 5.0 && said.value == "35");
}

#[test]
fn the_wheel_only_moves_a_slider_that_has_the_focus() {
    let mut ui = mono();
    let mut v = 50.0;
    let wheel = || vec![wheel_at(50.0, 16.0, 50.0, false)];
    kit_run(&mut ui, Vec::new(), |ui| slider_view(ui, &mut v, FIVES, &mut 0));
    kit_run(&mut ui, wheel(), |ui| slider_view(ui, &mut v, FIVES, &mut 0));
    assert_eq!(v, 50.0);
    kit_key(&mut ui, Key::Tab, |ui| slider_view(ui, &mut v, FIVES, &mut 0));
    kit_run(&mut ui, wheel(), |ui| slider_view(ui, &mut v, FIVES, &mut 0));
    assert_eq!(v, 45.0);
}

#[test]
fn a_disabled_slider_stays() {
    let mut ui = mono();
    let mut v = 50.0;
    for _ in 0..2 {
        kit_click(&mut ui, vec2(20.0, 16.0), |ui| {
            ui.row(style().w(216.0), |ui| {
                ui.slider("Volume", &mut v, WHOLE, style().disabled(true));
            });
        });
    }
    assert!(v == 50.0 && kit_look(&ui, &kit_sem(&ui, Role::Slider, "Volume", 0)).opacity == OFF);
}

#[test]
fn a_slider_that_goes_up_has_its_start_below() {
    let mut ui = mono();
    let mut v = 0.0;
    for events in [Vec::new(), vec![press_at(10.0, 58.0, 1)]] {
        kit_run(&mut ui, events, |ui| {
            ui.col(style().h(216.0).align(Align::Start), |ui| {
                ui.slider_up("Bass", &mut v, range(0.0, 10.0, Steps::DEFAULT), style());
            });
        });
    }
    assert_eq!(v, 7.5);
}

/// Two thumbs of 16 and 200 points for the values.
fn price_view(ui: &mut Ui, a: &mut f32, b: &mut f32, r: Range) {
    ui.row(style().w(232.0), |ui| {
        ui.range_slider("Price", a, b, r, style());
    });
}

#[test]
fn a_range_has_two_thumbs_that_stay_in_order() {
    let mut ui = mono();
    let (mut a, mut b) = (20.0, 80.0);
    kit_run(&mut ui, Vec::new(), |ui| price_view(ui, &mut a, &mut b, WHOLE));
    assert_eq!(kit_sem(&ui, Role::Slider, "Price", 0).bounds.x, 40.0);
    assert_eq!(kit_sem(&ui, Role::Slider, "Price", 1).bounds.x, 176.0);
    // Nearer to the second one
    let at = press_at(16.0 + 8.0 + 120.0, 16.0, 1);
    kit_run(&mut ui, vec![at], |ui| price_view(ui, &mut a, &mut b, WHOLE));
    assert!(a == 20.0 && near(b, 60.0, 0.001) && kit_sem(&ui, Role::Slider, "Price", 1).focused);
    // Not past the first
    kit_run(&mut ui, vec![Event::Move(vec2(5.0, 16.0))], |ui| price_view(ui, &mut a, &mut b, WHOLE));
    kit_run(&mut ui, vec![release_at(5.0, 16.0)], |ui| price_view(ui, &mut a, &mut b, WHOLE));
    assert!(a == 20.0 && b == 20.0);
    kit_key(&mut ui, Key::End, |ui| price_view(ui, &mut a, &mut b, WHOLE));
    assert_eq!(b, 100.0);
    kit_run(&mut ui, vec![type_key(Key::Tab, WITH_SHIFT)], |ui| price_view(ui, &mut a, &mut b, WHOLE));
    kit_key(&mut ui, Key::Right, |ui| price_view(ui, &mut a, &mut b, WHOLE));
    assert!(a == 21.0 && b == 100.0);
}

fn stepper_view(ui: &mut Ui, v: &mut f32) {
    ui.row(style(), |ui| {
        ui.stepper("Copies", v, range(1.0, 61.0, Steps::DEFAULT.step(1.0)), style());
    });
}

#[test]
fn a_stepper_steps_is_dragged_and_repeats_while_its_held() {
    let mut ui = mono();
    let mut v = 5.0;
    kit_run(&mut ui, Vec::new(), |ui| stepper_view(ui, &mut v));
    let s = kit_sem(&ui, Role::Slider, "Copies", 0);
    let more = kit_sem(&ui, Role::Button, "+", 0).bounds.center();
    kit_click(&mut ui, more, |ui| stepper_view(ui, &mut v));
    assert!(v == 6.0 && kit_sem(&ui, Role::Slider, "Copies", 0).focused);
    let less = kit_sem(&ui, Role::Button, "-", 0).bounds.center();
    kit_click(&mut ui, less, |ui| stepper_view(ui, &mut v));
    kit_key(&mut ui, Key::Up, |ui| stepper_view(ui, &mut v));
    assert_eq!(v, 6.0);
    // A point is a fifth of a step
    let mid = s.bounds.center();
    kit_run(&mut ui, vec![press_at(mid.x, mid.y, 1)], |ui| stepper_view(ui, &mut v));
    kit_run(&mut ui, vec![Event::Move(vec2(mid.x + 22.0, mid.y))], |ui| stepper_view(ui, &mut v));
    assert_eq!(v, 10.0);
    kit_run(&mut ui, vec![Event::Move(vec2(mid.x + 50.0, mid.y))], |ui| stepper_view(ui, &mut v));
    assert_eq!(v, 16.0);
    kit_run(&mut ui, vec![release_at(mid.x + 50.0, mid.y)], |ui| stepper_view(ui, &mut v));
    assert!(v == 16.0 && kit_sem(&ui, Role::Slider, "Copies", 0).bounds.w == s.bounds.w);

    kit_run(&mut ui, vec![press_at(more.x, more.y, 1)], |ui| stepper_view(ui, &mut v));
    assert_eq!(v, 17.0);
    let start = ui.now;
    // It says itself when it wants to be asked again
    for _ in 0..5 {
        ui.now = ui.wake_at;
        kit_run(&mut ui, Vec::new(), |ui| stepper_view(ui, &mut v));
    }
    assert!(v == 22.0 && ui.now - start > 0.4 && ui.now - start < 0.7);
}

#[test]
fn a_knob_is_turned_by_dragging_up_or_right_and_doesnt_jump_when_its_pressed() {
    let mut ui = mono();
    let mut v = 0.0;
    let view = |ui: &mut Ui, v: &mut f32| {
        ui.row(style(), |ui| {
            ui.knob("Gain", v, range(-10.0, 10.0, Steps::DEFAULT), style());
        });
    };
    kit_run(&mut ui, Vec::new(), |ui| view(ui, &mut v));
    assert_eq!(kit_sem(&ui, Role::Slider, "Gain", 0).bounds, rect(0.0, 0.0, 48.0, 48.0));
    kit_run(&mut ui, vec![press_at(5.0, 40.0, 1)], |ui| view(ui, &mut v));
    assert_eq!(v, 0.0);
    // 50 of 200 points are a quarter of the way
    kit_run(&mut ui, vec![Event::Move(vec2(15.0, 0.0))], |ui| view(ui, &mut v));
    assert!(near(v, 5.0, 0.001));
    kit_run(&mut ui, vec![release_at(15.0, 0.0)], |ui| view(ui, &mut v));
    kit_key(&mut ui, Key::Right, |ui| view(ui, &mut v));
    assert!(near(v, 5.2, 0.001) && kit_sem(&ui, Role::Slider, "Gain", 0).focused);
}

/// Where the middle of the thumb of the high end is painted.
fn high_thumb(ui: &Ui) -> f32 {
    let s = kit_sem(ui, Role::Slider, "Price", 1);
    let thumb = ui.nodes[s.node as usize].first as usize;
    ui.kept[ui.nodes[thumb].kept as usize].shown.center().x
}

#[test]
fn a_dragged_thumb_is_under_the_pointer_in_the_same_frame_whatever_the_steps() {
    for step in [0.0, 5.0, 25.0] {
        let mut ui = kit_ui(400.0, 300.0);
        let (mut a, mut b) = (0.0, 75.0);
        let r = Range { step, ..WHOLE };
        // 232 wide, two thumbs of 16: the high end goes from 24 to 224
        kit_frame(&mut ui, Vec::new(), 0.5, |ui| price_view(ui, &mut a, &mut b, r));
        let press = kit_press(174.0, 16.0, Mods::DEFAULT);
        kit_frame(&mut ui, vec![press], 0.6, |ui| price_view(ui, &mut a, &mut b, r));
        for i in 1u8..5 {
            let at = Event::Move(vec2(174.0 - f32::from(i) * 25.0, 16.0));
            kit_frame(&mut ui, vec![at], 0.6 + f64::from(i) * 0.005, |ui| price_view(ui, &mut a, &mut b, r));
            assert!((high_thumb(&ui) - (24.0 + b * 2.0)).abs() < 0.01);
        }
        assert_eq!(b, 25.0);
    }
}

#[test]
fn a_range_the_wrong_way_around_stays_until_its_moved() {
    let mut ui = mono();
    let (mut a, mut b) = (80.0, 20.0);
    let mut changes = 0;
    let view = |ui: &mut Ui, a: &mut f32, b: &mut f32, changes: &mut u32| {
        *changes += u32::from(ui.range_slider("Price", a, b, WHOLE, style()));
    };
    kit_run(&mut ui, Vec::new(), |ui| view(ui, &mut a, &mut b, &mut changes));
    assert!(changes == 0 && a == 80.0 && b == 20.0);
    kit_key(&mut ui, Key::Tab, |ui| view(ui, &mut a, &mut b, &mut changes));
    kit_key(&mut ui, Key::Left, |ui| view(ui, &mut a, &mut b, &mut changes));
    assert!(changes == 1 && a == 20.0 && b == 20.0);
}

#[test]
fn a_slider_thats_disabled_while_its_dragged_stays_also_when_it_works_again() {
    let mut ui = mono();
    let mut v = 50.0;
    let steps = [
        (false, Event::Leave),
        (false, press_at(113.0, 16.0, 1)),
        (false, Event::Move(vec2(133.0, 16.0))),
        (true, Event::Leave),
        (true, Event::Move(vec2(150.0, 16.0))),
        (false, Event::Move(vec2(170.0, 16.0))),
    ];
    for (off, e) in steps {
        kit_run(&mut ui, vec![e], |ui| {
            ui.row(style().w(216.0), |ui| {
                ui.slider("Volume", &mut v, WHOLE, style().disabled(off));
            });
        });
    }
    assert!(near(v, 60.0, 0.001));
}
