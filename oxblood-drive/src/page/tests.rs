use oxblood_core::{Checked, Meaning, Role, Style, style};

use crate::{pretend::*, *};

/// The diff between two declarations, without the refs.
fn told(old: impl FnOnce(&mut Ui), new: impl FnOnce(&mut Ui)) -> String {
    let mut ui = small_window();
    let mut refs = Refs::new();
    hand_made(&mut ui, old);
    let a = page_of(&ui, false);
    a.learn(&mut refs);
    hand_made(&mut ui, new);
    let text = changes(&a, &page_of(&ui, false), &mut refs);
    refs.strip(text)
}

fn item(ui: &mut Ui, id: u64, name: &str) {
    ui.each(id, |ui| {
        ui.row(style().role(Role::ListItem).key(format!("i{id}")), |ui| ui.text(name, Style::DEFAULT));
    });
}

fn list() -> Style {
    style().role(Role::List).key("list")
}

#[test]
fn a_diff_tells_whats_gone_new_and_changed() {
    let text = told(
        |ui| {
            ui.text("Tasks", style().key("title"));
            ui.col(list(), |ui| {
                item(ui, 1, "Bread");
                item(ui, 2, "Milk");
            });
        },
        |ui| {
            ui.text("Tasks", style().key("title"));
            ui.col(list(), |ui| {
                item(ui, 2, "Oat milk");
                item(ui, 3, "Eggs");
            });
        },
    );
    assert_eq!(
        text,
        r##"- listitem "Bread" #i1
~ listitem "Oat milk" #i2 (was "Milk")
+ listitem "Eggs" #i3 in list #list
"##
    );
}

#[test]
fn a_diff_tells_another_order_in_one_line() {
    let text = told(
        |ui| {
            ui.col(list(), |ui| {
                item(ui, 1, "a");
                item(ui, 2, "b");
                item(ui, 3, "c");
            });
        },
        |ui| {
            ui.col(list(), |ui| {
                item(ui, 3, "c");
                item(ui, 1, "a");
                item(ui, 2, "b");
            });
        },
    );
    assert!(text.starts_with("* list #list order now ") && text.matches('\n').count() == 1, "{text}");
}

#[test]
fn long_lists_are_cut_and_shown_when_asked() {
    let mut ui = small_window();
    hand_made(&mut ui, |ui| {
        ui.col(list(), |ui| (0..30).for_each(|i| item(ui, i, &format!("n{i}"))));
    });
    let mut refs = Refs::new();
    let page = page_of(&ui, false);
    let text = page.text(&mut refs, Show::default());
    assert!(text.contains("\"n11\"") && !text.contains("\"n12\""), "{text}");
    assert!(text.contains("  … 18 more listitem, --full shows them\n"), "{text}");
    assert!(page.text(&mut refs, Show { full: true, ..Show::default() }).contains("\"n29\""));
}

#[test]
fn texts_are_quoted_on_one_line_and_cut_between_letters() {
    assert_eq!(quote("a \"b\"\nc", 80), "\"a \\\"b\\\"\\nc\"");
    assert_eq!(quote("äää", 3), "\"ä…\"");
}

#[test]
fn numbers_are_short() {
    let cases = [(40.0, "40"), (0.5, "0.5"), (-0.001, "0"), (33.333, "33.33"), (100.0, "100"), (12.345, "12.35")];
    for (x, text) in cases {
        assert_eq!(num(x), text);
    }
}

#[test]
fn widgets_that_describe_themselves_show_it() {
    let mut ui = small_window();
    hand_made(&mut ui, |ui| {
        ui.row(style().role(Role::Slider).label("Volume").key("vol"), |ui| {
            ui.describe(Meaning { now: 40.0, min: 0.0, max: 100.0, ..Meaning::DEFAULT });
        });
        ui.row(style().role(Role::Checkbox).label("Loud").key("loud"), |ui| {
            ui.describe(Meaning { checked: Checked::Mixed, required: true, ..Meaning::DEFAULT });
        });
        ui.row(style().role(Role::TextField).label("Pin").key("pin"), |ui| {
            ui.describe(Meaning { value: "1234".into(), secret: true, invalid: true, ..Meaning::DEFAULT });
        });
    });
    let mut refs = Refs::new();
    let page = page_of(&ui, false);
    let mut line = |i: usize| page.entries[i].line(&mut refs);
    assert!(line(1).ends_with(" slider \"Volume\" #vol = 40 [0..100]"));
    assert!(line(2).ends_with(" checkbox \"Loud\" #loud [mixed, required]"));
    assert!(line(3).ends_with(" textfield \"Pin\" #pin = (secret) [invalid]"));
}
