use crate::{test_support::*, *};

defaults! {
    struct DialogApp {
        open: bool = false,
        asking: bool = false,
        name: String = String::new(),
        log: String = String::new(),
        danger: bool = false,
    }
}

fn dialog_view(app: &mut DialogApp, ui: &mut Ui) {
    ui.col(style().pad(20.0).gap(10.0).align(Align::Start).w(Len::Fill).h(Len::Fill), |ui| {
        if float_button(ui, "Edit") {
            app.open = true
        }
        if float_button(ui, "Delete") {
            app.asking = true
        }
        let closed = ui.dialog("Edit name", app.open, DialogOptions::DEFAULT, |ui| {
            ui.start(style().label("Name").role(Role::TextField).w(Len::Fill).h(30.0).focusable(true));
            if ui.focused() {
                for e in ui.take_keys(false, false) {
                    if let Event::Text(t) = e {
                        app.name.push_str(&t)
                    }
                }
            }
            ui.shut();
            ui.dialog_buttons(style(), |ui| {
                if ui.button("Save", style()) || ui.enter_pressed() {
                    app.log.push_str("save ");
                    ui.close();
                }
                if ui.button("Cancel", style()) {
                    app.log.push_str("cancel ");
                    ui.close();
                }
            });
        });
        if closed.is_some() {
            app.open = false
        }
        let tone = if app.danger { Tone::Danger } else { Tone::Accent };
        match ui.confirm(
            "Delete it?",
            "It can't be brought back.",
            &mut app.asking,
            ConfirmOptions::DEFAULT.yes("Yes").no("No").tone(tone),
        ) {
            Some(yes) => app.log.push_str(if yes { "yes " } else { "no " }),
            None => {}
        }
    });
}

#[test]
fn a_dialog_keeps_the_focus_in_it_and_gives_it_back() {
    let mut ui = float_ui();
    let mut app = DialogApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| dialog_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::Enter)], &mut now, |ui| dialog_view(&mut app, ui));
    assert!(app.open && float_focus(&ui) == "Name");
    for name in ["Save", "Cancel", "Name"] {
        float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| dialog_view(&mut app, ui));
        assert!(float_focus(&ui) == name);
    }
    // In the middle, with a heading, and what's behind can't be pressed
    let r = float_box(&ui, "Edit name");
    assert!((r.center().x - 400.0).abs() < 1.0 && (r.center().y - 300.0).abs() < 1.0 && r.w == 440.0);
    let events = float_click(float_mid(&ui, "Delete"));
    float_go(&mut ui, events, &mut now, |ui| dialog_view(&mut app, ui));
    assert!(app.open && !app.asking && float_focus(&ui) == "Name");
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| dialog_view(&mut app, ui));
    assert!(!app.open && !float_there(&ui, "Edit name") && float_focus(&ui) == "Edit" && app.log == "");
    let said = ui.semantics();
    assert!(!said.iter().any(|s| s.role == Role::Dialog));
}

defaults! {
    struct AutoApp {
        kind: usize = 0,
        text: String = String::new(),
        n: f32 = 1.0,
    }
}

fn auto_view(app: &mut AutoApp, ui: &mut Ui) {
    ui.dialog("Rename", true, DialogOptions::DEFAULT, |ui| {
        ui.button("First", style());
        // What asks where it is declares again
        let w = ui.laid().w;
        ui.block(style().h(w * 0.1));
        let _ = match app.kind {
            0 => ui.text_field("Name", &mut app.text, FieldOptions::DEFAULT.limit(2).autofocus(true)),
            1 => ui.text_area("Name", &mut app.text, AreaOptions::DEFAULT.autofocus(true)),
            _ => ui.number_field(
                "Name",
                &mut app.n,
                range(0.0, 9.0, Steps::DEFAULT),
                NumberOptions::DEFAULT.autofocus(true),
            ),
        };
    });
}

#[test]
fn a_field_with_autofocus_has_the_focus_when_its_dialog_opens_and_is_typed_over() {
    for kind in 0..3 {
        let mut ui = float_ui();
        let mut app = AutoApp { kind, text: "12".into(), ..AutoApp::DEFAULT };
        let mut now = 0.0;
        float_go(&mut ui, vec![], &mut now, |ui| ui.block(style().h(9.0)));
        float_go(&mut ui, vec![], &mut now, |ui| auto_view(&mut app, ui));
        assert!(float_focus(&ui) == "Name" && !ui.focus_shown);
        float_go(&mut ui, vec![Event::Text("7".into())], &mut now, |ui| auto_view(&mut app, ui));
        match kind {
            0 => assert!(app.text == "7"),
            // An area is long, so only the caret goes into it
            1 => assert!(app.text.len() == 3),
            _ => assert!(app.n == 7.0),
        }
    }
}

#[test]
fn enter_saves_from_a_field_and_presses_the_button_its_on() {
    let mut ui = float_ui();
    let mut app = DialogApp { open: true, ..DialogApp::DEFAULT };
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| dialog_view(&mut app, ui));
    float_go(&mut ui, vec![Event::Text("Kim".into()), float_tap(Key::Enter)], &mut now, |ui| dialog_view(&mut app, ui));
    assert!(app.name == "Kim" && app.log == "save " && !app.open);
    app.open = true;
    float_go(&mut ui, vec![], &mut now, |ui| dialog_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::Tab)], &mut now, |ui| dialog_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| dialog_view(&mut app, ui));
    assert!(app.log == "save cancel " && !app.open);
    app.open = true;
    float_go(&mut ui, vec![], &mut now, |ui| dialog_view(&mut app, ui));
    let events = float_click(float_mid(&ui, "Save"));
    float_go(&mut ui, events, &mut now, |ui| dialog_view(&mut app, ui));
    assert!(app.log == "save cancel save " && !app.open);
}

#[test]
fn questions_are_answered_once_and_dangerous_ones_not_by_enter() {
    let mut ui = float_ui();
    let mut app = DialogApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| dialog_view(&mut app, ui));
    let ask = float_click(float_mid(&ui, "Delete"));
    for (danger, key, answer) in [
        (false, Key::Enter, "yes "),
        (false, Key::Escape, "no "),
        (true, Key::Enter, "no "),
        (true, Key::Escape, "no "),
    ] {
        app.log.clear();
        app.danger = danger;
        float_go(&mut ui, ask.clone(), &mut now, |ui| dialog_view(&mut app, ui));
        assert!(app.asking);
        float_go(&mut ui, vec![float_tap(key)], &mut now, |ui| dialog_view(&mut app, ui));
        assert!(app.log == answer && !app.asking);
    }
    float_go(&mut ui, ask.clone(), &mut now, |ui| dialog_view(&mut app, ui));
    let events = float_click(float_mid(&ui, "Yes"));
    float_go(&mut ui, events, &mut now, |ui| dialog_view(&mut app, ui));
    assert!(app.log == "no yes ");
}

#[test]
fn a_dialog_fits_into_a_small_window_and_scrolls() {
    let mut ui = float_ui();
    ui.size = vec2(300.0, 200.0);
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.dialog("Many", true, DialogOptions::DEFAULT, |ui| {
            for i in 0..20 {
                ui.button(&format!("Button {i}"), style());
            }
        });
    });
    let r = float_box(&ui, "Many");
    assert!(r.x == 8.0 && r.w == 284.0 && r.y == 8.0 && r.h == 184.0);
    let body = float_box(&ui, "body");
    assert!(
        body.bottom() <= r.bottom()
            && ui.kept[ui.nodes[float_node(&ui, "body") as usize].kept as usize].scroll_max.y > 100.0
    );
    // The heading stays
    float_go(
        &mut ui,
        vec![Event::Wheel {
            at: body.center(),
            dx: 0.0,
            dy: 200.0,
            precise: true,
            mods: Mods::DEFAULT,
            phase: Phase::Moving,
        }],
        &mut now,
        |ui| {
            ui.dialog("Many", true, DialogOptions::DEFAULT, |ui| {
                for i in 0..20 {
                    ui.button(&format!("Button {i}"), style());
                }
            });
        },
    );
    assert!(ui.kept[ui.nodes[float_node(&ui, "body") as usize].kept as usize].scroll.y > 100.0);
}

#[test]
fn a_press_next_to_a_dialog_closes_it_if_thats_wanted_and_escape_doesnt_if_it_isnt() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut open = true;
    float_go(&mut ui, vec![], &mut now, |ui| {
        let closed =
            ui.dialog("A", open, DialogOptions::DEFAULT.outside(true).escape(false), |ui| ui.text("Hi", style()));
        if closed.is_some() {
            open = false
        }
    });
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| {
        let closed =
            ui.dialog("A", open, DialogOptions::DEFAULT.outside(true).escape(false), |ui| ui.text("Hi", style()));
        if closed.is_some() {
            open = false
        }
    });
    assert!(open);
    let events = float_click(float_mid(&ui, "Hi"));
    float_go(&mut ui, events, &mut now, |ui| {
        let closed =
            ui.dialog("A", open, DialogOptions::DEFAULT.outside(true).escape(false), |ui| ui.text("Hi", style()));
        if closed.is_some() {
            open = false
        }
    });
    assert!(open);
    float_go(&mut ui, float_click(vec2(10.0, 10.0)), &mut now, |ui| {
        let closed =
            ui.dialog("A", open, DialogOptions::DEFAULT.outside(true).escape(false), |ui| ui.text("Hi", style()));
        if closed.is_some() {
            open = false
        }
    });
    assert!(!open);
}

#[test]
fn a_question_in_a_dialog_and_a_menu_in_it_close_one_after_the_other() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut open = true;
    let mut asking = false;
    let mut answer = None;
    let events: [&[Key]; 6] =
        [&[], &[Key::Enter], &[Key::Escape], &[Key::Tab, Key::Enter], &[Key::Escape], &[Key::Escape]];
    let mut seen = String::new();
    for i in 0..events.len() {
        float_go(&mut ui, events[i].iter().map(|&key| float_tap(key)).collect(), &mut now, |ui| {
            let closed = ui.dialog("Outer", open, DialogOptions::DEFAULT, |ui| {
                if ui.button("Ask", style()) {
                    asking = true
                }
                if let Some(a) = ui.confirm("Sure?", "", &mut asking, ConfirmOptions::DEFAULT) {
                    answer = Some(a)
                }
                ui.menu_button("Menu", style(), |ui| {
                    ui.menu_item("One", MenuItem::DEFAULT);
                });
            });
            if closed.is_some() {
                open = false
            }
        });
        seen.push_str(&float_focus(&ui));
        seen.push_str(", ");
    }
    assert!(seen == "Ask, OK, Ask, One, Menu, , " && answer == Some(false) && !open);
}

fn sheet_view(open: &mut bool, from: Edge, modal: bool, ui: &mut Ui) {
    float_button(ui, "behind");
    let closed = ui.sheet("Side", *open, SheetOptions::DEFAULT.from(from).modal(modal), |ui| {
        float_button(ui, "in it");
        ui.block(style().h(100.0));
    });
    if closed.is_some() {
        *open = false;
    }
}

#[test]
fn sheets_come_in_from_any_side_and_can_be_pushed_back() {
    for (from, back) in [
        (Edge::Left, vec2(-1.0, 0.0)),
        (Edge::Right, vec2(1.0, 0.0)),
        (Edge::Top, vec2(0.0, -1.0)),
        (Edge::Bottom, vec2(0.0, 1.0)),
    ] {
        let mut ui = float_ui();
        let mut now = 0.0;
        let mut open = false;
        float_go(&mut ui, vec![], &mut now, |ui| sheet_view(&mut open, from, true, ui));
        open = true;
        float_step(&mut ui, vec![], 0.016, &mut now, |ui| sheet_view(&mut open, from, true, ui));
        float_step(&mut ui, vec![], 0.016, &mut now, |ui| sheet_view(&mut open, from, true, ui));
        // On its way in
        let n = float_node(&ui, "Side");
        let c = ui.kept[ui.nodes[n as usize].kept as usize].channels.now;
        assert!((c[4] * back.x + c[5] * back.y) > 10.0);
        float_go(&mut ui, vec![], &mut now, |ui| sheet_view(&mut open, from, true, ui));
        let r = float_box(&ui, "Side");
        assert!(match from {
            Edge::Left => r.x == 0.0 && r.h == 600.0 && r.w == 360.0,
            Edge::Right => r.right() == 800.0 && r.h == 600.0,
            Edge::Top => r.y == 0.0 && r.w == 800.0 && r.h < 300.0,
            Edge::Bottom => r.bottom() == 600.0 && r.w == 800.0,
        });
        assert!(float_focus(&ui) == "in it");
        // A little, and slowly: comes back
        let at = r.center();
        float_go(&mut ui, vec![Event::Move(at), float_press(at)], &mut now, |ui| sheet_view(&mut open, from, true, ui));
        float_step(&mut ui, vec![Event::Move(at.add(back.scale(20.0)))], 0.5, &mut now, |ui| {
            sheet_view(&mut open, from, true, ui)
        });
        float_step(&mut ui, vec![], 0.5, &mut now, |ui| sheet_view(&mut open, from, true, ui));
        float_go(&mut ui, vec![float_release(at.add(back.scale(20.0)))], &mut now, |ui| {
            sheet_view(&mut open, from, true, ui)
        });
        assert!(open && float_box(&ui, "Side") == r);
        float_go(&mut ui, vec![Event::Move(at), float_press(at)], &mut now, |ui| sheet_view(&mut open, from, true, ui));
        let far = at.add(back.scale(200.0));
        float_step(&mut ui, vec![Event::Move(far)], 0.5, &mut now, |ui| sheet_view(&mut open, from, true, ui));
        float_go(&mut ui, vec![float_release(far)], &mut now, |ui| sheet_view(&mut open, from, true, ui));
        assert!(!open && !float_there(&ui, "Side"));
        open = true;
        float_go(&mut ui, vec![], &mut now, |ui| sheet_view(&mut open, from, true, ui));
        float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| sheet_view(&mut open, from, true, ui));
        assert!(!open);
    }
}

#[test]
fn a_drawer_that_isnt_modal_leaves_the_rest_usable() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut open = true;
    float_go(&mut ui, vec![], &mut now, |ui| sheet_view(&mut open, Edge::Right, false, ui));
    let events = float_click(float_mid(&ui, "behind"));
    float_go(&mut ui, events, &mut now, |ui| sheet_view(&mut open, Edge::Right, false, ui));
    assert!(open && float_focus(&ui) == "behind");
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| sheet_view(&mut open, Edge::Right, false, ui));
    assert!(open);
}

/// A toolbar, 100 rows and a line below them.
fn log_inside(ui: &mut Ui) {
    ui.row(style().key("tools").h(30.0), |ui| ui.text("Find", style()));
    ui.list("log", 100, 20.0, Rows::DEFAULT.style(style().h(Len::Fill)), |ui, i| ui.text(&format!("Row {i}"), style()));
    ui.block(style().key("foot").h(10.0));
}

/// Two columns that scroll by themselves.
fn columns_inside(ui: &mut Ui) {
    ui.row(style().key("both").h(Len::Fill), |ui| {
        for key in ["one", "two"] {
            ui.col(style().key(key).w(Len::Fill).scroll_y(true), |ui| ui.block(style().h(2000.0)))
        }
    });
}

#[test]
fn without_scroll_the_body_of_a_sheet_has_the_room_there_is() {
    for from in [Edge::Right, Edge::Bottom] {
        let mut ui = float_ui();
        ui.size = vec2(800.0, 600.0);
        let mut now = 0.0;
        float_go(&mut ui, vec![], &mut now, |ui| {
            ui.sheet("Log", true, SheetOptions::DEFAULT.from(from).bare(true).scroll(false), |ui| log_inside(ui));
        });
        // The bottom one is as high as what's in it, but not higher than the window
        assert!(float_box(&ui, "Log").h == 600.0);
        let gap = ui.theme.gap;
        assert!(float_box(&ui, "tools").y == 20.0 && float_box(&ui, "tools").h == 30.0);
        assert!(float_box(&ui, "log").y == 50.0 + gap && float_box(&ui, "log").bottom() == 570.0 - gap);
        assert!(float_box(&ui, "foot").bottom() == 580.0);
        float_go(&mut ui, vec![], &mut now, |ui| {
            ui.sheet("Log", true, SheetOptions::DEFAULT.from(from).bare(true).scroll(false), |ui| columns_inside(ui));
        });
        for key in ["one", "two"] {
            assert!(float_box(&ui, key).y == 20.0 && float_box(&ui, key).h == 560.0)
        }
        assert!(float_box(&ui, "body").h == 600.0);
    }
}

#[test]
fn without_scroll_a_dialog_is_as_high_as_whats_in_it_and_its_list_shrinks_to_fit() {
    let mut ui = float_ui();
    ui.size = vec2(800.0, 400.0);
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.dialog("Log", true, DialogOptions::DEFAULT.bare(true).scroll(false), |ui| log_inside(ui));
    });
    assert!(float_box(&ui, "Log").y == 8.0 && float_box(&ui, "Log").h == 384.0);
    assert!(float_box(&ui, "foot").bottom() == 372.0 && float_box(&ui, "tools").y == 28.0);
    // A small one stays small, and one with a height gives it on
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.dialog("Small", true, DialogOptions::DEFAULT.bare(true).scroll(false), |ui| {
            ui.block(style().key("it").h(50.0))
        });
    });
    assert!(float_box(&ui, "Small").h == 90.0);
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.dialog("Set", true, DialogOptions::DEFAULT.bare(true).scroll(false).style(style().h(200.0)), |ui| {
            ui.block(style().key("it").h(Len::Fill))
        });
    });
    assert!(float_box(&ui, "it").h == 160.0);
}

#[test]
fn sheets_and_dialogs_with_a_width_of_their_own_still_fit_into_the_window() {
    let mut ui = float_ui();
    ui.size = vec2(540.0, 300.0);
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.sheet("Side", true, SheetOptions::DEFAULT.style(style().w(680.0)), |ui| ui.text("In", style()));
    });
    assert!(float_box(&ui, "Side") == rect(0.0, 0.0, 540.0, 300.0));
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.dialog("Box", true, DialogOptions::DEFAULT.style(style().w(680.0).h(900.0)), |ui| ui.text("In", style()));
    });
    let r = float_box(&ui, "Box");
    assert!(r.x > 0.0 && r.y > 0.0 && r.right() < 540.0 && r.bottom() < 300.0);
    // A limit of the app's own counts, and a size that fits is left alone
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.dialog("Small", true, DialogOptions::DEFAULT.style(style().w(300.0).h(200.0)), |ui| ui.text("In", style()));
    });
    assert!(float_box(&ui, "Small").w == 300.0 && float_box(&ui, "Small").h == 200.0);
}

#[test]
fn the_theme_says_how_dark_it_gets_behind_a_modal_box() {
    let mut now = 0.0;
    for sheet in [false, true] {
        let mut ui = float_ui();
        ui.theme.shade = rgba(0x11223380);
        float_go(&mut ui, vec![], &mut now, |ui| {
            let _ = if sheet {
                ui.sheet("One", true, SheetOptions::DEFAULT, |ui| ui.text("in it", style()))
            } else {
                ui.dialog("One", true, DialogOptions::DEFAULT, |ui| ui.text("in it", style()))
            };
        });
        assert!(same_paint(ui.nodes[float_node(&ui, "shade One") as usize].style.bg, rgba(0x11223380)));
    }
}

fn dialog_blocks(ui: &mut Ui) {
    for key in ["a", "b"] {
        ui.block(style().key(key).label(key).w(Len::Fill).h(30.0))
    }
}

#[test]
fn room_and_gap_in_the_style_of_a_dialog_or_sheet_are_for_whats_in_it() {
    let mut now = 0.0;
    for sheet in [false, true] {
        let mut ui = float_ui();
        ui.size = vec2(400.0, 300.0);
        float_go(&mut ui, vec![], &mut now, |ui| {
            let style = style().w(200.0).pad_x(10.0).pad_b(0.0).gap(5.0).border(1.0);
            let _ = if sheet {
                ui.sheet("Box", true, SheetOptions::DEFAULT.style(style), |ui| dialog_blocks(ui));
            } else {
                ui.dialog("Box", true, DialogOptions::DEFAULT.style(style), |ui| dialog_blocks(ui));
            };
        });
        let r = float_box(&ui, "Box");
        let a = float_box(&ui, "a");
        let b = float_box(&ui, "b");
        // Instead of the usual 20, and also under the heading
        assert!(a.x - r.x == 10.0 && a.w == 180.0 && b.y - a.bottom() == 5.0);
        let head = &ui.nodes[ui.nodes[float_node(&ui, "body") as usize].parent as usize + 1].style;
        assert!(head.role == Role::Heading && head.pad_l == 10.0 && head.pad_r == 10.0);
        if !sheet {
            assert!(r.bottom() == b.bottom())
        }
    }
}

defaults! {
    struct EndApp {
        kind: usize = 0,
        open: bool = true,
        how: Vec<Closed> = Vec::new(),
    }
}

/// One of everything that's open until the app says otherwise, with ways to close it from inside.
fn end_view(app: &mut EndApp, ui: &mut Ui) {
    if float_button(ui, "opener") {
        app.open = true
    }
    let style = style().key("it").w(200.0);
    let closed = match app.kind {
        0 => ui.popover(app.open, Popover::DEFAULT.anchor(ui.last_id()).style(style), |ui| end_body(app, ui)),
        1 => ui.dialog("It", app.open, DialogOptions::DEFAULT.outside(true).style(style), |ui| end_body(app, ui)),
        2 => ui.sheet("It", app.open, SheetOptions::DEFAULT.style(style), |ui| end_body(app, ui)),
        _ => ui.menu(app.open, Popover::DEFAULT.anchor(ui.last_id()).style(style), |ui| {
            if ui.menu_item("close", MenuItem::DEFAULT) {
                app.how.push(Closed::Called)
            }
            if float_button(ui, "set") {
                app.open = false
            }
        }),
    };
    if let Some(how) = closed {
        app.how.push(how);
        app.open = false;
    }
}

fn end_body(app: &mut EndApp, ui: &mut Ui) {
    if float_button(ui, "close") {
        ui.close()
    }
    if float_button(ui, "set") {
        app.open = false
    }
}

#[test]
fn what_floats_says_once_how_it_was_closed_and_stays_closed_when_its_own_body_says_so() {
    for kind in 0..4 {
        let mut ui = float_ui();
        let mut app = EndApp { kind, open: false, ..EndApp::DEFAULT };
        let mut now = 0.0;
        float_go(&mut ui, vec![], &mut now, |ui| end_view(&mut app, ui));
        for step in 0..4 {
            float_go(
                &mut ui,
                if step == 0 { vec![float_tap(Key::Tab), float_tap(Key::Enter)] } else { vec![float_tap(Key::Enter)] },
                &mut now,
                |ui| end_view(&mut app, ui),
            );
            assert!(app.open && float_there(&ui, "it"));
            let events = match step {
                0 => vec![float_tap(Key::Escape)],
                1 => float_click(vec2(300.0, 500.0)),
                2 => float_click(float_mid(&ui, "close")),
                _ => float_click(float_mid(&ui, "set")),
            };
            app.how.clear();
            float_go(&mut ui, events, &mut now, |ui| end_view(&mut app, ui));
            assert!(!app.open && !float_there(&ui, "it") && float_focus(&ui) == "opener");
            let menu = kind == 3;
            assert!(match step {
                0 => app.how == [Closed::Escape],
                1 => app.how == [Closed::Outside],
                // An item of a menu hears of it too
                2 => app.how == vec![Closed::Called; if menu { 2 } else { 1 }],
                _ => app.how.is_empty(),
            });
        }
    }
}

#[test]
fn a_sheet_thats_pushed_back_says_so() {
    let mut ui = float_ui();
    let mut app = EndApp { kind: 2, ..EndApp::DEFAULT };
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| end_view(&mut app, ui));
    let at = float_box(&ui, "it").center().add(vec2(0.0, 200.0));
    float_go(&mut ui, vec![Event::Move(at), float_press(at)], &mut now, |ui| end_view(&mut app, ui));
    float_step(&mut ui, vec![Event::Move(at.add(vec2(150.0, 0.0)))], 0.5, &mut now, |ui| end_view(&mut app, ui));
    float_go(&mut ui, vec![float_release(at.add(vec2(150.0, 0.0)))], &mut now, |ui| end_view(&mut app, ui));
    assert!(!app.open && app.how == [Closed::Pushed]);
}

#[test]
fn an_app_that_doesnt_close_a_dialog_yet_keeps_it_and_hears_of_the_next_try() {
    let mut ui = float_ui();
    let mut tries: usize = 0;
    let mut now = 0.0;
    for i in 0..3 {
        float_go(&mut ui, if i == 0 { vec![] } else { vec![float_tap(Key::Escape)] }, &mut now, |ui| {
            let closed = ui.dialog("Draft", true, DialogOptions::DEFAULT, |ui| {
                float_button(ui, "in it");
            });
            if closed.is_some() {
                tries += 1
            }
        });
        assert!(tries == i && float_there(&ui, "Draft") && float_focus(&ui) == "in it");
    }
}
