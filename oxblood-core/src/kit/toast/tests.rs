use crate::{test_support::*, *};

defaults! {
    struct ToastApp {
        log: String = String::new(),
        open: bool = false,
    }
}

fn toast_view(app: &mut ToastApp, ui: &mut Ui) {
    ui.col(style().pad(20.0).gap(10.0).align(Align::Start).w(Len::Fill).h(Len::Fill), |ui| {
        if float_button(ui, "Archive") {
            ui.toast("Archived", ToastOptions::DEFAULT.key("arch").action("Undo"))
        }
        if float_button(ui, "Save") {
            ui.toast("Saved", ToastOptions::DEFAULT)
        }
        if ui.toast_pressed("arch") {
            app.log.push_str("undo ")
        }
        let closed = ui.dialog("Box", app.open, DialogOptions::DEFAULT, |ui| ui.text("Hi", style()));
        if closed.is_some() {
            app.open = false
        }
    });
}

#[test]
fn a_toast_comes_with_motion_and_goes_on_its_own() {
    let mut ui = float_ui();
    let mut app = ToastApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    assert!(!float_there(&ui, "toasts"));
    let at = float_mid(&ui, "Save");
    float_step(&mut ui, float_click(at), 0.016, &mut now, |ui| toast_view(&mut app, ui));
    assert!(ui.awake);
    for _ in 0..3 {
        float_after(&mut ui, 0.016, &mut now, |ui| toast_view(&mut app, ui))
    }
    let n = float_node(&ui, "Saved");
    assert!(n != NIL && ui.kept[ui.nodes[n as usize].kept as usize].channels.now[8] < 1.0);
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    let r = float_box(&ui, "Saved");
    assert!(r.right() == 784.0 && r.bottom() == 584.0);
    // It wakes the app when it's over, and is gone then
    assert!(ui.wake_at > now + 3.0 && ui.wake_at < now + 4.0);
    let left = ui.wake_at - now + 0.001;
    float_after(&mut ui, left, &mut now, |ui| toast_view(&mut app, ui));
    assert!(!float_there(&ui, "Saved") && ui.awake);
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    float_after(&mut ui, 2.0, &mut now, |ui| toast_view(&mut app, ui));
    assert!(!float_there(&ui, "toasts") && ui.wake_at == NEVER);
}

#[test]
fn toasts_stack_the_same_one_starts_over_and_time_stands_still_under_the_pointer() {
    let mut ui = float_ui();
    let mut app = ToastApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    let save = float_click(float_mid(&ui, "Save"));
    let archive = float_click(float_mid(&ui, "Archive"));
    float_go(&mut ui, save.clone(), &mut now, |ui| toast_view(&mut app, ui));
    float_after(&mut ui, 2.5, &mut now, |ui| toast_view(&mut app, ui));
    float_go(&mut ui, archive.clone(), &mut now, |ui| toast_view(&mut app, ui));
    assert!(float_box(&ui, "arch").y == float_box(&ui, "Saved").bottom() + 8.0);
    float_go(&mut ui, save.clone(), &mut now, |ui| toast_view(&mut app, ui));
    assert!(ui.floats.toasts.items.len() == 2 && ui.floats.toasts.items[0].left > 2.5);
    // Held by the pointer, for as long as it's there
    let on = float_box(&ui, "arch").center();
    float_go(&mut ui, vec![Event::Move(on)], &mut now, |ui| toast_view(&mut app, ui));
    assert!(ui.wake_at == NEVER);
    float_after(&mut ui, 60.0, &mut now, |ui| toast_view(&mut app, ui));
    assert!(float_there(&ui, "Saved") && float_there(&ui, "arch"));
    float_go(&mut ui, vec![Event::Move(vec2(5.0, 5.0))], &mut now, |ui| toast_view(&mut app, ui));
    assert!(ui.wake_at < now + 4.0);
    float_after(&mut ui, 3.9, &mut now, |ui| toast_view(&mut app, ui));
    assert!(!float_there(&ui, "Saved") && float_there(&ui, "arch"));
    // Not more than four
    for i in 0..6 {
        ui.toast(&format!("Number {i}"), ToastOptions::DEFAULT)
    }
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    assert!(!float_there(&ui, "Number 1") && float_there(&ui, "Number 2") && float_there(&ui, "Number 5"));
}

#[test]
fn the_action_of_a_toast_is_told_once_also_above_a_dialog_and_by_keyboard() {
    let mut ui = float_ui();
    let mut app = ToastApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    ui.toast("Archived", ToastOptions::DEFAULT.key("arch").action("Undo"));
    app.open = true;
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    let events = float_click(float_mid(&ui, "Undo"));
    float_go(&mut ui, events, &mut now, |ui| toast_view(&mut app, ui));
    assert!(app.log == "undo " && app.open && !float_there(&ui, "arch"));
    app.open = false;
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    ui.toast("Archived", ToastOptions::DEFAULT.key("arch").action("Undo"));
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    ui.set_focus(0);
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::Tab), float_tap(Key::Tab)], &mut now, |ui| {
        toast_view(&mut app, ui)
    });
    assert!(float_focus(&ui) == "Undo" && ui.wake_at == NEVER);
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| toast_view(&mut app, ui));
    assert!(app.log == "undo undo " && !float_there(&ui, "arch"));
    // Escape closes the one with the focus
    ui.toast("Archived", ToastOptions::DEFAULT.key("arch").action("Undo"));
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    ui.set_focus(ui.nodes[float_node(&ui, "Close") as usize].id);
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| toast_view(&mut app, ui));
    assert!(app.log == "undo undo " && !float_there(&ui, "arch"));
}

#[test]
fn a_toast_is_pushed_away_and_doesnt_block_whats_beside_it() {
    let mut ui = float_ui();
    let mut app = ToastApp::DEFAULT;
    let mut now = 0.0;
    ui.size = vec2(260.0, 100.0);
    ui.toast(
        "A message that's much too long for a window as small as this one",
        ToastOptions::DEFAULT.tone(Tone::Danger).secs(0.0),
    );
    float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
    let r = ui.kept[ui.nodes[ui.nodes[float_node(&ui, "toasts") as usize].first as usize].kept as usize].shown;
    assert!(r.x >= 16.0 && r.right() == 244.0);
    assert!(ui.semantics().iter().any(|s| s.role == Role::Alert) && ui.wake_at == NEVER);
    // In the box around them, but not on one
    assert!(ui.nodes[node_at(&ui, vec2(4.0, r.y + 4.0)) as usize].style.key != "toasts");
    let at = vec2(r.x + 20.0, r.center().y);
    float_go(&mut ui, vec![Event::Move(at), float_press(at)], &mut now, |ui| toast_view(&mut app, ui));
    float_step(&mut ui, vec![Event::Move(at.add(vec2(150.0, 0.0)))], 0.2, &mut now, |ui| toast_view(&mut app, ui));
    float_go(&mut ui, vec![float_release(at.add(vec2(150.0, 0.0)))], &mut now, |ui| toast_view(&mut app, ui));
    assert!(ui.floats.toasts.items.is_empty());
}

fn nested_view(asking: &mut bool, undone: &mut usize, ui: &mut Ui) {
    ui.dialog("Outer", true, DialogOptions::DEFAULT, |ui| {
        ui.confirm("Sure?", "", asking, ConfirmOptions::DEFAULT);
    });
    if ui.toast_pressed("arch") {
        *undone += 1;
    }
}

#[test]
fn a_toast_is_above_everything_also_a_question_in_a_dialog() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut asking = true;
    let mut undone: usize = 0;
    ui.toast("Archived", ToastOptions::DEFAULT.key("arch").action("Undo"));
    float_go(&mut ui, vec![], &mut now, |ui| nested_view(&mut asking, &mut undone, ui));
    let events = float_click(float_mid(&ui, "Undo"));
    float_go(&mut ui, events, &mut now, |ui| nested_view(&mut asking, &mut undone, ui));
    assert!(undone == 1 && asking);
}

#[test]
fn toasts_stay_as_far_from_the_edges_as_the_app_says() {
    let mut ui = float_ui();
    let mut now = 0.0;
    ui.toast_pad = edges(24.0);
    ui.toast_pad.b = 56.0;
    float_go(&mut ui, vec![], &mut now, |ui| ui.block(style().h(9.0)));
    ui.toast("Saved", ToastOptions::DEFAULT);
    float_go(&mut ui, vec![], &mut now, |ui| ui.block(style().h(9.0)));
    let r = float_box(&ui, "Saved");
    assert!(r.right() == 776.0 && r.bottom() == 544.0);
    ui.toast_place = From::TopLeft;
    float_go(&mut ui, vec![], &mut now, |ui| ui.block(style().h(9.0)));
    let r = float_box(&ui, "Saved");
    assert!(r.x == 24.0 && r.y == 24.0);
}

#[test]
fn toasts_at_the_top_have_the_newest_first_with_an_icon_and_a_detail() {
    let mut ui = float_ui();
    ui.toast_place = From::Top;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| ui.block(style().h(9.0)));
    ui.toast("First", ToastOptions::DEFAULT);
    ui.toast("Second", ToastOptions::DEFAULT.icon("M0 0H24V24H0Z").detail("and more about it").tone(Tone::Good));
    float_go(&mut ui, vec![], &mut now, |ui| ui.block(style().h(9.0)));
    let (a, b) = (float_box(&ui, "Second"), float_box(&ui, "First"));
    assert!(float_there(&ui, "and more about it") && a.y == 16.0 && b.y == a.bottom() + 8.0);
    let mut all = 0;
    for n in ui.nodes {
        if n.style.key != "First" && n.style.key != "Second" {
            continue;
        }
        let r = ui.kept[n.kept as usize].shown;
        // In the middle of 800
        if r.w > 0.0 {
            all += if (r.center().x - 400.0).abs() < 0.6 { 1 } else { 0 }
        }
    }
    assert!(all == 2);
}

#[test]
fn the_text_of_a_toast_gives_way_to_its_action_also_a_word_thats_too_long() {
    for detail in ["", "notes-from-the-meeting-2026-11-07T21-14-03.json"] {
        let mut ui = float_ui();
        let mut now = 0.0;
        float_go(&mut ui, vec![], &mut now, |ui| ui.block(style().h(9.0)));
        let text = if detail.is_empty() { "notes-from-the-meeting-2026-11-07T21-14-03.json" } else { "Saved" };
        ui.toast(text, ToastOptions::DEFAULT.key("saved").detail(detail).action("Show in folder"));
        float_go(&mut ui, vec![], &mut now, |ui| ui.block(style().h(9.0)));
        let (all, action) = (float_box(&ui, "saved"), float_box(&ui, "Show in folder"));
        // Wide enough for 14 letters and the padding around them
        assert!(all.w == TOAST_WIDE && action.w >= 14.0 * ui.theme.size * 0.6);
        assert!(
            action.right() <= all.right()
                && float_box(&ui, if detail.is_empty() { text } else { detail }).right() <= action.x
        );
    }
}

#[test]
fn a_see_through_panel_blurs_whats_behind_a_toast_a_solid_one_doesnt() {
    for a in [1.0, 0.6] {
        let mut ui = float_ui();
        ui.theme.panel = ui.theme.panel.alpha(a);
        let mut app = ToastApp::DEFAULT;
        let mut now = 0.0;
        float_go(&mut ui, vec![], &mut now, |ui| toast_view(&mut app, ui));
        let at = float_mid(&ui, "Save");
        float_step(&mut ui, float_click(at), 0.016, &mut now, |ui| toast_view(&mut app, ui));
        for _ in 0..3 {
            float_after(&mut ui, 0.3, &mut now, |ui| toast_view(&mut app, ui))
        }
        assert!(float_node(&ui, "Saved") != NIL);
        assert!(ui.scene.steps.iter().any(|s| matches!(s, Step::Backdrop { .. })) == (a < 1.0));
    }
}
