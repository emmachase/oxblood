use std::rc::Rc;

use super::*;
use crate::test_support::*;

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

#[test]
fn progress_is_as_long_as_its_part_and_says_it() {
    let mut ui = mono();
    for part in [0.0, 0.25, 1.0, 7.0, UNSET] {
        kit_run(&mut ui, Vec::new(), |ui| ui.row(style().w(200.0), |ui| ui.progress("Loading", part, style())));
        let s = kit_sem(&ui, Role::Progress, "Loading", 0);
        let first = ui.nodes[s.node as usize].first as usize;
        let fill = ui.kept[ui.nodes[first].kept as usize].shown;
        let want = or_else(part, 0.0).min(1.0);
        assert!(s.bounds.w == 200.0 && fill.w == want * 200.0);
        assert_eq!(kit_said(&ui, Role::Progress, "Loading", 0).now, want);
    }
    assert_eq!(kit_said(&ui, Role::Progress, "Loading", 0).value, "0%");
}

#[test]
fn whats_busy_asks_for_frames_and_hardly_any_with_reduced_motion() {
    for reduced in [false, true] {
        let mut ui = mono();
        ui.reduced_motion = reduced;
        // The first two are one frame, because the bar learns its size in it
        for i in 0..6 {
            ui.begin(Vec::new(), f64::from(i) * 0.5);
            ui.progress_busy("Working", style());
            ui.skeleton(style());
            ui.finish();
        }
        assert!(kit_said(&ui, Role::Progress, "Working", 0).busy);
        assert!(!ui.unsettled);
        let wait = ui.wake_at - ui.now;
        assert!(if reduced { !ui.awake && wait > 0.05 && wait < 0.08 } else { ui.awake });
    }
}

#[test]
fn a_chip_is_on_or_off_a_tag_goes_away() {
    let mut ui = mono();
    let mut on = false;
    let mut gone = 0;
    let view = |ui: &mut Ui, on: &mut bool, gone: &mut u32| {
        ui.row(style(), |ui| {
            ui.chip("Unread", on, style());
            *gone += u32::from(ui.tag("Ada", style()));
        });
    };
    kit_click(&mut ui, vec2(20.0, 10.0), |ui| view(ui, &mut on, &mut gone));
    assert!(on && kit_said(&ui, Role::Checkbox, "Unread", 0).checked == Checked::On);
    let cross = kit_sem(&ui, Role::Button, "×", 0).bounds.center();
    kit_click(&mut ui, cross, |ui| view(ui, &mut on, &mut gone));
    assert!(gone == 1 && kit_sem(&ui, Role::ListItem, "Ada", 0).focused);
    kit_key(&mut ui, Key::Delete, |ui| view(ui, &mut on, &mut gone));
    assert_eq!(gone, 2);
}

#[test]
fn initials_are_those_of_the_first_and_last_word() {
    assert_eq!(initials("Ada Lovelace"), "AL");
    assert_eq!(initials("ada"), "A");
    assert_eq!(initials("  Jean  le Rond d'Alembert "), "JD");
    assert_eq!(initials(""), "");
    assert_eq!(initials("Émile Zola"), "ÉZ");
    for i in 0..40 {
        let hue = name_hue(&i.to_string());
        for bg in [oklch(0.42, 0.08, hue), oklch(0.86, 0.06, hue)] {
            assert!(contrast(bg.readable(), bg) >= 4.5);
        }
    }
}

#[test]
fn small_things_have_a_role_a_name_and_a_size_that_follows_the_text() {
    let mut ui = mono();
    kit_run(&mut ui, Vec::new(), |ui| {
        ui.row(style().align(Align::Center), |ui| {
            ui.badge("3", style());
            ui.badge("1000", style());
            ui.avatar("Ada Lovelace", style().w(40.0));
            ui.separator_up(style());
            ui.key_hint("Ctrl++", style());
            ui.col(style().w(50.0), |ui| ui.separator(style()));
        });
    });
    let small = kit_sem(&ui, Role::Status, "3", 0).bounds;
    assert!(small.w == small.h && kit_sem(&ui, Role::Status, "1000", 0).bounds.w > small.w);
    let face = kit_sem(&ui, Role::Image, "Ada Lovelace", 0).bounds;
    assert!(face.w == 40.0 && face.h == 40.0);
    assert_eq!(kit_sem(&ui, Role::Separator, "", 0).bounds.w, 1.0);
    assert_eq!(kit_sem(&ui, Role::Separator, "", 1).bounds.w, 50.0);
    let hint = kit_sem(&ui, Role::Text, "Ctrl++", 0);
    let caps = ui.nodes.iter().filter(|n| n.parent == hint.node).count();
    assert_eq!(caps, 2);
}

#[test]
fn a_card_is_pressed_as_a_whole_but_not_by_the_button_in_it() {
    let mut ui = mono();
    let mut opened = 0;
    let mut deleted = 0;
    for at in [vec2(5.0, 5.0), vec2(30.0, 30.0)] {
        kit_click(&mut ui, at, |ui| {
            ui.row(style(), |ui| {
                let hit = ui.card_button(style().label("Photo"), |ui| {
                    deleted += u32::from(ui.button("Delete", style()));
                });
                opened += u32::from(hit);
            });
        });
    }
    assert!(opened == 1 && deleted == 1);
}

#[test]
fn stars_are_pressed_taken_back_and_moved_by_arrows() {
    let mut ui = mono();
    let mut stars = 2;
    let mut seen = Vec::new();
    let view = |ui: &mut Ui, stars: &mut usize| {
        ui.row(style(), |ui| {
            ui.rating("Quality", stars, 5, style());
        });
    };
    // 21 points each
    for x in [70.0, 70.0, 100.0] {
        kit_click(&mut ui, vec2(x, 10.0), |ui| view(ui, &mut stars));
        seen.push(stars);
    }
    for key in [Key::Right, Key::Left, Key::Home, Key::Left] {
        kit_key(&mut ui, key, |ui| view(ui, &mut stars));
        seen.push(stars);
    }
    assert_eq!(seen, [4, 3, 5, 5, 4, 0, 0]);
    let said = kit_said(&ui, Role::Slider, "Quality", 0);
    assert!(said.value == "0" && said.max == 5.0);
}

#[test]
fn rings_and_spinners_are_named_square_and_only_spinners_never_rest() {
    let mut ui = mono();
    kit_run(&mut ui, Vec::new(), |ui| {
        ui.row(style(), |ui| {
            ui.progress_ring("Battery", 0.8, style().w(48.0));
            ui.spinner("Saving", style());
        });
    });
    let ring = kit_sem(&ui, Role::Progress, "Battery", 0);
    assert!(ring.bounds.w == 48.0 && ring.bounds.h == 48.0);
    assert_eq!(kit_said(&ui, Role::Progress, "Battery", 0).value, "80%");
    let spin = kit_sem(&ui, Role::Progress, "Saving", 0);
    assert!(spin.bounds.w == 18.0 && spin.bounds.h == 18.0 && kit_said(&ui, Role::Progress, "Saving", 0).busy);
    assert!(ui.awake);
    kit_run(&mut ui, Vec::new(), |ui| {
        ui.row(style(), |ui| ui.progress_ring("Battery", 0.8, style().w(48.0)));
    });
    assert!(ui.wake_at == NEVER && !ui.awake);
}
