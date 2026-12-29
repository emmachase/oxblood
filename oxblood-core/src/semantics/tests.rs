use std::rc::Rc;

use crate::{test_support::*, *};

/// Declares one frame with `body` inside.
fn declare(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ui.begin(Vec::new(), 0.0);
    body(ui);
    ui.finish();
}

fn new_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

fn button() -> Style {
    style().role(Role::Button).pressable(true)
}

#[test]
fn a_button_is_named_by_whats_inside_unless_it_has_a_label() {
    let mut ui = new_ui();
    declare(&mut ui, |ui| {
        ui.row(button(), |ui| {
            ui.text("Save", style());
            ui.text("all", style());
        });
        ui.row(button().label("Close"), |ui| ui.text("x", style()));
    });
    assert_eq!(
        told(&ui),
        "0 window\n1 button 'Save all'\n2 text 'Save' folded\n2 text 'all' folded\n1 button 'Close'\n2 text 'x' folded\n"
    );
}

#[test]
fn boxes_that_only_lay_out_are_left_out() {
    let mut ui = new_ui();
    declare(&mut ui, |ui| {
        ui.col(style(), |ui| ui.row(style(), |ui| ui.text("deep", style())));
        ui.col(style().key("side"), |ui| ui.text("next", style()));
    });
    assert_eq!(told(&ui), "0 window\n1 text 'deep'\n1 box\n2 text 'next'\n");
}

#[test]
fn what_a_widget_says_about_itself_is_there_but_not_a_password() {
    let mut ui = new_ui();
    declare(&mut ui, |ui| {
        ui.row(style().role(Role::TextField).label("Email"), |ui| {
            ui.describe(Meaning { value: "a@b.c".into(), invalid: true, ..Meaning::DEFAULT });
        });
        ui.row(style().role(Role::TextField).label("Password"), |ui| {
            ui.describe(Meaning { value: "hunter2".into(), secret: true, ..Meaning::DEFAULT });
        });
    });
    assert_eq!(told(&ui), "0 window\n1 textfield 'Email' = a@b.c\n1 textfield 'Password'\n");
    let list = ui.semantics();
    assert!(ui.said[list[1].said as usize].meaning.invalid);
}

#[test]
fn a_field_can_be_named_by_a_text_elsewhere() {
    let mut ui = new_ui();
    declare(&mut ui, |ui| {
        ui.text("Your name", style().key("caption"));
        let caption = ui.nodes[ui.nodes.len() - 1].id;
        ui.row(style().role(Role::TextField), |ui| {
            ui.describe(Meaning { value: "Ann".into(), labelled_by: caption, ..Meaning::DEFAULT });
        });
    });
    assert_eq!(told(&ui), "0 window\n1 text 'Your name'\n1 textfield 'Your name' = Ann\n");
}

#[test]
fn a_disabled_container_without_a_name_still_disables_what_is_in_it() {
    let mut ui = new_ui();
    declare(&mut ui, |ui| ui.col(style().disabled(true), |ui| ui.row(button().label("Go"), |_| {})));
    assert!(told(&ui).ends_with("button 'Go' off\n"));
}

#[test]
fn everything_in_something_disabled_is_disabled() {
    let mut ui = new_ui();
    declare(&mut ui, |ui| {
        ui.col(style().role(Role::Group).disabled(true), |ui| ui.row(button().label("Go"), |_| {}));
    });
    assert_eq!(told(&ui), "0 window\n1 group off\n2 button 'Go' off\n");
}

#[test]
fn descriptions_dont_outlive_their_frame() {
    let mut ui = new_ui();
    let checkbox = || style().role(Role::Checkbox).label("A");
    declare(&mut ui, |ui| {
        ui.row(checkbox(), |ui| ui.describe(Meaning { checked: Checked::On, ..Meaning::DEFAULT }));
    });
    declare(&mut ui, |ui| ui.row(checkbox(), |_| {}));
    assert!(ui.said.is_empty() && ui.semantics()[1].said == NIL);
}

#[test]
fn every_role_has_a_name_of_its_own() {
    for (i, role) in ROLES.iter().enumerate() {
        assert!(ROLES[..i].iter().all(|other| other.name() != role.name()));
    }
}

#[test]
fn an_icon_that_only_decorates_leaves_no_space_in_a_buttons_name() {
    let mut ui = kit_ui(400.0, 300.0);
    kit_frame(&mut ui, Vec::new(), 0.0, |ui| {
        ui.row(button().key("b"), |ui| {
            ui.icon("M4 12h16", style().label(" "));
            ui.text("History", style());
        });
    });
    assert_eq!(ui.text_inside(ui.find_node(top_id("b")) as usize), "History");
}
