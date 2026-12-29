use std::rc::Rc;

use crate::{test_support::*, *};

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// A button that counts how often it was pressed.
fn save(ui: &mut Ui, off: bool, count: &mut u32) {
    ui.row(style(), |ui| *count += u32::from(ui.button("Save", style().disabled(off))));
}

#[test]
fn a_button_is_pressed_by_pointer_and_keyboard_but_not_when_its_disabled() {
    let mut ui = mono();
    let mut count = 0;
    kit_click(&mut ui, vec2(20.0, 16.0), |ui| save(ui, false, &mut count));
    assert_eq!(count, 1);
    let s = kit_sem(&ui, Role::Button, "Save", 0);
    assert!(s.active && s.focusable && s.focused && s.bounds.h == 32.0);
    assert!(!ui.focus_shown);
    kit_key(&mut ui, Key::Enter, |ui| save(ui, false, &mut count));
    kit_key(&mut ui, Key::Space, |ui| save(ui, false, &mut count));
    assert_eq!(count, 3);
    kit_click(&mut ui, vec2(20.0, 16.0), |ui| save(ui, true, &mut count));
    kit_key(&mut ui, Key::Enter, |ui| save(ui, true, &mut count));
    let gone = kit_sem(&ui, Role::Button, "Save", 0);
    assert!(count == 3 && gone.disabled && kit_look(&ui, &gone).opacity == OFF);
}

#[test]
fn a_press_is_seen_in_the_frame_it_comes_in() {
    let mut ui = mono();
    let c = ui.theme.colors(Tone::Plain);
    let bg = |ui: &Ui| kit_look(ui, &kit_sem(ui, Role::Button, "Save", 0)).bg;
    kit_run(&mut ui, vec![Event::Move(vec2(10.0, 10.0))], |ui| save(ui, false, &mut 0));
    assert_eq!(bg(&ui).r, c.hover.r);
    ui.begin(vec![press_at(10.0, 10.0, 1)], ui.now + 0.016);
    loop {
        save(&mut ui, false, &mut 0);
        if ui.finish() == Outcome::Painted {
            break;
        }
        ui.begin(Vec::new(), ui.now);
    }
    assert_eq!(bg(&ui).r, c.press.r);
}

#[test]
fn the_ring_is_only_there_for_the_keyboard() {
    let mut ui = mono();
    let view = |ui: &mut Ui| {
        ui.row(style(), |ui| {
            ui.button("a", style());
        });
    };
    kit_click(&mut ui, vec2(10.0, 10.0), view);
    assert_eq!(kit_look(&ui, &kit_sem(&ui, Role::Button, "a", 0)).shadow.color.a, 0.0);
    kit_key(&mut ui, Key::Tab, view);
    let l = kit_look(&ui, &kit_sem(&ui, Role::Button, "a", 0));
    assert!(l.shadow.color.r == ui.theme.ring.r && l.shadow.spread == 2.0);
}

#[test]
fn buttons_with_very_short_very_long_and_large_labels_keep_their_shape() {
    let mut ui = mono();
    kit_run(&mut ui, Vec::new(), |ui| {
        ui.col(style().w(200.0).align(Align::Start), |ui| {
            ui.button("i", style());
            ui.button(LONG_LABEL, style());
            ui.button("Big", style().size(28.0));
            ui.button("Small", style().size(10.0));
        });
    });
    let short = kit_sem(&ui, Role::Button, "i", 0).bounds;
    let long = kit_sem(&ui, Role::Button, LONG_LABEL, 0).bounds;
    assert!(short.h == 32.0 && short.w > 28.0);
    assert!(long.h == 32.0 && long.w == 200.0);
    assert_eq!(kit_sem(&ui, Role::Button, "Big", 0).bounds.h, 64.0);
    assert_eq!(kit_sem(&ui, Role::Button, "Small", 0).bounds.h, 23.0);
}

#[test]
fn a_toggle_button_stays_down() {
    let mut ui = mono();
    let mut bold = false;
    let view = |ui: &mut Ui, bold: &mut bool| {
        ui.row(style(), |ui| {
            ui.toggle_button("Bold", bold, style());
        });
    };
    kit_click(&mut ui, vec2(10.0, 10.0), |ui| view(ui, &mut bold));
    assert!(bold && kit_said(&ui, Role::Button, "Bold", 0).checked == Checked::On);
    kit_key(&mut ui, Key::Space, |ui| view(ui, &mut bold));
    assert!(!bold && kit_said(&ui, Role::Button, "Bold", 0).checked == Checked::Off);
}

#[test]
fn anything_can_be_in_a_button() {
    let mut ui = mono();
    let mut count = 0;
    kit_click(&mut ui, vec2(10.0, 10.0), |ui| {
        ui.row(style(), |ui| {
            let hit = ui.button_with(style().accent(), |ui| {
                ui.block(style().w(8.0).h(8.0));
                ui.text("Go", style());
            });
            count += u32::from(hit);
        });
    });
    assert!(count == 1 && kit_sem(&ui, Role::Button, "Go", 0).bounds.h == 32.0);
}

#[test]
fn tab_goes_to_a_group_once_and_arrows_go_through_it() {
    let mut ui = mono();
    let [mut a, mut b] = [false, false];
    for key in [Key::Tab, Key::Right, Key::Space, Key::Tab] {
        kit_key(&mut ui, key, |ui| {
            ui.row(style(), |ui| {
                ui.button_group(style(), |ui| {
                    ui.toggle_button("A", &mut a, style());
                    ui.toggle_button("B", &mut b, style());
                });
                ui.button("after", style());
            });
        });
    }
    assert!(!a && b);
    assert!(kit_sem(&ui, Role::Button, "after", 0).focused);
    // A line of one point between them and around
    let a = kit_sem(&ui, Role::Button, "A", 0).bounds;
    let b = kit_sem(&ui, Role::Button, "B", 0).bounds;
    assert!(a.x == 1.0 && a.y == 1.0 && b.x == a.right() + 1.0);
}

#[test]
fn a_link_is_pressed_like_a_button_can_be_read_and_has_the_hand() {
    let mut ui = mono();
    let mut count = 0;
    let view = |ui: &mut Ui, count: &mut u32| {
        ui.row(style(), |ui| *count += u32::from(ui.link("Read more", style())));
    };
    kit_click(&mut ui, vec2(10.0, 5.0), |ui| view(ui, &mut count));
    kit_key(&mut ui, Key::Enter, |ui| view(ui, &mut count));
    assert!(count == 2 && ui.input.cursor == Cursor::Pointer);
    assert!(kit_sem(&ui, Role::Link, "Read more", 0).focused);
    for t in [Theme::dark(), Theme::light(), Theme::light().with_accent(rgb(0xffd400))] {
        for tone in [Tone::Accent, Tone::Danger, Tone::Good, Tone::Plain] {
            for behind in [t.bg, t.panel, t.raised] {
                assert!(contrast(t.ink(tone), behind) >= 4.5);
            }
        }
    }
}

#[test]
fn a_tone_keeps_its_color_as_text_where_the_themes_panels_are_see_through() {
    for t in [Theme::dark(), Theme::light()] {
        let solid = Theme { panel: t.text.alpha(0.04).on(t.bg), raised: t.text.alpha(0.08).on(t.bg), ..t };
        let glass = Theme { panel: t.text.alpha(0.04), raised: t.text.alpha(0.08), ..t };
        for tone in [Tone::Accent, Tone::Danger, Tone::Good] {
            let ink = glass.ink(tone);
            assert!(contrast(ink, t.text) > 1.05 && contrast(solid.ink(tone), t.text) > 1.05);
            for behind in [t.bg, glass.panel.on(t.bg), glass.raised.on(glass.panel.on(t.bg))] {
                assert!(contrast(ink, behind) >= 4.5);
            }
        }
    }
}

#[test]
fn an_icon_button_is_square_and_has_a_name() {
    let mut ui = mono();
    let mut on = false;
    kit_click(&mut ui, vec2(16.0, 16.0), |ui| {
        ui.row(style(), |ui| {
            ui.icon_toggle("Star", STAR_PATH, &mut on, style());
        });
    });
    let b = kit_sem(&ui, Role::Button, "Star", 0).bounds;
    assert!(on && b.w == 32.0 && b.h == 32.0);
    assert_eq!(kit_said(&ui, Role::Button, "Star", 0).checked, Checked::On);
}
