use std::rc::Rc;

use crate::{test_support::*, *};

/// At `left`, `top` of what's around it.
fn at_place(key: &str, left: f32, top: f32, w: f32, h: f32) -> Style {
    style().key(key).left(left).top(top).w(w).h(h)
}

/// A list of 1000 points in one of 200, and in that an inner one of 300 points in 100 that starts at the top.
fn nested_lists(ui: &mut Ui) {
    ui.col(at_place("outer", 0.0, 0.0, 100.0, 200.0).scroll_y(true), |ui| {
        ui.col(at_place("inner", 0.0, 0.0, 100.0, 100.0).scroll_y(true), |ui| {
            ui.block(at_place("rows", 0.0, 0.0, 100.0, 300.0));
            ui.block(at_place("row", 0.0, 250.0, 100.0, 20.0).focusable(true));
        });
        ui.block(at_place("rest", 0.0, 100.0, 100.0, 900.0));
        ui.block(at_place("far", 0.0, 700.0, 100.0, 50.0));
    });
}

fn kept_at(ui: &Ui, id: u64) -> &Kept {
    &ui.kept[ui.nodes[ui.find_node(id) as usize].kept as usize]
}

fn turn_at(at: Vec2, dy: f32, precise: bool, phase: Phase) -> Event {
    Event::Wheel { at, dx: 0.0, dy, precise, mods: Mods::DEFAULT, phase }
}

#[test]
fn a_scroll_belongs_to_the_area_it_began_on_until_it_ends() {
    // Without phases a pause ends it, for a touchpad on Windows as for a wheel, and with them only the end does
    for (precise, phase) in [(true, Phase::Moving), (false, Phase::Notch), (true, Phase::Coasting)] {
        let mut ui = Ui::new(Rc::new(MonoFonts));
        ui.reduced_motion = true;
        let outer = top_id("outer");
        let inner = id_of(outer, b"inner");
        let at = vec2(50.0, 50.0);
        let turn = turn_at(at, 150.0, precise, phase);
        let ends = phase == Phase::Coasting;
        if ends {
            ui.input.wheel_phases = true;
        }
        frame_of(&mut ui, vec![], 1.0, nested_lists);
        assert!(kept_at(&ui, inner).scroll_max.y == 200.0 && kept_at(&ui, outer).scroll_max.y == 800.0);
        // Two reach the end of the inner one, and the rest is lost, however long it goes on
        for i in 1..=10 {
            frame_of(&mut ui, vec![turn.clone()], 1.0 + i as f64 * 0.4, nested_lists);
            assert!(kept_at(&ui, inner).scroll.y == [0.0, 150.0, 200.0][i.min(2)]);
            assert!(kept_at(&ui, outer).scroll.y == 0.0);
        }
        let now = if ends {
            frame_of(&mut ui, vec![turn_at(at, 0.0, precise, Phase::Ended)], 5.0, nested_lists);
            5.01
        } else {
            5.51
        };
        // The next one goes to the outer one, which keeps it when it turns around
        frame_of(&mut ui, vec![turn], now, nested_lists);
        assert!(kept_at(&ui, inner).scroll.y == 200.0 && kept_at(&ui, outer).scroll.y == 150.0);
        frame_of(&mut ui, vec![turn_at(at, -30.0, precise, phase)], now + 0.1, nested_lists);
        assert!(kept_at(&ui, inner).scroll.y == 200.0 && kept_at(&ui, outer).scroll.y == 120.0);
    }
}

#[test]
fn where_the_pointer_goes_ends_a_scroll_unless_the_system_says_when_it_ends() {
    for phases in [false, true] {
        let mut ui = Ui::new(Rc::new(MonoFonts));
        ui.input.wheel_phases = phases;
        let outer = top_id("outer");
        let inner = id_of(outer, b"inner");
        let turn = |y| vec![turn_at(vec2(50.0, y), 10.0, true, Phase::Moving)];
        for (i, events) in [vec![], turn(50.0), turn(57.0), turn(150.0)].into_iter().enumerate() {
            frame_of(&mut ui, events, 1.0 + i as f64 * 0.01, nested_lists);
        }
        assert!(kept_at(&ui, inner).scroll.y == if phases { 30.0 } else { 20.0 });
        assert!(kept_at(&ui, outer).scroll.y == if phases { 0.0 } else { 10.0 });
    }
}

#[test]
fn a_scroll_that_nothing_can_use_hasnt_begun() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let inner = id_of(top_id("outer"), b"inner");
    let turn = |dy| vec![wheel_at(50.0, 50.0, dy, true)];
    for (i, events) in [vec![], turn(-10.0), turn(0.0), turn(30.0)].into_iter().enumerate() {
        frame_of(&mut ui, events, 1.0 + i as f64 * 0.01, nested_lists);
        assert!((ui.input.wheel_area == inner) == (i == 3));
    }
    assert!(kept_at(&ui, inner).scroll.y == 30.0);
}

#[test]
fn wheel_notches_add_up_and_are_followed_smoothly() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let outer = top_id("outer");
    let mut now = 1.0;
    frame_of(&mut ui, vec![], now, nested_lists);
    now += 0.01;
    let notch = wheel_at(50.0, 150.0, 100.0, false);
    frame_of(&mut ui, vec![notch.clone(), notch], now, nested_lists);
    // 200 (1 - e^(-0.01 / 0.05)) = 36.254
    assert!(kept_at(&ui, outer).scroll_to.y == 200.0);
    assert!((kept_at(&ui, outer).scroll.y - 36.254).abs() < 0.01 && ui.awake);
    let mut last = 0.0;
    let mut frames = 0;
    while ui.awake {
        now += 0.01;
        frame_of(&mut ui, vec![], now, nested_lists);
        let y = kept_at(&ui, outer).scroll.y;
        assert!(y > last);
        last = y;
        frames += 1;
        assert!(frames < 60);
    }
    assert!(last == 200.0);
    // With reduced motion at once, and not past the end
    let events = vec![Event::ReducedMotion(true), wheel_at(50.0, 150.0, 5000.0, false)];
    frame_of(&mut ui, events, now + 1.0, nested_lists);
    assert!(kept_at(&ui, outer).scroll.y == 800.0 && !ui.awake);
}

#[test]
fn a_node_is_brought_into_view_in_every_area_around_it() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let outer = top_id("outer");
    let inner = id_of(outer, b"inner");
    frame_of(&mut ui, vec![Event::ReducedMotion(true)], 1.0, nested_lists);
    frame_of(&mut ui, vec![], 1.1, |ui| {
        ui.scroll_to(id_of(outer, b"far"));
        nested_lists(ui);
    });
    // 700 + 50 + 8 - 200
    assert!(kept_at(&ui, outer).scroll_to.y == 558.0 && ui.awake);
    frame_of(&mut ui, vec![], 1.2, nested_lists);
    assert!(kept_at(&ui, outer).scroll.y == 558.0 && !ui.awake);
    // Tab does it too: the row is 250 to 270 in the inner one, 78 to 98 in the outer then
    frame_of(&mut ui, vec![type_key(Key::Tab, Mods::DEFAULT)], 1.3, nested_lists);
    assert!(ui.focus == id_of(inner, b"row"));
    assert!(kept_at(&ui, inner).scroll_to.y == 178.0 && kept_at(&ui, outer).scroll_to.y == 64.0);
}

/// A list of 300 points in 100, in something that reads the wheel. Notes what it reads.
fn pulled_list(ui: &mut Ui, log: &mut String) {
    ui.col(at_place("refresh", 0.0, 0.0, 100.0, 100.0), |ui| {
        let w = ui.wheel(WheelWays::DEFAULT);
        if ui.input.wheel_told != 0 {
            let (began, ended) = (if w.began { "[" } else { "" }, if w.ended { "]" } else { "" });
            log.push_str(&format!("{began}{}{ended} ", w.delta.y as i64));
        }
        ui.col(at_place("list", 0.0, 0.0, 100.0, 100.0).scroll_y(true), |ui| {
            ui.block(at_place("rows", 0.0, 0.0, 100.0, 300.0));
        });
    });
}

fn wheel_turn(dy: f32, phase: Phase) -> Event {
    turn_at(vec2(50.0, 50.0), dy, phase != Phase::Notch, phase)
}

#[test]
fn who_reads_the_wheel_gets_whole_scrolls_that_began_when_nothing_inside_could_move() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut log = String::new();
    let moving = |dy| wheel_turn(dy, Phase::Moving);
    let end = || wheel_turn(0.0, Phase::Ended);
    let batches = [
        vec![],
        vec![moving(30.0)],
        vec![moving(-50.0)],
        vec![moving(-5.0), end()],
        // The list is at its top now. All of these are one, also when it goes down again.
        vec![moving(-20.0)],
        vec![moving(-7.0), wheel_turn(40.0, Phase::Coasting)],
        vec![wheel_turn(-3.0, Phase::Ended)],
        // Two at once aren't mixed, the second one comes a frame later
        vec![moving(-1.0), end(), moving(-2.0), end()],
        vec![],
        vec![moving(9.0)],
    ];
    for (i, events) in batches.into_iter().enumerate() {
        frame_of(&mut ui, events, 1.0 + i as f64 * 0.01, |ui| pulled_list(ui, &mut log));
        if i == 3 {
            assert!(log.is_empty());
        }
    }
    assert_eq!(log, "[-20 33 -3] [-1] [-2] ");
    assert!(kept_at(&ui, id_of(top_id("refresh"), b"list")).scroll.y == 9.0);
}

#[test]
fn a_wheel_ends_its_scroll_when_it_rests_and_theres_a_frame_for_that() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut log = String::new();
    let turn = |dy| vec![wheel_turn(dy, Phase::Notch)];
    frame_of(&mut ui, vec![], 1.0, |ui| pulled_list(ui, &mut log));
    assert!(ui.wake_at == NEVER);
    frame_of(&mut ui, turn(-100.0), 2.0, |ui| pulled_list(ui, &mut log));
    frame_of(&mut ui, turn(-100.0), 2.25, |ui| pulled_list(ui, &mut log));
    assert!(log == "[-100 -100 " && ui.wake_at == 2.75);
    frame_of(&mut ui, vec![], 2.5, |ui| pulled_list(ui, &mut log));
    assert!(log == "[-100 -100 " && ui.wake_at == 2.75);
    frame_of(&mut ui, vec![], 2.75, |ui| pulled_list(ui, &mut log));
    assert!(log == "[-100 -100 0] " && ui.wake_at == NEVER);
    // The next turn came before that frame: the end first, then the new one
    frame_of(&mut ui, turn(-10.0), 3.0, |ui| pulled_list(ui, &mut log));
    frame_of(&mut ui, turn(-10.0), 4.0, |ui| pulled_list(ui, &mut log));
    assert!(ui.awake);
    frame_of(&mut ui, vec![], 4.01, |ui| pulled_list(ui, &mut log));
    assert_eq!(log, "[-100 -100 0] [-10 0] [-10 ");
}

#[test]
fn pinches_add_up_for_who_reads_them() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut size = 1.0;
    let pinch = |scale| Event::Pinch { at: vec2(50.0, 50.0), scale, phase: Phase::Moving };
    for (i, events) in [vec![], vec![pinch(1.5), pinch(2.0)]].into_iter().enumerate() {
        frame_of(&mut ui, events, i as f64, |ui| {
            ui.col(at_place("map", 0.0, 0.0, 100.0, 100.0), |ui| size *= ui.pinch());
        });
    }
    assert!(size == 3.0);
}

#[test]
fn a_node_that_reads_the_wheel_inside_an_area_takes_it_first() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut zoom = 0.0;
    for (i, events) in [vec![], vec![wheel_at(50.0, 50.0, 40.0, false)]].into_iter().enumerate() {
        frame_of(&mut ui, events, i as f64, |ui| {
            ui.col(at_place("page", 0.0, 0.0, 100.0, 100.0).scroll_y(true), |ui| {
                ui.col(at_place("map", 0.0, 0.0, 100.0, 300.0), |ui| zoom += ui.wheel(WheelWays::DEFAULT).delta.y);
            });
        });
    }
    assert!(zoom == 40.0 && kept_at(&ui, top_id("page")).scroll_to.y == 0.0);
}
