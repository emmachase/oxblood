use std::rc::Rc;

use crate::{test_support::*, *};

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

fn remember(ui: &mut Ui, on: &mut bool, changes: &mut u32, around: Style) {
    ui.col(around, |ui| *changes += u32::from(ui.checkbox("Remember", on, style())));
}

#[test]
fn a_checkbox_changes_by_pointer_label_and_space() {
    let mut ui = mono();
    let mut on = false;
    let mut changes = 0;
    // On the text, not on the box
    kit_click(&mut ui, vec2(60.0, 12.0), |ui| remember(ui, &mut on, &mut changes, style()));
    assert!(on && changes == 1 && kit_said(&ui, Role::Checkbox, "Remember", 0).checked == Checked::On);
    kit_key(&mut ui, Key::Space, |ui| remember(ui, &mut on, &mut changes, style()));
    assert!(!on && changes == 2 && kit_said(&ui, Role::Checkbox, "Remember", 0).checked == Checked::Off);
    let off = style().role(Role::Group).disabled(true);
    kit_click(&mut ui, vec2(60.0, 12.0), |ui| remember(ui, &mut on, &mut changes, off.clone()));
    let s = kit_sem(&ui, Role::Checkbox, "Remember", 0);
    assert!(!on && changes == 2 && s.disabled);
    assert!(near(kit_look(&ui, &s).opacity, OFF, 0.001));
}

#[test]
fn a_mixed_checkbox_turns_all_on_first() {
    let mut ui = mono();
    let mut state = Checked::Mixed;
    let view = |ui: &mut Ui, state: &mut Checked| {
        ui.checkbox_mixed("All", state, style());
    };
    kit_run(&mut ui, Vec::new(), |ui| view(ui, &mut state));
    assert!(state == Checked::Mixed && kit_said(&ui, Role::Checkbox, "All", 0).checked == Checked::Mixed);
    let seen = [(); 3].map(|()| {
        kit_click(&mut ui, vec2(8.0, 12.0), |ui| view(ui, &mut state));
        state
    });
    assert_eq!(seen, [Checked::On, Checked::Off, Checked::On]);
}

#[test]
fn a_checkbox_can_do_without_a_text_and_wraps_a_long_one_beside_the_box() {
    let mut ui = mono();
    let mut a = false;
    let mut b = false;
    kit_run(&mut ui, Vec::new(), |ui| {
        ui.col(style().w(200.0).align(Align::Start), |ui| {
            ui.checkbox("", &mut a, style().label("Row 1"));
            ui.checkbox(LONG_LABEL, &mut b, style());
        });
    });
    assert_eq!(kit_sem(&ui, Role::Checkbox, "Row 1", 0).bounds.w, 18.0);
    let long = kit_sem(&ui, Role::Checkbox, LONG_LABEL, 0);
    assert!(long.bounds.w <= 200.0 && long.bounds.h > 60.0);
    // The box is in the middle of the first line, which is 14 * 1.4 high
    let cell = &ui.nodes[ui.nodes[long.node as usize].first as usize];
    let shown = |n: u32| ui.kept[ui.nodes[n as usize].kept as usize].shown;
    assert!((shown(cell.first).center().y - (shown(cell.next).y + 9.8)).abs() < 0.6);
}

/// Where the first node with this key is, from the `from`th on.
fn shown_of(ui: &Ui, key: &str, from: u32) -> Rect {
    let n = ui.nodes[from as usize..].iter().find(|n| n.style.key == *key).expect("a node with the key");
    ui.kept[n.kept as usize].shown
}

#[test]
fn a_switch_slides_its_thumb_which_gets_longer_while_its_held() {
    let mut ui = mono();
    let mut on = false;
    let view = |ui: &mut Ui, on: &mut bool| {
        ui.row(style(), |ui| {
            ui.switch("Wifi", on, style());
        });
    };
    kit_run(&mut ui, Vec::new(), |ui| view(ui, &mut on));
    let s = kit_sem(&ui, Role::Switch, "Wifi", 0);
    let thumb = shown_of(&ui, "thumb", s.node);
    // 5 + 0.6 * 14 characters, a gap of 8 and a track of 36 by 20 with 3 around the thumb
    assert!(thumb.w == 14.0 && near(thumb.x, 4.0 * 8.4 + 8.0 + 3.0, 0.01));
    let at = vec2(s.bounds.right() - 5.0, s.bounds.center().y);
    kit_run(&mut ui, vec![press_at(at.x, at.y, 1)], |ui| view(ui, &mut on));
    assert!(!on && shown_of(&ui, "thumb", s.node).w == 18.0);
    kit_run(&mut ui, vec![release_at(at.x, at.y)], |ui| view(ui, &mut on));
    let moved = shown_of(&ui, "thumb", s.node);
    assert!(on && moved.w == 14.0 && near(moved.x, 4.0 * 8.4 + 8.0 + 36.0 - 3.0 - 14.0, 0.01));
    kit_key(&mut ui, Key::Enter, |ui| view(ui, &mut on));
    assert!(!on && kit_said(&ui, Role::Switch, "Wifi", 0).checked == Checked::Off);
}

#[test]
fn radio_buttons_arrows_choose_and_go_around_tab_stops_once() {
    let mut ui = mono();
    let mut size = 1;
    let mut seen = Vec::new();
    for key in [Key::Tab, Key::Down, Key::Down, Key::Up, Key::Home, Key::End, Key::Tab] {
        kit_key(&mut ui, key, |ui| {
            ui.col(style(), |ui| {
                ui.radio_group("Size", &mut size, &["Small", "Medium", "Large"], style());
                ui.button("after", style());
            });
        });
        seen.push(size);
    }
    assert_eq!(seen, [1, 2, 0, 2, 0, 2, 2]);
    assert!(kit_sem(&ui, Role::Button, "after", 0).focused);
    let large = kit_said(&ui, Role::Radio, "Large", 0);
    assert!(large.checked == Checked::On && large.pos == 3 && large.count == 3);
    assert_eq!(kit_said(&ui, Role::Radio, "Small", 0).checked, Checked::Off);
    assert_eq!(kit_sem(&ui, Role::RadioGroup, "Size", 0).named, NameFrom::Label);
}

#[test]
fn radio_buttons_a_press_chooses_and_takes_the_focus_and_none_can_be_chosen() {
    let mut ui = mono();
    let mut size = 99;
    let mut changes = 0;
    let view = |ui: &mut Ui, size: &mut usize, changes: &mut u32| {
        *changes += u32::from(ui.radio_group("Size", size, &["Small", "Medium"], style()));
    };
    kit_key(&mut ui, Key::Tab, |ui| view(ui, &mut size, &mut changes));
    assert!(size == 99 && kit_sem(&ui, Role::Radio, "Small", 0).focused);
    assert_eq!(kit_said(&ui, Role::Radio, "Small", 0).checked, Checked::Off);
    let at = kit_sem(&ui, Role::Radio, "Medium", 0).bounds.center();
    for _ in 0..2 {
        kit_click(&mut ui, at, |ui| view(ui, &mut size, &mut changes));
    }
    assert!(size == 1 && changes == 1 && kit_sem(&ui, Role::Radio, "Medium", 0).focused && !ui.focus_shown);
}

#[test]
fn the_marker_of_a_segmented_control_is_under_the_chosen_one_and_goes_there_on_the_press() {
    let mut ui = mono();
    let mut chosen = 0;
    let view = |ui: &mut Ui, chosen: &mut usize| {
        ui.row(style(), |ui| {
            ui.segmented("View", chosen, &["List", "Grid", "Columns"], style());
        });
    };
    kit_run(&mut ui, Vec::new(), |ui| view(ui, &mut chosen));
    let list = kit_sem(&ui, Role::Radio, "List", 0).bounds;
    let last = kit_sem(&ui, Role::Radio, "Columns", 0).bounds;
    assert_eq!(list.w, last.w);
    assert!(shown_of(&ui, "at", 0) == list && list.h == 26.0);
    let at = last.center();
    kit_run(&mut ui, vec![press_at(at.x, at.y, 1)], |ui| view(ui, &mut chosen));
    assert!(chosen == 2 && shown_of(&ui, "at", 0) == last);
    kit_run(&mut ui, vec![release_at(at.x, at.y)], |ui| view(ui, &mut chosen));
    kit_key(&mut ui, Key::Left, |ui| view(ui, &mut chosen));
    assert!(chosen == 1 && shown_of(&ui, "at", 0) == kit_sem(&ui, Role::Radio, "Grid", 0).bounds);
}

#[test]
fn chosen_texts_can_be_read_on_whats_behind_them() {
    for t in [Theme::dark(), Theme::light()] {
        assert!(contrast(t.text, if t.is_dark() { t.line } else { t.panel }) >= 4.5);
    }
}

#[test]
fn the_ring_of_a_checked_box_stands_off_from_its_color() {
    let mut ui = mono();
    let mut on = true;
    kit_key(&mut ui, Key::Tab, |ui| {
        ui.checkbox("On", &mut on, style());
    });
    let row = kit_sem(&ui, Role::Checkbox, "On", 0).node as usize;
    let square = ui.nodes[ui.nodes[row].first as usize].first as usize;
    let look = ui.kept[ui.nodes[square].kept as usize].look();
    assert!(look.shadow.spread == 2.0 && look.shadow.color.a == 1.0);
    assert!(look.border == 2.0 && look.border_color.r == ui.theme.bg.r);
}
