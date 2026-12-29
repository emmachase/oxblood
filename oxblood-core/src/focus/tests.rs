use std::rc::Rc;

use crate::{test_support::*, *};

fn new_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

fn focus_key(ui: &Ui) -> &str {
    let n = ui.find_node(ui.focus);
    if n == NIL { "none" } else { &ui.nodes[n as usize].style.key }
}

fn plain(key: Key) -> Event {
    type_key(key, Mods::DEFAULT)
}

fn button(ui: &mut Ui, key: &str, x: f32, y: f32) -> bool {
    test_button(ui, key, x, y, 40.0, 20.0)
}

/// One key per frame, and the focus after each.
fn walk_focus(ui: &mut Ui, keys: Vec<Event>, mut view: impl FnMut(&mut Ui)) -> String {
    let mut out = String::new();
    frame_of(ui, vec![], 0.0, &mut view);
    for e in keys {
        frame_of(ui, vec![e], 0.0, &mut view);
        out += focus_key(ui);
        out.push(' ');
    }
    out
}

#[test]
fn tab_goes_through_the_tree_and_around_and_passes_whats_disabled() {
    let mut ui = new_ui();
    let tab = plain(Key::Tab);
    let back = type_key(Key::Tab, WITH_SHIFT);
    let keys = vec![tab.clone(), tab.clone(), tab.clone(), tab, back.clone(), back];
    let seen = walk_focus(&mut ui, keys, |ui| {
        button(ui, "a", 0.0, 0.0);
        ui.row(style().key("off").disabled(true), |ui| {
            button(ui, "no", 0.0, 0.0);
        });
        ui.row(style().key("box"), |ui| {
            button(ui, "b", 0.0, 0.0);
        });
        // `z` is only for painting
        ui.row(style().key("low").z(-1), |ui| {
            button(ui, "c", 0.0, 0.0);
        });
    });
    assert_eq!(seen, "a b c a c b ");
    assert!(ui.focus_shown);
    // The pointer moves it without showing it
    let mut ui2 = new_ui();
    walk_focus(&mut ui2, vec![press_at(5.0, 5.0, 1)], |ui| {
        button(ui, "a", 0.0, 0.0);
    });
    assert!(focus_key(&ui2) == "a" && !ui2.focus_shown);
}

#[test]
fn tab_stays_inside_the_topmost_modal_node_and_the_focus_goes_back_to_what_opened_it() {
    let mut ui = new_ui();
    let mut open = false;
    let mut inner = false;
    let mut seen = String::new();
    let tab = plain(Key::Tab);
    let events = [
        vec![],
        vec![tab.clone()],
        vec![tab.clone()],
        vec![plain(Key::Enter)],
        vec![tab.clone()],
        vec![tab.clone()],
        vec![type_key(Key::Tab, WITH_SHIFT)],
        vec![plain(Key::Enter)],
        vec![tab],
        vec![plain(Key::Escape)],
        vec![plain(Key::Escape)],
    ];
    for batch in events {
        frame_of(&mut ui, batch, 0.0, |ui| {
            button(ui, "a", 0.0, 0.0);
            if button(ui, "b", 50.0, 0.0) {
                open = true;
            }
            if open {
                ui.col(style().key("dialog").place(Place::Center).modal(true), |ui| {
                    if ui.dismissed() {
                        open = false;
                    }
                    button(ui, "d1", 0.0, 0.0);
                    if button(ui, "d2", 0.0, 0.0) {
                        inner = true;
                    }
                    if inner {
                        ui.col(style().key("sure").place(Place::Center).modal(true), |ui| {
                            if ui.dismissed() {
                                inner = false;
                            }
                            button(ui, "yes", 0.0, 0.0);
                        });
                    }
                });
            }
            button(ui, "z", 0.0, 0.0);
        });
        seen += focus_key(&ui);
        seen.push(' ');
    }
    // Enter on d2 opens the second, Escape closes one at a time
    assert_eq!(seen, "none a b d1 d2 d1 d2 yes yes d2 b ");
    assert!(ui.focus_shown);
}

#[test]
fn both_popovers_closing_at_once_give_the_focus_back_to_the_first_opener() {
    let mut ui = new_ui();
    let mut depth = 0;
    for (i, focus) in ["none", "item", "deep", "deep", "open"].into_iter().enumerate() {
        let events = if i == 1 { vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0)] } else { vec![] };
        if i == 2 {
            depth = 2;
        }
        if i == 4 {
            depth = 0;
        }
        frame_of(&mut ui, events, 0.0, |ui| {
            if button(ui, "open", 0.0, 0.0) {
                depth = 1;
            }
            if depth >= 1 {
                ui.col(style().key("menu").place(Place::Below), |ui| {
                    button(ui, "item", 100.0, 0.0);
                    if i == 1 {
                        ui.set_focus(id_of(ui.id(), b"item"));
                    }
                    if depth >= 2 {
                        ui.col(style().key("sub").place(Place::RightOf), |ui| {
                            button(ui, "deep", 200.0, 0.0);
                            if i == 2 {
                                ui.set_focus(id_of(ui.id(), b"deep"));
                            }
                        });
                    }
                });
            }
        });
        assert_eq!(focus_key(&ui), focus);
    }
    // It was opened with the pointer
    assert!(!ui.focus_shown);
}

#[test]
fn arrows_move_inside_a_group_and_tab_goes_past_it_and_back_to_where_it_was() {
    let mut ui = new_ui();
    let keys = vec![
        plain(Key::Tab),
        plain(Key::Tab),
        plain(Key::Right),
        plain(Key::Right),
        plain(Key::Right),
        plain(Key::Down),
        plain(Key::Left),
        plain(Key::Tab),
        type_key(Key::Tab, WITH_SHIFT),
        plain(Key::Home),
        plain(Key::End),
    ];
    let seen = walk_focus(&mut ui, keys, |ui| {
        button(ui, "a", 0.0, 0.0);
        ui.row(style().key("tabs").arrows(Arrows::X), |ui| {
            for key in ["t1", "t2", "t3"] {
                button(ui, key, 0.0, 0.0);
            }
        });
        button(ui, "z", 0.0, 0.0);
    });
    assert_eq!(seen, "a t1 t2 t3 t3 t3 t2 z t2 t1 t3 ");
}

#[test]
fn in_a_grid_up_and_down_stay_in_the_column() {
    let mut ui = new_ui();
    let keys = [Key::Tab, Key::Right, Key::Down, Key::Down, Key::Up, Key::Left, Key::Up];
    let seen = walk_focus(&mut ui, keys.map(plain).into(), |ui| {
        ui.grid(style().key("grid").arrows(Arrows::Both), |ui| {
            for i in 0..6 {
                button(ui, &i.to_string(), (i % 3) as f32 * 50.0, (i / 3) as f32 * 30.0);
            }
        });
    });
    assert_eq!(seen, "0 1 4 4 1 0 0 ");
}

#[test]
fn when_the_node_with_the_focus_goes_away_the_next_one_beside_it_gets_it() {
    let mut ui = new_ui();
    let mut seen = String::new();
    for (step, rows) in [&["1", "2", "3"][..], &["1", "2", "3"], &["1", "3"], &["1"]].into_iter().enumerate() {
        if step == 1 {
            ui.set_focus(top_id("2"));
        }
        frame_of(&mut ui, vec![], 0.0, |ui| {
            for r in rows {
                button(ui, r, 0.0, 0.0);
            }
            ui.row(style().key("foot"), |ui| {
                button(ui, "ok", 0.0, 0.0);
            });
        });
        seen += focus_key(&ui);
        seen.push(' ');
    }
    assert_eq!(seen, "none 2 3 1 ");
}

#[test]
fn enter_and_space_press_what_has_the_focus_holding_them_doesnt_press_again() {
    let mut ui = new_ui();
    let mut clicks = 0;
    let batches = [
        vec![],
        vec![plain(Key::Enter)],
        vec![plain(Key::Space), Event::Text(" ".into())],
        vec![Event::KeyDown { key: Key::Enter, mods: Mods::DEFAULT, repeat: true }],
        vec![type_key(Key::Enter, WITH_CTRL)],
    ];
    for batch in batches {
        frame_of(&mut ui, batch, 0.0, |ui| {
            ui.set_focus(top_id("a"));
            if button(ui, "a", 0.0, 0.0) {
                clicks += 1;
            }
        });
    }
    assert_eq!(clicks, 2);
}

#[test]
fn a_press_on_nothing_takes_the_focus_away_keep_focus_leaves_it() {
    let mut ui = new_ui();
    let keys = vec![press_at(5.0, 5.0, 1), press_at(55.0, 5.0, 1), press_at(105.0, 5.0, 1), press_at(300.0, 300.0, 1)];
    let seen = walk_focus(&mut ui, keys, |ui| {
        button(ui, "field", 0.0, 0.0);
        let bold = style().key("bold").left(50.0).top(0.0).w(40.0).h(20.0);
        ui.block(bold.pressable(true).focusable(true).keep_focus(true));
        ui.row(style().key("tool").left(100.0).top(0.0).w(40.0).h(20.0), |ui| {
            ui.clicked();
        });
    });
    assert_eq!(seen, "field field field none ");
}

#[test]
fn shortcuts_go_to_the_innermost_node_around_the_focus_a_text_field_keeps_its_own() {
    let mut ui = new_ui();
    let mut log = String::new();
    let batches = [
        vec![],
        vec![type_key(Key::S, WITH_CTRL)],
        vec![press_at(5.0, 5.0, 1)],
        vec![type_key(Key::S, WITH_CTRL)],
        vec![plain(Key::Delete)],
        vec![press_at(105.0, 5.0, 1)],
        vec![plain(Key::Delete)],
        vec![type_key(Key::S, WITH_CTRL)],
        vec![type_key(Key::S, Mods { super_key: true, ..Mods::DEFAULT })],
        vec![type_key(Key::S, Mods { ctrl: true, shift: true, ..Mods::DEFAULT })],
    ];
    for batch in batches {
        frame_of(&mut ui, batch, 0.0, |ui| {
            if ui.shortcut("Ctrl+S") {
                log += "all ";
            }
            if ui.shortcut("Delete") {
                log += "delete ";
            }
            ui.col(style().key("pane"), |ui| {
                if ui.shortcut("ctrl+s") {
                    log += "pane ";
                }
                button(ui, "a", 0.0, 0.0);
            });
            ui.start(style().key("field").left(100.0).top(0.0).w(40.0).h(20.0).focusable(true));
            for e in ui.take_keys(false, false) {
                if matches!(e, Event::KeyDown { .. }) {
                    log += "field ";
                }
            }
            ui.shut();
        });
    }
    // Without a focus the topmost one, which is the later one. What nobody wants is left to the field.
    assert_eq!(log, "pane pane delete field all all field ");
}

#[test]
fn shortcuts_behind_something_modal_are_off() {
    let mut ui = new_ui();
    let mut log = String::new();
    for batch in [vec![], vec![type_key(Key::S, WITH_CTRL)], vec![plain(Key::F2)]] {
        frame_of(&mut ui, batch, 0.0, |ui| {
            if ui.shortcut("Ctrl+S") {
                log += "behind ";
            }
            ui.col(style().key("dialog").place(Place::Center).modal(true), |ui| {
                if ui.shortcut("F2") {
                    log += "dialog ";
                }
            });
        });
    }
    assert_eq!(log, "dialog ");
}

#[test]
fn shortcuts_are_read_from_text() {
    let read = |text: &str, key: Key, mods: Mods| assert_eq!(Shortcut::parse(text), Some(Shortcut { key, mods }));
    read("Ctrl+Shift+S", Key::S, Mods { ctrl: true, shift: true, ..Mods::DEFAULT });
    read("alt + f12", Key::F12, Mods { alt: true, ..Mods::DEFAULT });
    read("Win+-", Key::Minus, Mods { super_key: true, ..Mods::DEFAULT });
    read("7", Key::D7, Mods::DEFAULT);
    read("PageDown", Key::PageDown, Mods::DEFAULT);
    for bad in ["", "Ctrl+", "Crtl+S", "F13", "Ctrl+Nope", "+"] {
        assert_eq!(Shortcut::parse(bad), None);
    }
}

#[test]
fn a_slider_reads_arrows_when_it_has_the_focus() {
    let mut ui = new_ui();
    let mut value = 0;
    for batch in [vec![], vec![plain(Key::Right)], vec![plain(Key::Right), plain(Key::Left), plain(Key::Right)]] {
        let mut events = batch;
        loop {
            frame_of(&mut ui, std::mem::take(&mut events), 0.0, |ui| {
                ui.set_focus(top_id("slider"));
                ui.row(style().key("slider").focusable(true), |ui| {
                    if ui.key(Key::Right) {
                        value += 1;
                    }
                    if ui.key(Key::Left) {
                        value -= 1;
                    }
                });
            });
            if !ui.awake {
                break;
            }
        }
    }
    assert_eq!(value, 2);
}
