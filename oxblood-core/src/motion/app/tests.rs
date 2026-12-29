use std::rc::Rc;

use crate::{test_support::*, *};

const DEFAULT: Motion = Motion::Default;

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// Runs `body` as a frame `dt` after the last one, inside a box "a".
fn app_frame(ui: &mut Ui, dt: f32, body: impl FnOnce(&mut Ui)) {
    after(ui, dt);
    ui.col(style().key("a"), body);
    run_motion(ui);
}

/// A frame that asks for number "x".
fn x_frame(ui: &mut Ui, dt: f32, to: f32, motion: Motion) -> f32 {
    let mut x = 0.0;
    app_frame(ui, dt, |ui| x = ui.animate("x", to, motion));
    x
}

#[test]
fn a_number_starts_at_its_target_moves_to_a_new_one_and_rests() {
    let mut ui = mono();
    assert!(x_frame(&mut ui, 0.0, 5.0, DEFAULT) == 5.0 && !ui.awake);
    let slow = Motion::Spring { response: std::f32::consts::TAU, bounce: 0.0 };
    let mut x = x_frame(&mut ui, 1.0, 105.0, slow);
    // 2/e of the way is left
    assert!(near(x, 31.4241, 0.001) && ui.unsettled);
    for _ in 0..100 {
        x = x_frame(&mut ui, 0.1, 105.0, DEFAULT);
    }
    assert!(x == 105.0 && !ui.awake);
}

#[test]
fn a_number_is_moved_once_per_frame_however_many_passes_there_are() {
    let mut ui = mono();
    x_frame(&mut ui, 0.0, 0.0, DEFAULT);
    let first = x_frame(&mut ui, 0.05, 1.0, DEFAULT);
    ui.again = true;
    let x = x_frame(&mut ui, 0.05, 1.0, DEFAULT);
    assert!(x == first && first > 0.0 && first < 1.0);
}

#[test]
fn a_number_keeps_its_speed_when_it_turns_on_springs_and_curves() {
    for motion in [BOUNCY, EASY] {
        let mut ui = mono();
        x_frame(&mut ui, 0.0, 0.0, motion);
        let a = x_frame(&mut ui, 0.099, 100.0, motion);
        let b = x_frame(&mut ui, 0.001, 100.0, motion);
        let x = x_frame(&mut ui, 0.001, -50.0, motion);
        assert!(b - a > 0.1 && near(x - b, b - a, 0.05));
    }
}

#[test]
fn a_number_can_start_somewhere_else_and_goes_when_nobody_asks_for_it() {
    let mut ui = mono();
    let mut x = 0.0;
    app_frame(&mut ui, 0.0, |ui| x = ui.animate_from("x", 0.0, 1.0, DEFAULT));
    assert!(x == 0.0 && ui.unsettled);
    app_frame(&mut ui, 0.05, |ui| x = ui.animate_from("x", 0.0, 1.0, DEFAULT));
    assert!(x > 0.0 && x < 1.0);
    app_frame(&mut ui, 0.05, |_| {});
    assert!(ui.motions.numbers.is_empty() && ui.motions.by_key.is_empty() && !ui.awake);
    app_frame(&mut ui, 0.05, |ui| x = ui.animate_from("x", 0.0, 1.0, DEFAULT));
    assert_eq!(x, 0.0);
}

#[test]
fn one_key_with_two_targets_makes_two_numbers() {
    let mut ui = mono();
    for _ in 0..3 {
        let mut a = 0.0;
        let mut b = 0.0;
        app_frame(&mut ui, 0.016, |ui| {
            a = ui.animate("x", 1.0, DEFAULT);
            b = ui.animate("x", 9.0, DEFAULT);
        });
        assert!(a == 1.0 && b == 9.0 && !ui.awake);
    }
    assert_eq!(ui.motions.numbers.len(), 2);
}

#[test]
fn a_color_goes_through_colors_in_between_and_ends_exactly() {
    let mut ui = mono();
    let mut c = WHITE;
    app_frame(&mut ui, 0.0, |ui| c = ui.animate_color("c", BLACK, DEFAULT));
    assert_eq!(c.r, 0.0);
    app_frame(&mut ui, 0.05, |ui| c = ui.animate_color("c", rgb(0xd11f3a), DEFAULT));
    assert!(c.r > 0.05 && c.r < 0.8 && c.a == 1.0);
    for _ in 0..100 {
        app_frame(&mut ui, 0.05, |ui| c = ui.animate_color("c", rgb(0xd11f3a), DEFAULT));
    }
    assert!(c.r == rgb(0xd11f3a).r && !ui.awake);
}

#[test]
fn numbers_jump_with_reduced_motion_and_colors_dont() {
    let mut ui = mono();
    ui.reduced_motion = true;
    let mut x = 0.0;
    let mut c = BLACK;
    for to in [0.0, 1.0] {
        app_frame(&mut ui, 0.016, |ui| {
            x = ui.animate("x", to, DEFAULT);
            c = ui.animate_color("c", BLACK.mix(WHITE, to), DEFAULT);
        });
    }
    assert!(x == 1.0 && c.r < 0.9);
}

#[test]
fn a_number_a_gesture_lets_go_of_flies_on_at_the_gestures_speed() {
    let mut ui = mono();
    let mut x = 0.0;
    // 1000 points per second to the right, for long enough that the measured speed is that
    for i in 0..31 {
        app_frame(&mut ui, 0.01, |ui| {
            ui.drive("x", i as f32 * 10.0);
            x = ui.animate("x", 0.0, SMOOTH);
        });
        assert_eq!(x, i as f32 * 10.0);
    }
    assert!(near(ui.motions.numbers[0].speed[0], 1000.0, 1.0));
    x = x_frame(&mut ui, 0.001, 0.0, SMOOTH);
    // It pulls back at 300 * (2*pi/0.45)^2 and brakes at 2 * 1000 * 2*pi/0.45, which takes 0.04 off in a millisecond
    assert!(near(x, 300.957, 0.01));
    for _ in 0..100 {
        x = x_frame(&mut ui, 0.05, 0.0, SMOOTH);
    }
    assert!(x == 0.0 && !ui.awake);
}

#[test]
fn a_gesture_that_rests_before_it_lets_go_doesnt_throw() {
    let mut ui = mono();
    for i in 0..60 {
        app_frame(&mut ui, 0.01, |ui| ui.drive("x", if i < 20 { i as f32 * 10.0 } else { 200.0 }));
        // Frames keep coming until the speed is gone, then the window can sleep under a resting finger
        if i < 40 {
            assert!(ui.awake || i == 0);
        }
    }
    assert!(ui.motions.numbers[0].speed[0].abs() < 0.05 && !ui.awake);
}

/// A frame with a box that a gesture has at `at`, or not.
fn driven_box(ui: &mut Ui, dt: f32, at: Option<f32>) -> Kept {
    after(ui, dt);
    let n = ui.start(style().key("a").motion(SMOOTH));
    ui.nodes[n as usize].rect = rect(0.0, 0.0, 50.0, 50.0);
    if let Some(x) = at {
        ui.drive_node(Grip::MoveX, x);
    }
    ui.shut();
    run_motion(ui);
    kept_of(ui, n)
}

#[test]
fn a_node_follows_a_gesture_and_springs_back_with_its_speed() {
    let mut ui = mono();
    for i in 0..31 {
        let k = driven_box(&mut ui, 0.01, Some(i as f32 * 10.0));
        assert_eq!(k.shown.x, i as f32 * 10.0);
    }
    let mut k = driven_box(&mut ui, 0.001, None);
    assert!(near(k.shown.x, 300.957, 0.01) && k.moving && k.motion.held == 0);
    for _ in 0..100 {
        k = driven_box(&mut ui, 0.05, None);
    }
    assert!(k.shown.x == 0.0 && !ui.awake && ui.motions.drives.is_empty() && ui.motions.runs.free.len() == 1);
}

#[test]
fn a_node_driven_in_its_first_frame_goes_to_where_it_belongs_when_let_go() {
    let mut ui = mono();
    after(&mut ui, 0.0);
    let n = ui.start(style().key("a").opacity(0.5));
    ui.drive_node(Grip::Opacity, 0.1);
    ui.shut();
    run_motion(&mut ui);
    assert_eq!(kept_of(&ui, n).channels.now[8], 0.1);
    for _ in 0..60 {
        after(&mut ui, 0.016);
        box_at(&mut ui, Rect::DEFAULT, style().key("a").opacity(0.5));
        run_motion(&mut ui);
    }
    assert_eq!(kept_of(&ui, 1).channels.now[8], 0.5);
}

const SHAKE: [Keyframe; 3] = [
    Keyframe { to: 8.0, secs: 0.1, curve: Curved::Linear },
    Keyframe { to: -8.0, secs: 0.2, curve: Curved::Linear },
    Keyframe { to: 0.0, secs: 0.1, curve: Curved::Hold },
];

#[test]
fn a_sequence_goes_through_its_steps_by_time_alone() {
    assert!(steps_at(0.0, &SHAKE, 0.0) == 0.0 && near(steps_at(0.0, &SHAKE, 0.05), 4.0, 0.0001));
    assert!(near(steps_at(0.0, &SHAKE, 0.2), 0.0, 0.0001) && near(steps_at(0.0, &SHAKE, 0.35), -8.0, 0.0001));
    assert_eq!(steps_at(0.0, &SHAKE, 9.0), 0.0);
    assert!(near(steps_at(0.0, &[Keyframe::new(1.0, 1.0)], 0.5), 0.5, 0.0001));
}

#[test]
fn a_sequence_plays_once_when_it_appears_or_each_time_its_run_changes() {
    let mut ui = mono();
    let mut once = 0.0;
    let mut shake = 0.0;
    let show = [Keyframe { to: 1.0, secs: 0.2, curve: Curved::Linear }];
    for i in 0..12 {
        let errors = if i < 6 { 3 } else { 4 };
        app_frame(&mut ui, 0.05, |ui| {
            once = ui.play("in", 0.0, &show);
            shake = ui.play_on("shake", errors, 0.0, &SHAKE);
        });
        match i {
            0 => assert!(once == 0.0 && shake == 0.0 && ui.unsettled),
            1 => assert!(near(once, 0.25, 0.0001) && shake == 0.0),
            5 => assert!(once == 1.0 && !ui.awake),
            7 => assert!(near(shake, 4.0, 0.0001) && ui.unsettled),
            _ => {}
        }
    }
}

#[test]
fn endless_motion_gets_every_frame_of_the_screen_or_as_many_as_it_asks_for_and_counts_as_settled() {
    let mut ui = mono();
    let mut turn = 0.0;
    let mut secs = 0.0;
    for i in 0..10 {
        ui.begin(Vec::new(), 100.0 + f64::from(i) * 0.05);
        ui.nodes[0].rect = rect(0.0, 0.0, ui.size.x, ui.size.y);
        ui.col(style().key("a"), |ui| {
            turn = ui.cycle(0.2, 0.0);
            secs = ui.elapsed(0.0);
            ui.block(style().rotate(turn));
        });
        run_motion(&mut ui);
        assert!(ui.awake && ui.wake_at == NEVER);
        // The spinner's own channel is followed, not sprung
        if i > 1 {
            assert!(!ui.unsettled && near(kept_of(&ui, 2).channels.now[7], turn, 0.0001));
        }
    }
    let pulse = |ui: &mut Ui, rate: f32| {
        app_frame(ui, 0.016, |ui| {
            ui.pulse(1.0, rate);
        });
    };
    for _ in 0..2 {
        pulse(&mut ui, 0.0);
    }
    assert!(ui.awake);
    // Somebody uses another window
    ui.active = false;
    pulse(&mut ui, 0.0);
    assert!(!ui.awake && ui.wake_at == ui.now + 1.0 / f64::from(EASY_RATE));
    ui.active = true;
    // Nobody did anything for a while, and then moved the pointer
    ui.easy_after = ui.now - ui.used_at;
    pulse(&mut ui, 0.0);
    assert!(!ui.awake);
    ui.used_at = ui.now;
    for _ in 0..2 {
        pulse(&mut ui, 20.0);
    }
    assert!(!ui.awake && ui.wake_at == ui.now + 0.05);
    ui.hidden = true;
    pulse(&mut ui, 0.0);
    assert!(!ui.awake && ui.wake_at == NEVER);
    assert!(near(secs as f32, 0.45, 0.0001) && near(turn, 0.25, 0.001));
}
