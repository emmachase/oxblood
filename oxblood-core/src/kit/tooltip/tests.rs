use crate::{test_support::*, *};

fn tip_view(ui: &mut Ui) {
    ui.col(style().pad(100.0).gap(10.0).align(Align::Start).w(Len::Fill).h(Len::Fill), |ui| {
        for name in ["One", "Two"] {
            float_button(ui, name);
            ui.tip(&format!("About {name}"), TipOptions::DEFAULT.anchor(ui.last_id()));
        }
        ui.row(style().key("outer").pad(20.0), |ui| {
            ui.tip("Outer", TipOptions::DEFAULT);
            ui.start(style().label("Three").w(50.0).h(30.0).role(Role::Button).pressable(true).focusable(true));
            ui.text("Three", style());
            ui.tip("Inner", TipOptions::DEFAULT);
            ui.shut();
        });
        float_button(ui, "None");
        ui.start(style().key("off").w(50.0).h(30.0).role(Role::Button).pressable(true).disabled(true));
        ui.tip("Off", TipOptions::DEFAULT);
        ui.shut();
    });
}

/// The text of the tooltip that's there.
fn tip_shown(ui: &Ui) -> String {
    let n = float_node(ui, "tip");
    if n == NIL { String::new() } else { ui.text_inside(n as usize) }
}

#[test]
fn a_tooltip_waits_then_its_neighbors_come_at_once() {
    let mut ui = float_ui();
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| tip_view(ui));
    let one = float_mid(&ui, "One");
    float_go(&mut ui, vec![Event::Move(one)], &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "" && ui.wake_at > now + 0.4 && ui.wake_at <= now + 0.5);
    float_after(&mut ui, 0.3, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "");
    float_after(&mut ui, 0.3, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "About One");
    float_go(&mut ui, vec![], &mut now, |ui| tip_view(ui));
    // Above it, in the middle
    let r = float_box(&ui, "tip");
    assert!(r.bottom() == float_box(&ui, "One").y - 6.0 && (r.center().x - one.x).abs() < 1.0);
    assert!(!ui.awake && ui.wake_at == NEVER);
    let events = vec![Event::Move(float_mid(&ui, "Two"))];
    float_step(&mut ui, events, 5.0, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "About Two");
    // Over the gap it's still quick, after a while it isn't
    let events = vec![Event::Move(float_mid(&ui, "None"))];
    float_step(&mut ui, events, 0.016, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "");
    float_step(&mut ui, vec![Event::Move(one)], 0.2, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "About One");
    let events = vec![Event::Move(float_mid(&ui, "None"))];
    float_step(&mut ui, events, 0.016, &mut now, |ui| tip_view(ui));
    float_step(&mut ui, vec![Event::Move(one)], 1.0, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "");
}

#[test]
fn what_floats_doesnt_take_the_weight_and_spacing_of_the_text_its_next_to() {
    let mut ui = float_ui();
    let mut now = 0.0;
    for _ in 0..3 {
        float_go(&mut ui, vec![], &mut now, |ui| {
            ui.row(style().weight(Weight::Bold).spacing(6.0).italic(true).line_height(3.0).size(20.0), |ui| {
                ui.text("Loud", style());
                ui.popover(true, Popover::DEFAULT.style(style().key("calm")), |ui| ui.text("Loud", style()));
                ui.popover(true, Popover::DEFAULT.style(style().key("own").weight(Weight::Semibold)), |ui| {
                    ui.text("Loud", style())
                });
            });
        });
    }
    let calm = ui.text_look(float_node(&ui, "calm"));
    assert!(
        calm.weight == 400 && !calm.italic && calm.spacing == 0.0 && !is_set(calm.line_height) && calm.size == 20.0
    );
    assert!(ui.text_look(float_node(&ui, "own")).weight == 600);
    // What the theme says is for all text
    ui.theme.spacing = 0.5;
    ui.theme.line_height = 1.5;
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.row(style().weight(Weight::Bold).spacing(6.0), |ui| {
            ui.popover(true, Popover::DEFAULT.style(style().key("calm")), |ui| ui.text("Loud", style()));
        });
    });
    let calm = ui.text_look(float_node(&ui, "calm"));
    assert!(calm.weight == 400 && calm.spacing == 0.5 && calm.line_height == 1.5);
}

#[test]
fn the_innermost_tooltip_is_shown_and_none_for_whats_disabled() {
    let mut ui = float_ui();
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| tip_view(ui));
    let three = float_mid(&ui, "Three");
    float_go(&mut ui, vec![Event::Move(three)], &mut now, |ui| tip_view(ui));
    float_after(&mut ui, 0.6, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "Inner");
    float_go(&mut ui, vec![Event::Move(three.sub(vec2(35.0, 0.0)))], &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "Outer");
    let events = vec![Event::Move(float_mid(&ui, "off"))];
    float_go(&mut ui, events, &mut now, |ui| tip_view(ui));
    float_after(&mut ui, 0.6, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "");
}

#[test]
fn a_press_takes_the_tooltip_away_and_the_pointer_goes_through_it() {
    let mut ui = float_ui();
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| tip_view(ui));
    let two = float_mid(&ui, "Two");
    float_go(&mut ui, vec![Event::Move(two)], &mut now, |ui| tip_view(ui));
    float_after(&mut ui, 0.6, &mut now, |ui| tip_view(ui));
    float_go(&mut ui, vec![], &mut now, |ui| tip_view(ui));
    // It covers a part of "One"
    let tip = float_box(&ui, "tip");
    let one = float_box(&ui, "One");
    assert!(tip.y < one.bottom());
    assert!(ui.nodes[node_at(&ui, vec2(tip.center().x, one.bottom() - 2.0)) as usize].style.label == "One");
    float_go(&mut ui, vec![float_press(two)], &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "");
    float_go(&mut ui, vec![float_release(two)], &mut now, |ui| tip_view(ui));
    float_after(&mut ui, 2.0, &mut now, |ui| tip_view(ui));
    assert!(tip_shown(&ui) == "");
}

#[test]
fn the_keyboard_shows_tooltips_at_once_and_they_describe_what_theyre_about() {
    let mut ui = float_ui();
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| tip_view(ui));
    float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| tip_view(ui));
    assert!(float_focus(&ui) == "One" && tip_shown(&ui) == "About One");
    let n = float_node(&ui, "One");
    assert!(
        ui.said.iter().any(|s| s.node == n && s.meaning.described_by == ui.nodes[float_node(&ui, "tip") as usize].id)
    );
    float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| tip_view(ui));
    assert!(float_focus(&ui) == "Two" && tip_shown(&ui) == "About Two");
    // Focus by pointer isn't a reason
    let events = float_click(float_mid(&ui, "One"));
    float_go(&mut ui, events, &mut now, |ui| tip_view(ui));
    assert!(float_focus(&ui) == "One" && tip_shown(&ui) == "");
}

#[test]
fn a_tooltip_isnt_part_of_the_name_of_what_its_in() {
    let mut ui = float_ui();
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.button_with(style().key("b"), |ui| {
            ui.text("Save", style());
            ui.tip("Writes the file", TipOptions::DEFAULT)
        });
    });
    float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| {
        ui.button_with(style().key("b"), |ui| {
            ui.text("Save", style());
            ui.tip("Writes the file", TipOptions::DEFAULT)
        });
    });
    assert!(tip_shown(&ui) == "Writes the file" && ui.text_inside(float_node(&ui, "b") as usize) == "Save");
}
