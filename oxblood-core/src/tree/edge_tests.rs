//! Edges of the tree, layout, motion and input: things that vanish, get huge or change while they are used.

use std::rc::Rc;

use crate::{test_support::*, *};

fn new_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// One pass after the other until it's painted, `dt` seconds later.
fn edge_frame(ui: &mut Ui, events: Vec<Event>, dt: f64, mut view: impl FnMut(&mut Ui)) {
    ui.begin(events, ui.now + dt);
    for _ in 0..9 {
        view(ui);
        if ui.finish() == Outcome::Painted {
            return;
        }
        ui.begin(Vec::new(), ui.now);
    }
    panic!("it never settles");
}

fn edge_kept<'a>(ui: &'a Ui, key: &str) -> &'a Kept {
    let n = ui.nodes.iter().find(|n| n.style.key == *key).expect("it's there");
    &ui.kept[n.kept as usize]
}

/// Where a channel of a node is.
fn channel(ui: &Ui, key: &str, channel: Channel) -> f32 {
    edge_kept(ui, key).channels.now[channel as usize]
}

/// A key in place, `w` and `h` large.
fn sized(key: &str, w: f32, h: f32) -> Style {
    style().key(key).w(w).h(h)
}

#[test]
fn a_key_that_scrolls_comes_together_with_a_smaller_tree() {
    let mut ui = new_ui();
    edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
        for _ in 0..50 {
            ui.block(style().h(1.0));
        }
    });
    let events = vec![type_key(Key::PageDown, Mods::DEFAULT)];
    edge_frame(&mut ui, events, 0.016, |ui| ui.block(style().h(1.0)));
    assert_eq!(ui.nodes.len(), 2);
}

#[test]
fn far_down_nodes_come_to_rest_too() {
    for (far, dt) in [(70000.0, 0.0028), (270000.0, 0.007), (1100000.0, 0.016)] {
        let mut ui = new_ui();
        for i in 0..1000 {
            let top = if i == 0 { far } else { far + 20.0 };
            edge_frame(&mut ui, Vec::new(), dt, |ui| {
                ui.block(sized("a", 9.0, 9.0).place(Place::Absolute).top(top));
            });
        }
        assert_eq!(edge_kept(&ui, "a").shown.y, far + 20.0);
        assert!(!ui.awake);
    }
}

#[test]
fn large_numbers_come_to_rest_too() {
    let mut ui = new_ui();
    let mut got = 0.0;
    for i in 0..3000 {
        let to = if i == 0 { 5000000.0 } else { 5000100.0 };
        edge_frame(&mut ui, Vec::new(), 0.007, |ui| got = ui.animate("n", to, Motion::Default));
    }
    assert!(got == 5000100.0 && !ui.awake);
}

#[test]
fn far_down_scrolling_comes_to_rest_too() {
    let mut ui = new_ui();
    for i in 0..600 {
        if i == 2 {
            ui.set_scroll(top_id("s"), vec2(0.0, 9000100.0));
        }
        if i == 1 {
            ui.jump_scroll(top_id("s"), vec2(0.0, 9000000.0));
        }
        edge_frame(&mut ui, Vec::new(), 0.007, |ui| {
            ui.col(style().key("s").h(100.0).scroll_y(true), |ui| ui.block(style().h(10000000.0)));
        });
    }
    assert!(edge_kept(&ui, "s").scroll.y == 9000100.0 && !ui.awake);
}

#[test]
fn a_node_on_a_curve_goes_on_from_where_a_gesture_let_go_of_it() {
    let mut ui = new_ui();
    let slow = Motion::Ease { secs: 1.0, x1: 0.3, y1: 0.3, x2: 0.7, y2: 0.7 };
    let mut x = 0.0;
    for i in 0..32 {
        let to = if i == 0 { 0.0 } else { 1000.0 };
        edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
            ui.col(sized("a", 9.0, 9.0).motion(slow).x(to), |ui| {
                if i > 20 && i < 31 {
                    ui.drive_node_with(Grip::MoveX, 20.0, 0.0);
                }
            });
        });
        x = channel(&ui, "a", Channel::MoveX);
    }
    assert!((20.0..60.0).contains(&x));
}

#[test]
fn a_node_that_was_let_go_of_goes_to_its_newest_place() {
    let mut ui = new_ui();
    let mut before: f32 = 0.0;
    let mut most: f32 = 0.0;
    for i in 0..200 {
        let to = match i {
            0..4 => 0.0,
            4 => 100.0,
            _ => 300.0,
        };
        edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
            ui.col(sized("a", 9.0, 9.0).x(to), |ui| {
                if i > 1 && i < 6 {
                    ui.drive_node_with(Grip::MoveX, 20.0, 0.0);
                }
            });
        });
        let x = channel(&ui, "a", Channel::MoveX);
        most = most.max((x - before).abs());
        before = x;
    }
    assert!(before == 300.0 && most < 80.0);
}

#[test]
fn what_doesnt_scroll_any_more_is_at_its_start() {
    let mut ui = new_ui();
    for i in 0..4 {
        if i == 1 {
            ui.jump_scroll(top_id("s"), vec2(0.0, 50.0));
        }
        edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
            ui.col(style().key("s").h(100.0).scroll_y(i < 3), |ui| ui.block(style().key("in").h(300.0)));
        });
        if i == 2 {
            assert_eq!(edge_kept(&ui, "in").shown.y, -50.0);
        }
    }
    assert_eq!(edge_kept(&ui, "in").shown.y, 0.0);
}

#[test]
fn whats_scaled_to_nothing_isnt_there_for_the_pointer() {
    let mut ui = new_ui();
    let mut below = false;
    let mut above = false;
    for events in [Vec::new(), vec![press_at(20.0, 20.0, 1)], vec![release_at(20.0, 20.0)]] {
        edge_frame(&mut ui, events, 0.016, |ui| {
            ui.stack(style().w(100.0).h(100.0), |ui| {
                ui.col(style().key("below").fill(), |ui| below |= ui.clicked());
                ui.col(style().key("above").fill().scale(0.0), |ui| {
                    ui.col(style().fill(), |ui| above |= ui.clicked());
                });
            });
        });
    }
    assert!(below && !above);
}

#[test]
fn two_buttons_with_one_label_can_be_pressed_while_something_appears_before_them() {
    let mut ui = new_ui();
    let mut clicks = 0;
    let events = [Vec::new(), vec![press_at(10.0, 80.0, 1)], vec![release_at(10.0, 80.0)]];
    for (i, events) in events.into_iter().enumerate() {
        edge_frame(&mut ui, events, 0.016, |ui| {
            ui.row(style().h(20.0), |ui| {
                if i > 0 {
                    ui.text("held", style());
                }
            });
            for n in 0..2 {
                ui.col(style().label("Delete").pressable(true).h(40.0), |ui| {
                    if ui.clicked() {
                        clicks += n + 1;
                    }
                });
            }
        });
    }
    assert_eq!(clicks, 2);
}

#[test]
fn a_label_stands_for_whats_inside_in_the_names_of_whats_around_it_too() {
    let mut ui = new_ui();
    edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
        ui.row(style().key("item").role(Role::ListItem), |ui| {
            ui.text("Mail", style());
            ui.col(style().role(Role::Button).label("Delete").pressable(true), |ui| ui.text("x", style()));
            ui.text("new", style());
        });
    });
    assert_eq!(kit_sem(&ui, Role::ListItem, "Mail Delete new", 0).depth, 1);
}

#[test]
fn cells_may_span_all_columns_there_can_be_however_many_fit() {
    let mut ui = new_ui();
    edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
        ui.grid(style().col_min(100.0).w(350.0), |ui| {
            ui.block(style().key("a").span(u32::MAX).h(10.0));
            ui.block(style().key("b").span(u32::MAX).h(10.0));
        });
    });
    assert_eq!(edge_kept(&ui, "b").shown, rect(0.0, 10.0, 350.0, 10.0));
}

#[test]
fn an_endless_radius_is_reached_and_lets_the_app_rest() {
    let mut ui = new_ui();
    for i in 0..100 {
        let radius = if i == 0 { 4.0 } else { f32::INFINITY };
        edge_frame(&mut ui, Vec::new(), 0.016, |ui| ui.block(style().key("a").h(10.0).radius(radius)));
        assert!(!channel(&ui, "a", Channel::Radius).is_nan());
    }
    assert!(!ui.awake);
}

#[test]
fn leaving_doesnt_wait_for_the_delay_of_an_entry() {
    let mut ui = new_ui();
    for i in 0..60 {
        edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
            if i == 1 || i == 2 {
                let looks = style().enter(look().opacity(0.5)).exit(look().opacity(0.0));
                ui.block(looks.key("a").h(10.0).delay(5.0));
            }
        });
    }
    assert!(ui.nodes.len() == 1 && !ui.awake);
}

#[test]
fn how_far_something_was_dragged_is_still_known_when_its_declared_again_or_the_pointer_rests() {
    let mut ui = new_ui();
    let mut seen = Vec2::DEFAULT;
    let events = [Vec::new(), vec![press_at(10.0, 10.0, 1)], vec![Event::Move(vec2(40.0, 10.0))], Vec::new()];
    for events in events {
        edge_frame(&mut ui, events, 0.016, |ui| ui.col(sized("a", 50.0, 50.0), |ui| seen = ui.drag_total()));
    }
    assert_eq!(seen, vec2(30.0, 0.0));
}

/// Each one is as wide as the one before was laid out, so they need a pass each. Says how wide the last one is.
fn chained(ui: &mut Ui, wide: &mut bool) -> f32 {
    let mut w = 0.0;
    let first = if *wide { 90.0 } else { 50.0 };
    ui.col(sized("a", first, 50.0).motion(Motion::None), |ui| {
        if ui.clicked() {
            *wide = true;
        }
        w = ui.laid().w;
    });
    for key in ["b", "c"] {
        ui.col(sized(key, w, 5.0).motion(Motion::None), |ui| w = ui.laid().w);
    }
    w
}

#[test]
fn what_depends_on_places_through_more_than_a_frame_can_work_out_is_right_in_the_next_one() {
    let mut ui = new_ui();
    let mut wide = false;
    let mut w = 0.0;
    for _ in 0..3 {
        edge_frame(&mut ui, vec![Event::Move(vec2(10.0, 10.0))], 0.016, |ui| w = chained(ui, &mut wide));
    }
    assert_eq!(w, 50.0);
    edge_frame(&mut ui, vec![press_at(10.0, 10.0, 1)], 0.016, |ui| w = chained(ui, &mut wide));
    edge_frame(&mut ui, vec![release_at(10.0, 10.0)], 0.016, |ui| w = chained(ui, &mut wide));
    for _ in 0..5 {
        if ui.awake {
            edge_frame(&mut ui, Vec::new(), 0.016, |ui| w = chained(ui, &mut wide));
        }
    }
    assert!(wide && w == 90.0 && !ui.awake);
}

#[test]
fn places_that_never_settle_dont_keep_the_app_awake() {
    let mut ui = new_ui();
    for _ in 0..4 {
        edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
            ui.col(style().key("b").motion(Motion::None), |ui| {
                let h = ui.laid().h + 10.0;
                ui.block(style().h(h).motion(Motion::None));
            });
        });
    }
    assert!(!ui.awake);
}

#[test]
fn nothing_is_hovered_once_the_pointer_left_also_when_something_is_turned() {
    let mut ui = new_ui();
    let mut on = false;
    for (event, expected) in [(Event::Move(vec2(5.0, 5.0)), true), (Event::Leave, false)] {
        edge_frame(&mut ui, vec![event], 0.016, |ui| {
            let under = sized("a", 90.0, 90.0).place(Place::Absolute).left(-20.0).top(-20.0);
            ui.col(under, |ui| on = ui.hovered());
            ui.block(sized("arrow", 9.0, 9.0).place(Place::Absolute).left(300.0).rotate(0.25));
        });
        assert_eq!(on, expected);
    }
}

#[test]
fn a_grid_of_tiny_columns_has_a_limit() {
    let mut ui = new_ui();
    edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
        ui.grid(style().col_min(0.0).w(100000000.0), |ui| ui.block(style().key("a").h(10.0)));
    });
    assert_eq!(edge_kept(&ui, "a").shown.w, 100000.0);
}

/// A box that's 100 further right when `on`, and 10 more while the pointer is on what `on` puts under it.
fn shoved(ui: &mut Ui, on: bool) {
    let mut over = false;
    if on {
        ui.col(sized("cover", 50.0, 50.0).place(Place::Absolute).z(1), |ui| over = ui.hovered());
    }
    let left = (if on { 100.0 } else { 0.0 }) + (if over { 10.0 } else { 0.0 });
    ui.block(sized("a", 9.0, 9.0).place(Place::Absolute).left(left));
}

#[test]
fn a_place_that_changes_in_two_passes_of_one_frame_is_still_reached_by_moving() {
    let mut ui = new_ui();
    for i in 0..3 {
        edge_frame(&mut ui, vec![Event::Move(vec2(5.0, 5.0))], 0.016, |ui| shoved(ui, i == 2));
    }
    let k = edge_kept(&ui, "a");
    assert!(k.laid.x == 110.0 && k.shown.x > 0.0 && k.shown.x < 60.0);
}

#[test]
fn a_close_that_comes_in_a_later_pass_isnt_lost() {
    let mut ui = new_ui();
    edge_frame(&mut ui, Vec::new(), 0.016, |_| {});
    ui.begin(Vec::new(), 0.1);
    ui.declare_again();
    ui.begin(vec![Event::Close], 0.1);
    for _ in 0..3 {
        assert!(ui.close_requested());
    }
    ui.begin(Vec::new(), 0.1);
    assert!(!ui.close_requested());
}

#[test]
fn what_has_the_focus_gets_no_keys_while_its_disabled() {
    let mut ui = new_ui();
    let mut ups = 0;
    for i in 0..3 {
        if i == 0 {
            ui.set_focus(top_id("a"));
        }
        let events = if i > 0 { vec![type_key(Key::Up, Mods::DEFAULT)] } else { Vec::new() };
        edge_frame(&mut ui, events, 0.016, |ui| {
            ui.col(style().key("a").focusable(true).disabled(i > 0), |ui| {
                if ui.key(Key::Up) {
                    ups += 1;
                }
            });
        });
    }
    assert_eq!(ups, 0);
}

#[test]
fn a_node_that_returns_in_the_moment_its_exit_is_over_can_be_seen() {
    // How many frames an exit takes doesn't matter, one of these is right after its end
    for gone in 1..40 {
        let mut ui = new_ui();
        for i in 0..80 {
            edge_frame(&mut ui, Vec::new(), 0.016, |ui| {
                if i == 0 || i > gone {
                    ui.block(style().key("a").h(10.0).exit(look().x(50.0)));
                }
            });
        }
        assert_eq!(channel(&ui, "a", Channel::Opacity), 1.0);
    }
}
