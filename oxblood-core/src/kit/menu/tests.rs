use crate::{test_support::*, *};

defaults! {
    struct MenuApp {
        log: String = String::new(),
        grid: bool = false,
    }
}

fn menu_things(app: &mut MenuApp, ui: &mut Ui) {
    if ui.menu_item("Copy", MenuItem::DEFAULT.keys("Ctrl+C")) {
        app.log.push_str("copy ")
    }
    if ui.menu_item("Paste", MenuItem::DEFAULT.disabled(true).keys("Ctrl+V")) {
        app.log.push_str("paste ")
    }
    ui.menu_check("Show grid", &mut app.grid, MenuItem::DEFAULT);
    ui.menu_line();
    ui.submenu("Export", MenuItem::DEFAULT, |ui| {
        if ui.menu_item("PNG", MenuItem::DEFAULT) {
            app.log.push_str("png ")
        }
        if ui.menu_item("PDF", MenuItem::DEFAULT.keys("Ctrl+P")) {
            app.log.push_str("pdf ")
        }
        ui.submenu("More", MenuItem::DEFAULT, |ui| {
            if ui.menu_item("SVG", MenuItem::DEFAULT) {
                app.log.push_str("svg ")
            }
        });
    });
    if ui.menu_item("Close", MenuItem::DEFAULT) {
        app.log.push_str("close ")
    }
}

fn menu_view(app: &mut MenuApp, ui: &mut Ui) {
    ui.col(style().pad(20.0).gap(10.0).align(Align::Start).w(Len::Fill).h(Len::Fill), |ui| {
        if float_button(ui, "before") {
            app.log.push_str("before ")
        }
        ui.menu_button("Options", style(), |ui| menu_things(app, ui));
    });
}

fn menu_open_by_pointer(ui: &mut Ui, app: &mut MenuApp, now: &mut f64) {
    float_go(ui, vec![], now, |ui| menu_view(app, ui));
    let at = float_mid(ui, "Options");
    float_go(ui, float_click(at), now, |ui| menu_view(app, ui));
    assert!(float_there(ui, "Copy"));
}

#[test]
fn a_menu_opens_with_a_click_and_closes_with_the_choice() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    menu_open_by_pointer(&mut ui, &mut app, &mut now);
    // Nothing is chosen in advance with the pointer
    assert!(ui.nodes[ui.find_node(ui.focus) as usize].style.role == Role::Menu);
    let at = float_mid(&ui, "Close");
    float_go(&mut ui, vec![Event::Move(at)], &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_focus(&ui) == "Close");
    let t = ui.theme;
    assert!(ui.nodes[float_node(&ui, "Close") as usize].style.bg.pack() == t.hover.pack());
    float_go(&mut ui, float_click(at), &mut now, |ui| menu_view(&mut app, ui));
    assert!(app.log == "close " && !float_there(&ui, "Copy"));
    assert!(float_focus(&ui) == "Options");
    // A disabled one does nothing and leaves it open
    menu_open_by_pointer(&mut ui, &mut app, &mut now);
    let events = float_click(float_mid(&ui, "Paste"));
    float_go(&mut ui, events, &mut now, |ui| menu_view(&mut app, ui));
    assert!(app.log == "close " && float_there(&ui, "Copy"));
    // Next to the menu, and on a button: only closes it
    let events = float_click(float_mid(&ui, "before"));
    float_go(&mut ui, events, &mut now, |ui| menu_view(&mut app, ui));
    assert!(app.log == "close " && !float_there(&ui, "Copy"));
}

#[test]
fn arrow_keys_go_through_a_menu_around_its_ends_and_into_submenus() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| menu_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::Tab), float_tap(Key::Space)], &mut now, |ui| {
        menu_view(&mut app, ui)
    });
    assert!(float_focus(&ui) == "Copy");
    let steps = [
        (Key::Down, "Show grid"),
        (Key::Down, "Export"),
        (Key::Down, "Close"),
        (Key::Down, "Copy"),
        (Key::Up, "Close"),
        (Key::Home, "Copy"),
        (Key::End, "Close"),
        (Key::Up, "Export"),
        (Key::Right, "PNG"),
        (Key::Up, "More"),
        (Key::Right, "SVG"),
        (Key::Left, "More"),
        (Key::Escape, "Export"),
    ];
    for i in 0..steps.len() {
        float_go(&mut ui, vec![float_tap(steps[i].0)], &mut now, |ui| menu_view(&mut app, ui));
        assert!(float_focus(&ui) == steps[i].1);
    }
    assert!(!float_there(&ui, "PNG") && float_there(&ui, "Copy"));
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_focus(&ui) == "PNG");
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| menu_view(&mut app, ui));
    assert!(app.log == "png " && !float_there(&ui, "Copy") && float_focus(&ui) == "Options");
    // Alt+Down opens it as well, Escape closes all of it from the first menu
    float_go(&mut ui, vec![float_key(Key::Down, Mods { alt: true, ..Mods::DEFAULT })], &mut now, |ui| {
        menu_view(&mut app, ui)
    });
    assert!(float_focus(&ui) == "Copy");
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| menu_view(&mut app, ui));
    assert!(!float_there(&ui, "Copy") && float_focus(&ui) == "Options");
}

#[test]
fn typing_finds_an_item_and_items_are_switched_on() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    menu_open_by_pointer(&mut ui, &mut app, &mut now);
    assert!(!(ui.semantics().iter().any(|s| s.role == Role::Image && s.parent != NIL && s.depth == 0)));
    float_go(&mut ui, vec![float_tap(Key::S), Event::Text("s".into())], &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_focus(&ui) == "Show grid");
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| menu_view(&mut app, ui));
    assert!(app.grid);
    menu_open_by_pointer(&mut ui, &mut app, &mut now);
    let n = float_node(&ui, "Show grid");
    let said = ui.said.iter().position(|s| s.node == n);
    assert!(said.is_some_and(|i| ui.said[i].meaning.checked == Checked::On));
    // "c" twice goes on to the next, "cl" finds it at once
    float_go(
        &mut ui,
        vec![float_tap(Key::C), Event::Text("c".into()), float_tap(Key::C), Event::Text("c".into())],
        &mut now,
        |ui| menu_view(&mut app, ui),
    );
    assert!(float_focus(&ui) == "Close");
}

#[test]
fn keys_of_items_work_while_the_menu_is_closed_if_the_focus_is_where_it_belongs() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    let ctrl = Mods { ctrl: true, ..Mods::DEFAULT };
    float_go(&mut ui, vec![], &mut now, |ui| menu_view(&mut app, ui));
    float_go(&mut ui, vec![float_key(Key::C, ctrl)], &mut now, |ui| menu_view(&mut app, ui));
    assert!(app.log.is_empty());
    ui.set_focus(ui.nodes[float_node(&ui, "Options") as usize].id);
    float_go(&mut ui, vec![], &mut now, |ui| menu_view(&mut app, ui));
    float_go(
        &mut ui,
        vec![float_key(Key::C, ctrl), float_key(Key::V, ctrl), float_key(Key::P, ctrl)],
        &mut now,
        |ui| menu_view(&mut app, ui),
    );
    assert!(app.log == "copy pdf ");
    // Nothing but the box for them was declared
    assert!(!float_there(&ui, "Copy") && float_there(&ui, "keys"));
    // Open, they choose and close
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_there(&ui, "Copy"));
    float_go(&mut ui, vec![float_key(Key::C, ctrl)], &mut now, |ui| menu_view(&mut app, ui));
    assert!(app.log == "copy pdf copy " && !float_there(&ui, "Copy"));
}

#[test]
fn submenus_open_after_a_moment_under_the_pointer_and_forgive_a_diagonal_way() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    menu_open_by_pointer(&mut ui, &mut app, &mut now);
    let export = float_mid(&ui, "Export");
    float_step(&mut ui, vec![Event::Move(export)], 0.016, &mut now, |ui| menu_view(&mut app, ui));
    assert!(!float_there(&ui, "PNG") && ui.wake_at < now + 0.13);
    float_after(&mut ui, 0.2, &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_there(&ui, "PNG"));
    float_go(&mut ui, vec![], &mut now, |ui| menu_view(&mut app, ui));
    // The focus stays in the first menu
    assert!(float_focus(&ui) == "Export");
    let last = float_box(&ui, "More");
    let close = float_box(&ui, "Close");
    // Down and to the right, over "Close"
    let way = vec2(close.right() - 12.0, close.y + 6.0);
    let from = vec2(close.right() - 30.0, export.y);
    float_step(&mut ui, vec![Event::Move(from)], 0.016, &mut now, |ui| menu_view(&mut app, ui));
    float_step(&mut ui, vec![Event::Move(way)], 0.016, &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_there(&ui, "PNG") && float_focus(&ui) == "Export");
    float_step(&mut ui, vec![Event::Move(last.center())], 0.016, &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_there(&ui, "PNG") && float_focus(&ui) == "More");
    // Staying there means it's wanted
    float_step(&mut ui, vec![Event::Move(from)], 0.016, &mut now, |ui| menu_view(&mut app, ui));
    float_step(&mut ui, vec![Event::Move(way)], 0.016, &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_there(&ui, "PNG") && ui.wake_at < now + 0.31);
    float_after(&mut ui, 0.35, &mut now, |ui| menu_view(&mut app, ui));
    assert!(!float_there(&ui, "PNG"));
    // Straight down closes it at once
    float_step(&mut ui, vec![Event::Move(export)], 0.016, &mut now, |ui| menu_view(&mut app, ui));
    float_after(&mut ui, 0.2, &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_there(&ui, "PNG"));
    float_step(&mut ui, vec![Event::Move(vec2(export.x - 60.0, close.y + 14.0))], 0.016, &mut now, |ui| {
        menu_view(&mut app, ui)
    });
    assert!(!float_there(&ui, "PNG") && float_focus(&ui) == "Close");
}

#[test]
fn choosing_in_a_submenu_closes_all_of_them() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    menu_open_by_pointer(&mut ui, &mut app, &mut now);
    // A click doesn't wait
    let events = float_click(float_mid(&ui, "Export"));
    float_go(&mut ui, events, &mut now, |ui| menu_view(&mut app, ui));
    assert!(float_there(&ui, "PNG"));
    let events = float_click(float_mid(&ui, "PDF"));
    float_go(&mut ui, events, &mut now, |ui| menu_view(&mut app, ui));
    assert!(app.log == "pdf " && !float_there(&ui, "Copy") && !float_there(&ui, "PDF"));
}

fn context_view(app: &mut MenuApp, ui: &mut Ui) {
    ui.col(style().key("page").w(Len::Fill).h(Len::Fill), |ui| {
        float_button(ui, "thing");
        ui.context_menu(Popover::DEFAULT, |ui| menu_things(app, ui));
    });
}

#[test]
fn a_context_menu_opens_at_the_pointer_on_the_other_side_of_it_near_the_edge_and_by_key() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| context_view(&mut app, ui));
    float_go(&mut ui, float_right(vec2(300.0, 200.0)), &mut now, |ui| context_view(&mut app, ui));
    let r = float_box(&ui, "menu");
    // 4 points of offset below
    assert!(r.x == 300.0 && r.y == 204.0);
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| context_view(&mut app, ui));
    assert!(!float_there(&ui, "menu"));
    float_go(&mut ui, float_right(vec2(780.0, 580.0)), &mut now, |ui| context_view(&mut app, ui));
    let far = float_box(&ui, "menu");
    assert!(far.right() == 780.0 && far.bottom() == 576.0);
    float_go(
        &mut ui,
        vec![float_tap(Key::Escape), float_tap(Key::Tab), float_key(Key::F10, Mods { shift: true, ..Mods::DEFAULT })],
        &mut now,
        |ui| context_view(&mut app, ui),
    );
    let near = float_box(&ui, "menu");
    assert!(near.x == 8.0 && near.y == 34.0 && float_focus(&ui) == "Copy");
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| context_view(&mut app, ui));
    assert!(app.log == "copy " && float_focus(&ui) == "thing");
}

#[test]
fn an_item_of_a_context_menu_copies_the_text_thats_selected() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut copied = String::new();
    // Two presses on the word at the top left, then the menu, then its item
    for step in 0..4 {
        let events = match step {
            0 => vec![],
            1 => vec![press_at(3.0, 5.0, 2), release_at(3.0, 5.0)],
            2 => float_right(vec2(3.0, 5.0)),
            _ => float_click(float_mid(&ui, "Copy")),
        };
        float_go(&mut ui, events, &mut now, |ui| {
            ui.col(style().key("page").w(Len::Fill).h(Len::Fill).selectable(true), |ui| {
                ui.text("some words", style());
                ui.context_menu(Popover::DEFAULT, |ui| {
                    if ui.menu_item("Copy", MenuItem::DEFAULT.disabled(!ui.has_selected_text())) {
                        copied.push_str(&format!("{} ", ui.copy_selected()))
                    }
                });
            });
        });
        assert!(ui.selected_text() == (if step == 0 { "" } else { "some" }));
    }
    assert!(copied == "true ");
}

fn bar_view(app: &mut MenuApp, ui: &mut Ui) {
    ui.col(style().w(Len::Fill).h(Len::Fill), |ui| {
        ui.menu_bar(style(), |ui| {
            ui.bar_menu("File", style(), |ui| {
                if ui.menu_item("Save", MenuItem::DEFAULT.keys("Ctrl+S")) {
                    app.log.push_str("save ")
                }
                ui.submenu("Recent", MenuItem::DEFAULT, |ui| {
                    if ui.menu_item("One", MenuItem::DEFAULT) {
                        app.log.push_str("one ")
                    }
                });
            });
            ui.bar_menu("Edit", style(), |ui| {
                if ui.menu_item("Undo", MenuItem::DEFAULT.keys("Ctrl+Z")) {
                    app.log.push_str("undo ")
                }
            });
            ui.bar_menu("Find", style(), |ui| {
                if ui.menu_item("Next", MenuItem::DEFAULT.keys("F3")) {
                    app.log.push_str("next ")
                }
            });
        });
        float_button(ui, "page");
    });
}

const ALT_HELD: Mods = Mods { alt: true, ..Mods::DEFAULT };

#[test]
fn a_menu_bar_goes_on_to_the_next_menu_by_pointer_and_arrows() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| bar_view(&mut app, ui));
    ui.set_focus(ui.nodes[float_node(&ui, "page") as usize].id);
    float_go(&mut ui, vec![], &mut now, |ui| bar_view(&mut app, ui));
    let file = float_mid(&ui, "File");
    let edit = float_mid(&ui, "Edit");
    // Hovering alone opens nothing, pressing does before the button is up
    float_go(&mut ui, vec![Event::Move(file)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(!float_there(&ui, "Save"));
    float_go(&mut ui, vec![float_press(file)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_there(&ui, "Save"));
    float_go(&mut ui, vec![float_release(file)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_there(&ui, "Save"));
    float_go(&mut ui, vec![Event::Move(edit)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(!float_there(&ui, "Save") && float_there(&ui, "Undo"));
    float_go(&mut ui, vec![float_tap(Key::Right)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "Next");
    float_go(&mut ui, vec![float_tap(Key::Right)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "Save");
    // Into the submenu first, and back out of it before the bar gets Left
    float_go(&mut ui, vec![float_tap(Key::Down), float_tap(Key::Right)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "One");
    float_go(&mut ui, vec![float_tap(Key::Left)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "Recent");
    float_go(&mut ui, vec![float_tap(Key::Left)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "Next");
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(app.log == "next " && float_focus(&ui) == "page");
    // Pressing the open one closes it
    float_go(&mut ui, float_click(file), &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_there(&ui, "Save"));
    float_go(&mut ui, float_click(file), &mut now, |ui| bar_view(&mut app, ui));
    assert!(!float_there(&ui, "Save") && float_focus(&ui) == "page");
}

#[test]
fn alt_goes_to_the_menu_bar_and_back_and_with_a_letter_it_opens_a_menu() {
    let mut ui = float_ui();
    let mut app = MenuApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| bar_view(&mut app, ui));
    ui.set_focus(ui.nodes[float_node(&ui, "page") as usize].id);
    float_go(&mut ui, vec![], &mut now, |ui| bar_view(&mut app, ui));
    let tap = vec![float_key(Key::Unknown, ALT_HELD), Event::KeyUp { key: Key::Unknown, mods: Mods::DEFAULT }];
    float_go(&mut ui, tap.clone(), &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "File");
    float_go(&mut ui, tap.clone(), &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "page");
    float_go(&mut ui, tap.clone(), &mut now, |ui| bar_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Right), float_tap(Key::Down)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "Undo");
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "Edit");
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(float_focus(&ui) == "page");
    // F is taken by File, so Find has the next one
    float_go(
        &mut ui,
        vec![
            float_key(Key::Unknown, ALT_HELD),
            float_key(Key::I, ALT_HELD),
            Event::KeyUp { key: Key::I, mods: ALT_HELD },
            Event::KeyUp { key: Key::Unknown, mods: Mods::DEFAULT },
        ],
        &mut now,
        |ui| bar_view(&mut app, ui),
    );
    assert!(float_focus(&ui) == "Next");
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| bar_view(&mut app, ui));
    assert!(app.log == "next " && float_focus(&ui) == "page");
    // Alt with something else isn't a tap
    float_go(
        &mut ui,
        vec![
            float_key(Key::Unknown, ALT_HELD),
            float_key(Key::X, ALT_HELD),
            Event::KeyUp { key: Key::X, mods: ALT_HELD },
            Event::KeyUp { key: Key::Unknown, mods: Mods::DEFAULT },
        ],
        &mut now,
        |ui| bar_view(&mut app, ui),
    );
    assert!(float_focus(&ui) == "page");
    // Keys of closed menus work everywhere
    float_go(
        &mut ui,
        vec![
            float_key(Key::Z, Mods { ctrl: true, ..Mods::DEFAULT }),
            float_key(Key::S, Mods { ctrl: true, ..Mods::DEFAULT }),
        ],
        &mut now,
        |ui| bar_view(&mut app, ui),
    );
    assert!(app.log == "next undo save ");
}

#[test]
fn menus_in_a_small_window_scroll_and_very_long_labels_are_cut() {
    let mut ui = float_ui();
    ui.size = vec2(200.0, 120.0);
    let mut now = 0.0;
    let long = "A very long label that goes on and on until it can't fit into any window like this one";
    float_go(&mut ui, vec![], &mut now, |ui| {
        let closed = ui.menu(true, Popover::DEFAULT, |ui| {
            ui.menu_item(long, MenuItem::DEFAULT.keys("Ctrl+Shift+L"));
            for i in 0..20 {
                ui.menu_item(&format!("Item {i}"), MenuItem::DEFAULT);
            }
            ui.menu_item("", MenuItem::DEFAULT);
        });
        assert!(closed.is_none());
    });
    let r = float_box(&ui, "menu");
    assert!(r.x >= 8.0 && r.y >= 8.0 && r.right() <= 192.0 && r.bottom() <= 112.0);
    assert!(ui.kept[ui.nodes[float_node(&ui, "menu") as usize].kept as usize].scroll_max.y > 300.0);
}

#[test]
fn a_letter_for_alt_in_names_that_have_others_too() {
    assert!(
        free_letter("Édition", "") == 2
            && free_letter("Über", "b") == 3
            && free_letter("編集", "") == 6
            && free_letter("File", "fi") == 2
    );
}
