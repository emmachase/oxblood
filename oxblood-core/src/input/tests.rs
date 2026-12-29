use std::rc::Rc;

use crate::{test_support::*, *};

// These don't use Ui::finish: layout is by hand, see `frame_of`. A node's `left`, `top`, `w` and `h` say where it is in
// the window before scrolling.

fn new_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// A box in the window.
fn boxed(key: &str, x: f32, y: f32, w: f32, h: f32) -> Style {
    style().key(key).left(x).top(y).w(w).h(h)
}

#[test]
fn a_click_is_a_press_and_a_release_inside() {
    let mut ui = new_ui();
    let mut clicks = 0;
    let mut frame = |ui: &mut Ui, events: Vec<Event>, now: f64| {
        frame_of(ui, events, now, |ui| {
            if test_button(ui, "a", 10.0, 10.0, 40.0, 20.0) {
                clicks += 1;
            }
        });
        clicks
    };
    frame(&mut ui, vec![], 0.0);
    let clicks = frame(&mut ui, vec![press_at(20.0, 20.0, 1)], 0.1);
    assert!(clicks == 0 && ui.input.held == top_id("a"));
    let clicks = frame(&mut ui, vec![release_at(20.0, 20.0)], 0.2);
    assert!(clicks == 1 && ui.input.held == 0);
    // Released outside
    frame(&mut ui, vec![press_at(20.0, 20.0, 1), release_at(90.0, 20.0)], 0.3);
    // Pressed outside
    frame(&mut ui, vec![press_at(90.0, 20.0, 1), release_at(20.0, 20.0)], 0.4);
    assert_eq!(frame(&mut ui, vec![], 0.5), 1);
}

#[test]
fn the_node_that_was_pressed_keeps_the_pointer() {
    let mut ui = new_ui();
    for step in 0..4 {
        let events = match step {
            1 => vec![press_at(20.0, 20.0, 1)],
            2 => vec![Event::Move(vec2(70.0, 20.0))],
            3 => vec![release_at(70.0, 20.0)],
            _ => vec![],
        };
        let mut seen = String::new();
        frame_of(&mut ui, events, f64::from(step) * 0.1, |ui| {
            seen.clear();
            for key in ["a", "b"] {
                ui.start(boxed(key, if key == "a" { 10.0 } else { 60.0 }, 10.0, 40.0, 20.0));
                if ui.pressed() {
                    seen += &format!("{key} pressed ");
                }
                if ui.hovered() {
                    seen += &format!("{key} hovered ");
                }
                if ui.clicked() {
                    seen += &format!("{key} clicked ");
                }
                ui.shut();
            }
        });
        match step {
            1 => assert_eq!(seen, "a pressed a hovered "),
            2 => assert_eq!(seen, "a pressed "),
            3 => assert_eq!(seen, "b hovered "),
            _ => {}
        }
    }
}

#[test]
fn two_clicks_at_once_are_two_clicks_and_whats_painted_knows_of_both() {
    let mut ui = new_ui();
    let mut count = 0;
    let mut label = 0;
    frame_of(&mut ui, vec![], 0.0, |ui| {
        if test_button(ui, "a", 0.0, 0.0, 40.0, 20.0) {
            count += 1;
        }
    });
    let mut events = vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0), press_at(5.0, 5.0, 2), release_at(5.0, 5.0)];
    let mut frames = 0;
    let mut most = 0;
    loop {
        let passes = frame_of(&mut ui, std::mem::take(&mut events), 0.1, |ui| {
            // Declared before the button
            label = count;
            if test_button(ui, "a", 0.0, 0.0, 40.0, 20.0) {
                count += 1;
            }
        });
        assert_eq!(label, count);
        frames += 1;
        most = most.max(passes);
        if !ui.awake {
            break;
        }
    }
    assert_eq!((count, frames, most), (2, 2, 3));
}

#[test]
fn keys_clicks_and_text_come_once_and_in_order_however_they_are_cut_into_frames() {
    for seed in 0..30 {
        let mut rng = TestRandom(seed);
        let mut ui = new_ui();
        let mut got = String::new();
        let mut expected = String::new();
        let mut events = Vec::new();
        // The field has the focus from the start
        frame_of(&mut ui, vec![], 0.0, |ui| {
            ui.set_focus(top_id("field"));
            log_view(ui, &mut got);
        });
        for _ in 0..40 {
            match rng.below(4) {
                0 => {
                    events.push(type_key(Key::X, Mods::DEFAULT));
                    events.push(Event::Text("x".into()));
                    events.push(Event::KeyUp { key: Key::X, mods: Mods::DEFAULT });
                    expected.push_str("X't'");
                }
                1 => {
                    events.push(press_at(5.0, 5.0, 1));
                    events.push(release_at(5.0, 5.0));
                    expected.push('a');
                }
                2 => {
                    events.push(Event::Move(vec2(50.0, 5.0)));
                    events.push(press_at(55.0, 5.0, 1));
                    events.push(release_at(55.0, 5.0));
                    expected.push('b');
                }
                _ => {
                    events.push(type_key(Key::Left, Mods::DEFAULT));
                    expected.push('L');
                }
            }
        }
        let mut now = 0.0;
        while !events.is_empty() || ui.awake {
            let batch = events.drain(..rng.below(12).min(events.len())).collect();
            now += 0.016;
            frame_of(&mut ui, batch, now, |ui| log_view(ui, &mut got));
            assert!(now < 60.0);
        }
        assert_eq!(got, expected);
    }
}

/// Two buttons that leave the focus alone, and a field.
fn log_view(ui: &mut Ui, log: &mut String) {
    for key in ["a", "b"] {
        ui.start(boxed(key, if key == "a" { 0.0 } else { 50.0 }, 0.0, 40.0, 20.0));
        if ui.clicked() {
            log.push_str(key);
        }
        ui.shut();
    }
    ui.start(boxed("field", 0.0, 100.0, 40.0, 20.0).focusable(true));
    for e in ui.take_keys(false, false) {
        match e {
            Event::KeyDown { key, .. } => log.push_str(if key == Key::X { "X" } else { "L" }),
            Event::Text(_) => log.push_str("'t'"),
            _ => {}
        }
    }
    ui.shut();
}

#[test]
fn text_after_enter_waits_for_what_enter_does() {
    let mut ui = new_ui();
    let mut got = String::new();
    let mut open = false;
    let mut events = vec![];
    for i in 0..3 {
        frame_of(&mut ui, events, f64::from(i), |ui| {
            if i == 0 {
                ui.set_focus(top_id("go"));
            }
            if test_button(ui, "go", 0.0, 0.0, 40.0, 20.0) {
                open = true;
                ui.set_focus(top_id("field"));
            }
            if open {
                ui.start(boxed("field", 0.0, 50.0, 9.0, 9.0).focusable(true));
                for e in ui.take_keys(false, false) {
                    if let Event::Text(t) = e {
                        got += &t;
                    }
                }
                ui.shut();
            }
        });
        events = if i == 0 {
            vec![type_key(Key::Enter, Mods::DEFAULT), Event::Text("\r".into()), Event::Text("hi".into())]
        } else {
            vec![]
        };
    }
    assert_eq!(got, "hi");
}

/// The key of the node on top at a point.
fn key_at(ui: &Ui, x: f32, y: f32) -> &str {
    let n = node_at(ui, vec2(x, y));
    if n == NIL { "none" } else { &ui.nodes[n as usize].style.key }
}

#[test]
fn later_siblings_are_above_earlier_ones_floating_nodes_above_everything() {
    let mut ui = new_ui();
    frame_of(&mut ui, vec![], 0.0, |ui| {
        ui.col(boxed("one", 0.0, 0.0, 100.0, 100.0), |ui| {
            ui.block(boxed("badge", 80.0, 0.0, 40.0, 20.0).place(Place::Absolute));
            ui.block(boxed("menu", 0.0, 50.0, 200.0, 20.0).place(Place::Below));
        });
        ui.col(boxed("two", 90.0, 0.0, 100.0, 100.0), |ui| {
            ui.block(boxed("child", 150.0, 0.0, 40.0, 100.0));
        });
        ui.block(boxed("tip", 0.0, 0.0, 200.0, 200.0).place(Place::Above).ghost(true));
    });
    assert_eq!(key_at(&ui, 10.0, 10.0), "one");
    assert_eq!(key_at(&ui, 85.0, 10.0), "badge");
    // Where they overlap the second is above, with all that's in it
    assert_eq!(key_at(&ui, 95.0, 10.0), "two");
    assert_eq!(key_at(&ui, 160.0, 10.0), "child");
    assert_eq!(key_at(&ui, 95.0, 60.0), "menu");
    assert_eq!(key_at(&ui, 160.0, 60.0), "menu");
    assert!(key_at(&ui, 300.0, 300.0) == "window" && key_at(&ui, 900.0, 0.0) == "none");
}

#[test]
fn a_ghost_lets_the_pointer_through_except_to_buttons_in_it() {
    let mut ui = new_ui();
    frame_of(&mut ui, vec![], 0.0, |ui| {
        ui.block(boxed("under", 0.0, 0.0, 100.0, 100.0));
        ui.col(boxed("over", 0.0, 0.0, 100.0, 100.0).ghost(true), |ui| {
            ui.block(boxed("words", 0.0, 0.0, 100.0, 20.0));
            test_button(ui, "button", 0.0, 50.0, 40.0, 20.0);
        });
    });
    assert_eq!(key_at(&ui, 10.0, 10.0), "under");
    assert_eq!(key_at(&ui, 10.0, 60.0), "button");
}

#[test]
fn a_modal_node_blocks_whats_outside_of_it() {
    let mut ui = new_ui();
    let mut clicked = String::new();
    for i in 0..3 {
        let events = match i {
            1 => vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0)],
            2 => vec![press_at(205.0, 5.0, 1), release_at(205.0, 5.0)],
            _ => vec![],
        };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            if test_button(ui, "behind", 0.0, 0.0, 40.0, 20.0) {
                clicked += "behind ";
            }
            ui.col(boxed("dialog", 200.0, 0.0, 100.0, 100.0).place(Place::Center).modal(true), |ui| {
                if test_button(ui, "ok", 200.0, 0.0, 40.0, 20.0) {
                    clicked += "ok ";
                }
            });
            if test_button(ui, "after", 0.0, 0.0, 40.0, 20.0) {
                clicked += "after ";
            }
        });
    }
    assert_eq!(clicked, "ok ");
}

#[test]
fn disabled_things_swallow_clicks() {
    let mut ui = new_ui();
    let mut clicks = 0;
    for i in 0..2 {
        let events = if i == 1 { vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0)] } else { vec![] };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            ui.row(boxed("card", 0.0, 0.0, 100.0, 100.0), |ui| {
                if ui.clicked() {
                    clicks += 1;
                }
                ui.row(boxed("off", 0.0, 0.0, 50.0, 50.0).disabled(true), |ui| {
                    if test_button(ui, "button", 0.0, 0.0, 40.0, 20.0) {
                        clicks += 1;
                    }
                });
            });
        });
    }
    assert_eq!(clicks, 0);
}

#[test]
fn double_and_right_clicks() {
    let mut ui = new_ui();
    let mut seen = String::new();
    let at = vec2(5.0, 5.0);
    for i in 0..4 {
        let events = match i {
            1 => vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0), press_at(5.0, 5.0, 2), release_at(5.0, 5.0)],
            3 => vec![
                Event::Down { at, button: MouseButton::Right, clicks: 1, mods: Mods::DEFAULT },
                Event::Up { at, button: MouseButton::Right, mods: Mods::DEFAULT },
            ],
            _ => vec![],
        };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            ui.row(boxed("list", 0.0, 0.0, 100.0, 100.0), |ui| {
                if ui.right_clicked() {
                    seen += "menu ";
                }
                ui.row(boxed("item", 0.0, 0.0, 50.0, 50.0), |ui| {
                    if ui.clicked() {
                        seen += "click ";
                    }
                    if ui.double_clicked() {
                        seen += "double ";
                    }
                });
            });
        });
    }
    assert_eq!(seen, "click click double menu ");
}

#[test]
fn dragging_starts_after_4_points_with_all_of_the_way_and_isnt_a_click() {
    let mut ui = new_ui();
    let mut sum = vec2(0.0, 0.0);
    let mut log = String::new();
    for i in 0..6 {
        let events = match i {
            1 => vec![press_at(10.0, 10.0, 1)],
            2 => vec![Event::Move(vec2(13.0, 10.0))],
            3 => vec![Event::Move(vec2(15.0, 10.0)), Event::Move(vec2(20.0, 12.0))],
            4 => vec![Event::Move(vec2(200.0, 12.0))],
            5 => vec![release_at(10.0, 10.0)],
            _ => vec![],
        };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            ui.row(boxed("card", 0.0, 0.0, 100.0, 100.0), |ui| {
                if ui.drag_started() {
                    log += &format!("start{i} ");
                }
                sum = sum.add(ui.drag());
                if ui.drag_ended() {
                    log += &format!("end{i} ");
                }
                if test_button(ui, "button", 0.0, 0.0, 40.0, 20.0) {
                    log += "clicked ";
                }
            });
        });
        match i {
            2 => assert_eq!(sum, vec2(0.0, 0.0)),
            3 => assert!(sum == vec2(10.0, 2.0) && ui.input.held == top_id("card")),
            4 => assert_eq!(sum, vec2(190.0, 2.0)),
            _ => {}
        }
    }
    assert!(log == "start3 end5 " && sum == vec2(0.0, 0.0));
}

#[test]
fn what_is_under_the_pointer_is_worked_out_again_after_layout() {
    let mut ui = new_ui();
    let mut hovered = String::new();
    for i in 0..3 {
        let events = if i == 1 { vec![Event::Move(vec2(5.0, 5.0))] } else { vec![] };
        let y = if i == 2 { 50.0 } else { 0.0 };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            hovered.clear();
            for key in ["a", "b"] {
                let top = if key == "a" { y } else { 50.0 - y };
                ui.row(boxed(key, 0.0, top, 40.0, 40.0), |ui| {
                    if ui.hovered() {
                        hovered += key;
                    }
                    ui.row(boxed("in", 0.0, top, 10.0, 10.0), |ui| {
                        if ui.hovered() {
                            hovered += &format!(" in {key} ");
                        }
                    });
                });
            }
        });
        if i == 1 {
            assert_eq!(hovered, "a in a ");
        }
    }
    // The boxes changed places while the pointer stood still
    assert_eq!(hovered, "b in b ");
}

#[test]
fn only_the_topmost_popover_hears_of_a_press_outside_or_escape_and_the_press_goes_nowhere_else() {
    let mut ui = new_ui();
    let mut depth = 2;
    let mut clicks = 0;
    for (i, left) in [2, 2, 1, 0, 0].into_iter().enumerate() {
        let events = match i {
            1 => vec![press_at(105.0, 105.0, 1), release_at(105.0, 105.0)],
            2 | 4 => vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0)],
            3 => vec![type_key(Key::Escape, Mods::DEFAULT)],
            _ => vec![],
        };
        frame_of(&mut ui, events, i as f64, |ui| {
            if test_button(ui, "opener", 0.0, 0.0, 40.0, 20.0) {
                clicks += 1;
            }
            if depth >= 1 {
                ui.col(boxed("menu", 100.0, 0.0, 50.0, 200.0).place(Place::Below), |ui| {
                    if ui.dismissed() {
                        depth = 0;
                    }
                    if depth == 2 {
                        ui.col(boxed("submenu", 100.0, 100.0, 50.0, 50.0).place(Place::RightOf), |ui| {
                            if ui.dismissed() {
                                depth = 1;
                            }
                        });
                    }
                });
            }
        });
        assert_eq!(depth, left);
    }
    assert_eq!(clicks, 1);
}

#[test]
fn things_are_carried_from_one_node_to_another() {
    let mut ui = new_ui();
    let mut log = String::new();
    let mut pull = 0.0;
    for i in 0..8 {
        let events = match i {
            1 | 5 => vec![press_at(5.0, 5.0, 1)],
            2 | 6 => vec![Event::Move(vec2(105.0, 5.0))],
            3 => vec![Event::Move(vec2(205.0, 5.0))],
            4 => vec![release_at(205.0, 5.0)],
            7 => vec![type_key(Key::Escape, Mods::DEFAULT), release_at(205.0, 5.0)],
            _ => vec![],
        };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            log = log.trim_matches('~').into();
            ui.row(boxed("card", 0.0, 0.0, 50.0, 50.0), |ui| {
                if ui.carry("card", 7) {
                    log.push('~');
                }
            });
            for kind in ["file", "card"] {
                ui.row(boxed(kind, if kind == "file" { 100.0 } else { 200.0 }, 0.0, 50.0, 50.0), |ui| {
                    if ui.drop_over(kind) && ui.dropped(kind).is_none() {
                        pull += 1.0;
                    }
                    if let Some(id) = ui.dropped(kind) {
                        log += &format!("{kind} got {id};");
                    }
                });
            }
        });
        match i {
            2 => assert!(ui.carried().is_some() && log == "~" && pull == 0.0),
            3 => assert!(pull > 0.0),
            _ => {}
        }
    }
    assert!(log == "card got 7;" && ui.carried().is_none());
}

#[test]
fn a_quick_drag_and_drop_in_one_batch_arrives() {
    let mut ui = new_ui();
    let mut got = 0;
    let mut events = vec![];
    for i in 0..5 {
        frame_of(&mut ui, events, f64::from(i), |ui| {
            ui.row(boxed("from", 0.0, 0.0, 50.0, 50.0), |ui| {
                ui.carry("card", 3);
            });
            ui.row(boxed("to", 100.0, 0.0, 50.0, 50.0), |ui| got += ui.dropped("card").unwrap_or(0));
        });
        events = if i == 0 {
            vec![
                press_at(5.0, 5.0, 1),
                Event::Move(vec2(60.0, 5.0)),
                Event::Move(vec2(105.0, 5.0)),
                release_at(105.0, 5.0),
            ]
        } else {
            vec![]
        };
    }
    assert_eq!(got, 3);
}

#[test]
fn dropped_files_go_to_the_node_that_asks_for_them() {
    let mut ui = new_ui();
    let mut got = Vec::new();
    for i in 0..2 {
        let events = if i == 1 {
            vec![Event::Drop { at: vec2(5.0, 5.0), paths: vec!["a.txt".into(), "b.txt".into()] }]
        } else {
            vec![]
        };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            ui.row(boxed("area", 0.0, 0.0, 50.0, 50.0), |ui| {
                got.extend(ui.dropped_files());
                ui.block(boxed("icon", 0.0, 0.0, 50.0, 50.0));
            });
        });
    }
    assert_eq!(got, ["a.txt", "b.txt"]);
}

#[test]
fn the_platform_hears_of_the_cursor_the_caret_and_the_clipboard_once() {
    let mut ui = new_ui();
    let mut cursors = 0;
    let mut carets = Vec::new();
    let mut copies = 0;
    for i in 0..5 {
        let events = match i {
            1 => vec![Event::Move(vec2(5.0, 15.0))],
            2 => vec![press_at(5.0, 15.0, 1), release_at(5.0, 15.0)],
            4 => vec![Event::Move(vec2(300.0, 300.0))],
            _ => vec![],
        };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            ui.row(boxed("field", 0.0, 10.0, 50.0, 20.0).focusable(true).cursor(Cursor::Text), |ui| {
                if ui.clicked() {
                    ui.copy_text("x");
                }
                if ui.focused() {
                    ui.ime(rect(4.0, 2.0, 1.0, 16.0));
                }
            });
        });
        for r in &ui.requests {
            match r {
                Request::Cursor(c) => {
                    cursors += 1;
                    assert_eq!(*c, if i == 1 { Cursor::Text } else { Cursor::Default });
                }
                Request::Ime(Some(at)) => carets.push(at.y),
                Request::Copy(_) => copies += 1,
                _ => {}
            }
        }
    }
    // Relative to the node it would be 2
    assert!(cursors == 2 && carets == [12.0] && copies == 1);
}

#[test]
fn losing_the_window_lets_go_of_everything_without_a_click() {
    let mut ui = new_ui();
    let mut clicks = 0;
    for i in 0..3 {
        let events = match i {
            1 => vec![press_at(5.0, 5.0, 1), Event::Focus(false)],
            2 => vec![Event::Focus(true), release_at(5.0, 5.0)],
            _ => vec![],
        };
        frame_of(&mut ui, events, f64::from(i), |ui| {
            if test_button(ui, "a", 0.0, 0.0, 40.0, 20.0) {
                clicks += 1;
            }
        });
    }
    assert!(clicks == 0 && ui.input.held == 0 && ui.active);
}

#[test]
fn a_click_read_from_the_signals_is_declared_again_too() {
    let mut ui = new_ui();
    let mut count = 0;
    let mut said = String::new();
    for events in [vec![], vec![press_at(10.0, 10.0, 1)], vec![release_at(10.0, 10.0)]] {
        frame_of(&mut ui, events, 0.0, |ui| {
            // What it says comes before what changes it
            said = count.to_string();
            ui.row(boxed("a", 0.0, 0.0, 40.0, 20.0).pressable(true), |ui| {
                if ui.signals().clicked {
                    count += 1;
                }
            });
        });
    }
    assert!(count == 1 && said == "1");
}
