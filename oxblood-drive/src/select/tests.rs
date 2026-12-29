use oxblood_core::{MonoFonts, Role, Style, style};

use crate::{pretend::*, *};

fn selected(ui: &Ui, text: &str) -> String {
    let mut refs = Refs::new();
    page_of(ui, false).learn(&mut refs);
    let sems = ui.semantics();
    match pick(ui, &sems, &mut refs, text) {
        // Without the ref
        Ok(i) => describe_sem(ui, &sems[i], &mut refs)[5..].to_owned(),
        Err(refused) => refused.why,
    }
}

fn button() -> Style {
    style().role(Role::Button).pressable(true)
}

fn some_rows() -> Ui {
    let mut ui = Ui::new(std::rc::Rc::new(MonoFonts));
    hand_made(&mut ui, |ui| {
        ui.col(style().key("tasks").role(Role::List).label("Tasks"), |ui| {
            for i in 0..2 {
                ui.row(style().key(format!("t{i}")).role(Role::ListItem).label(format!("Task {i}")), |ui| {
                    ui.text(&format!("{i} left"), Style::DEFAULT);
                    ui.row(button().label("Delete"), |_| {});
                });
            }
        });
        ui.row(button().key("save"), |ui| ui.text("Save all", Style::DEFAULT));
    });
    ui
}

#[test]
fn selectors_find_by_key_role_name_pattern_and_place() {
    let ui = some_rows();
    for text in ["#save", "save", "button \"Save all\"", "\"Save all\"", "Save all", "button /^save/i", "button#save"] {
        assert_eq!(selected(&ui, text), "button \"Save all\" #save", "{text}");
    }
    assert_eq!(selected(&ui, "#t1 button"), "button \"Delete\"");
    assert_eq!(selected(&ui, "list listitem nth=2"), "listitem \"Task 1\" #t1");
    assert_eq!(selected(&ui, "text /1 left/"), "text \"1 left\"");
}

#[test]
fn more_than_one_match_lists_them_with_whats_around() {
    let mut refs = Refs::new();
    let ui = some_rows();
    let sems = ui.semantics();
    let why = pick(&ui, &sems, &mut refs, "button \"Delete\"").unwrap_err().why;
    let [a, b, in_a, in_b] = [4, 7, 2, 5].map(|i| describe_sem(&ui, &sems[i], &mut refs));
    assert_eq!(
        why,
        format!("2 nodes match button \"Delete\". Use a ref or a key, or add nth=1:\n  {a} in {in_a}\n  {b} in {in_b}")
    );
}

#[test]
fn a_miss_says_whats_near() {
    let ui = some_rows();
    let why = selected(&ui, "#sav");
    assert!(why.starts_with("nothing matches #sav. Near:\n  e") && why.ends_with("button \"Save all\" #save"), "{why}");
    assert_eq!(selected(&ui, "#qqqqqqq"), "nothing matches #qqqqqqq. snap shows what's there.");
}

#[test]
fn broken_selectors_say_whats_broken() {
    let ui = some_rows();
    assert_eq!(selected(&ui, "button \"Save"), "selector button \"Save: the \" isn't closed");
    assert_eq!(selected(&ui, "text /(a)/"), "selector text /(a)/: groups and counts aren't supported, write a|b");
    assert_eq!(selected(&ui, ""), "the selector is empty. In a shell quote it: '#save'");
    assert_eq!(selected(&ui, "button nth=0"), "selector button nth=0: nth counts from 1, like nth=2");
}

#[test]
fn patterns() {
    for (pattern, text, any_case, fits) in [
        ("^\\d+ left$", "12 left", false, true),
        ("^\\d+ left$", "x12 left", false, false),
        ("a|b$", "xb", false, true),
        ("a|b$", "bx", false, false),
        ("[a-c]x?z", "bz", false, true),
        ("[^a-c]z", "bz", false, false),
        ("SAVE", "save it", true, true),
        ("", "anything", false, true),
    ] {
        assert_eq!(pattern_fits(pattern, text, any_case), fits, "{pattern} on {text}");
    }
    assert_eq!(pattern_fault("[a"), Some("[ without ]"));
    assert_eq!(pattern_fault("a[]]b*"), None);
}

#[test]
fn a_ref_stays_with_its_node_and_says_what_it_was_when_the_node_is_gone() {
    let mut ui = some_rows();
    let mut refs = Refs::new();
    page_of(&ui, false).learn(&mut refs);
    let sems = ui.semantics();
    let save = pick(&ui, &sems, &mut refs, "#save").unwrap();
    let save = refs.name(sems[save].id);
    hand_made(&mut ui, |ui| {
        ui.text("Saved", Style::DEFAULT);
        ui.row(button().key("save"), |ui| ui.text("Save again", Style::DEFAULT));
    });
    let sems = ui.semantics();
    let again = pick(&ui, &sems, &mut refs, &save).unwrap();
    assert_eq!(describe_sem(&ui, &sems[again], &mut refs), format!("{save} button \"Save again\" #save"));
    hand_made(&mut ui, |ui| ui.text("Saved", Style::DEFAULT));
    let why = pick(&ui, &ui.semantics(), &mut refs, &save).unwrap_err().why;
    assert!(why.starts_with(&format!("{save} is gone. It was button \"Save all\" #save.")), "{why}");
}

#[test]
fn a_name_means_the_field_and_not_the_title_above_it() {
    let mut ui = Ui::new(std::rc::Rc::new(MonoFonts));
    ui.begin(vec![], 0.0);
    ui.text("City", Style::DEFAULT);
    ui.row(style().role(Role::TextField).label("City").focusable(true), |_| {});
    ui.finish();
    assert!(selected(&ui, "City").starts_with("textfield"));
    assert!(selected(&ui, "text \"City\"").starts_with("text "));
}

#[test]
fn a_key_that_isnt_one_word_is_printed_so_that_it_can_be_used() {
    let mut ui = Ui::new(std::rc::Rc::new(MonoFonts));
    let keys = ["Soft mirror", "a\"b", "c#d", "plain", "e/f g\\h"];
    hand_made(&mut ui, |ui| {
        for key in keys {
            ui.row(style().key(key).role(Role::Button).label("x"), |_| {});
        }
    });
    for key in keys {
        let text = key_text(key);
        assert_eq!(selected(&ui, &text), format!("button \"x\" {text}"));
        assert_eq!(selected(&ui, &format!("button{text}")), format!("button \"x\" {text}"));
    }
    assert_eq!(key_text("plain"), "#plain");
    assert_eq!(key_text("Soft mirror"), "#\"Soft mirror\"");
}
