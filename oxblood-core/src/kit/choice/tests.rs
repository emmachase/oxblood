use std::rc::Rc;

use crate::{test_support::*, *};

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Plan {
    Month,
    Year,
    Life,
    Never,
}

fn plans(ui: &mut Ui, plan: &mut Plan, changes: &mut u32, off: Plan) {
    ui.choices("Plan", style().flow(Flow::Row), |ui| {
        for (i, p) in [Plan::Month, Plan::Year, Plan::Life].into_iter().enumerate() {
            // Not right in the group, as in a grid with sections
            ui.col(style(), |ui| {
                ui.choice(style().key(format!("plan {i}")).pad(10.0).disabled(p == off), |ui| {
                    *changes += u32::from(ui.choose(plan, p));
                    ui.choice_mark();
                    ui.block(style().w(20.0).h(20.0));
                    ui.col(style(), |ui| {
                        ui.text(&format!("Plan {i}"), style());
                        ui.text(&format!("About {i}"), style());
                    });
                });
            });
        }
    });
    ui.button("after", style());
}

#[test]
fn choices_with_anything_in_them_arrows_go_around_past_disabled_ones_tab_stops_once() {
    let mut ui = mono();
    let mut plan = Plan::Month;
    let mut changes = 0;
    let mut seen = String::new();
    for key in [Key::Tab, Key::Right, Key::Down, Key::Left, Key::Home, Key::End, Key::Tab] {
        kit_key(&mut ui, key, |ui| plans(ui, &mut plan, &mut changes, Plan::Never));
        let now = match plan {
            Plan::Month => "0",
            Plan::Year => "1",
            Plan::Life => "2",
            Plan::Never => "-",
        };
        seen.push_str(now);
        if key != Key::Tab {
            assert_eq!(ui.focus, kit_sem(&ui, Role::Radio, &format!("Plan {now} About {now}"), 0).id);
        }
    }
    assert!(seen == "0121022" && changes == 5, "{seen} {changes}");
    assert!(kit_sem(&ui, Role::Button, "after", 0).focused);
    let last = kit_said(&ui, Role::Radio, "Plan 2 About 2", 0);
    assert!(last.checked == Checked::On && last.pos == 3 && last.count == 3);
    assert_eq!(kit_said(&ui, Role::Radio, "Plan 0 About 0", 0).checked, Checked::Off);
    assert_eq!(kit_sem(&ui, Role::RadioGroup, "Plan", 0).named, NameFrom::Label);

    // Back to the chosen one, and past the one in the middle
    let back = type_key(Key::Tab, WITH_SHIFT);
    kit_run(&mut ui, vec![back], |ui| plans(ui, &mut plan, &mut changes, Plan::Year));
    assert!(kit_sem(&ui, Role::Radio, "Plan 2 About 2", 0).focused);
    kit_key(&mut ui, Key::Up, |ui| plans(ui, &mut plan, &mut changes, Plan::Year));
    assert!(plan == Plan::Month && kit_sem(&ui, Role::Radio, "Plan 0 About 0", 0).focused);
}

#[test]
fn a_choice_is_pressed_anywhere_in_it_and_none_can_be_the_chosen_one() {
    let mut ui = mono();
    let mut plan = Plan::Never;
    let mut changes = 0;
    kit_key(&mut ui, Key::Tab, |ui| plans(ui, &mut plan, &mut changes, Plan::Month));
    assert!(plan == Plan::Never && kit_sem(&ui, Role::Radio, "Plan 1 About 1", 0).focused);
    let b = kit_sem(&ui, Role::Radio, "Plan 2 About 2", 0).bounds;
    for _ in 0..2 {
        let corner = vec2(b.right() - 3.0, b.bottom() - 3.0);
        kit_click(&mut ui, corner, |ui| plans(ui, &mut plan, &mut changes, Plan::Month));
    }
    assert!(plan == Plan::Life && changes == 1);
    assert!(kit_sem(&ui, Role::Radio, "Plan 2 About 2", 0).focused && !ui.focus_shown);
    let off = kit_sem(&ui, Role::Radio, "Plan 0 About 0", 0).bounds.center();
    kit_click(&mut ui, off, |ui| plans(ui, &mut plan, &mut changes, Plan::Month));
    assert!(plan == Plan::Life && changes == 1);
}

#[test]
fn a_choice_can_be_a_column_and_a_row_of_the_apps_too() {
    let mut ui = kit_ui(400.0, 300.0);
    let mut on = false;
    kit_frame(&mut ui, Vec::new(), 0.0, |ui| {
        ui.choice(style().key("card").flow(Flow::Column).gap(5.0), |ui| {
            ui.flip(&mut on);
            ui.block(style().key("top").w(40.0).h(30.0));
            ui.block(style().key("under").w(40.0).h(10.0));
        });
        ui.row(style().key("row").flow(Flow::Column), |ui| {
            ui.block(style().key("first").h(10.0));
            ui.block(style().key("second").h(10.0));
        });
    });
    let [top, under, first, second] = ["top", "under", "first", "second"].map(|key| test_rect(&ui, key));
    assert!(top.x == under.x && under.y - top.y == 35.0 && second.y - first.y == 10.0);
}

#[test]
fn a_switch_and_a_checkbox_with_a_picture_and_a_description() {
    let mut ui = mono();
    let mut wifi = false;
    let mut news = true;
    let mut changes = 0;
    for key in [Key::Tab, Key::Space, Key::Tab, Key::Space] {
        kit_key(&mut ui, key, |ui| {
            ui.col(style(), |ui| {
                ui.choice(style().label("Wi-Fi").w(Len::Fill).justify(Justify::Between), |ui| {
                    changes += u32::from(ui.flip(&mut wifi));
                    ui.text("Home network", style());
                    ui.choice_mark();
                });
                ui.choice(style(), |ui| {
                    changes += u32::from(ui.check(&mut news));
                    ui.choice_mark();
                    ui.text("News", style());
                });
            });
        });
    }
    assert!(wifi && !news && changes == 2);
    assert_eq!(kit_said(&ui, Role::Switch, "Wi-Fi", 0).checked, Checked::On);
    assert_eq!(kit_said(&ui, Role::Checkbox, "News", 0).checked, Checked::Off);
}
