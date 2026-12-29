//! A small app through the real input, layout and motion, as a test in an app does it. Only the font is made up.

use std::rc::Rc;

use oxblood_core::{Len, MonoFonts, Place, Role, Rows, Style, Ui, look, style};

use crate::*;

#[derive(Default)]
struct Notes {
    count: i64,
    asking: bool,
    picked: u64,
    toast_until: f64,
    spins: bool,
}

fn notes_button(ui: &mut Ui, label: &str, off: bool) -> bool {
    let mut hit = false;
    let button = style().label(label).role(Role::Button).pressable(true).focusable(true).disabled(off);
    ui.row(button.pad(8.0).bg(ui.theme.panel), |ui| {
        hit = ui.clicked();
        ui.text(label, Style::DEFAULT);
    });
    hit
}

fn notes_view(app: &mut Notes, ui: &mut Ui) {
    ui.col(style().key("all").fill().gap(16.0).pad(20.0), |ui| {
        ui.text(&app.count.to_string(), style().key("count").size(48.0));
        ui.row(style().key("bar").gap(8.0), |ui| {
            if notes_button(ui, "Less", app.count == 0) {
                app.count -= 1;
            }
            if notes_button(ui, "More", false) {
                app.count += 1;
            }
            if notes_button(ui, "Ask", false) {
                app.asking = true;
            }
            if notes_button(ui, "Save", false) {
                app.toast_until = ui.now + 2.0;
            }
        });
        let lines = style().key("lines").role(Role::List).label("Lines").h(Len::Px(120.0)).scroll_y(true);
        ui.col(lines, |ui| {
            for i in 0..12 {
                ui.each(i, |ui| {
                    let line = style().role(Role::ListItem).label(format!("Line {i}")).pressable(true).h(Len::Px(30.0));
                    ui.row(line, |ui| {
                        if ui.clicked() {
                            app.picked = i;
                        }
                    });
                });
            }
        });
        if app.toast_until > ui.now {
            ui.text("Saved", style().key("toast").role(Role::Status));
            ui.wake_in(app.toast_until - ui.now);
        }
        if app.asking {
            let dialog = style()
                .key("dlg")
                .role(Role::Dialog)
                .label("Sure?")
                .modal(true)
                .pressable(true)
                .place(Place::Center)
                .w(Len::Px(500.0))
                .h(Len::Px(400.0))
                .bg(ui.theme.panel)
                .enter(look().opacity(0.0).y(20.0))
                .exit(look().opacity(0.0));
            ui.col(dialog, |ui| {
                if notes_button(ui, "Yes", false) {
                    app.asking = false;
                }
            });
        }
        if app.spins {
            ui.awake = true;
        }
    });
}

struct Desk {
    app: Notes,
    ui: Ui,
    d: Drive,
}

fn desk() -> Desk {
    Desk { app: Notes::default(), ui: Ui::new(Rc::new(MonoFonts)), d: Drive::new() }
}

impl Desk {
    /// The answer without refs.
    fn tell(&mut self, line: &str) -> String {
        let text = self.d.tell(&mut self.ui, line, |ui| notes_view(&mut self.app, ui));
        let text = self.d.without_refs(text);
        if self.d.ok { text } else { format!("refused: {text}") }
    }
}

#[test]
fn real_clicks_change_the_app_and_are_refused_where_a_person_couldnt() {
    let mut k = desk();
    assert_eq!(
        k.tell("click More"),
        "~ text \"1\" #count (was \"0\")\n~ button \"Less\" (was [disabled])\nfocus button \"More\"\n"
    );
    assert_eq!(k.app.count, 1);
    k.tell("click Less");
    assert_eq!(k.tell("click Less"), "refused: button \"Less\" is disabled");
    assert_eq!(k.app.count, 0);
}

#[test]
fn a_real_click_scrolls_there_first() {
    let mut k = desk();
    let text = k.tell("click 'Line 9'");
    assert_eq!(k.app.picked, 9);
    // 12 lines of 30 in 120
    assert!(text.contains("list \"Lines\" #lines [scroll "), "{text}");
    assert!(text.contains(" of 240] (was [scroll 0 of 240])"), "{text}");
    assert!(k.tell("scroll '#lines' -500").contains("[scroll 0 of 240]"));
}

#[test]
fn a_real_dialog_holds_back_whats_behind_it_and_is_gone_after_its_exit() {
    let mut k = desk();
    let text = k.tell("click Ask");
    assert!(text.starts_with("+ dialog \"Sure?\" #dlg in box #all\n+   button \"Yes\"\n"), "{text}");
    assert!(!k.ui.unsettled);
    assert!(k.tell("click More").starts_with("refused: "));
    assert_eq!(k.app.count, 0);
    let text = k.tell("click Yes");
    assert!(text.starts_with("- dialog \"Sure?\" #dlg (+1 inside)\n"), "{text}");
    assert!(!k.tell("snap --all").contains("dialog"));
}

#[test]
fn keys_reach_a_real_button() {
    let mut k = desk();
    k.tell("focus More");
    k.tell("key enter space");
    assert_eq!(k.app.count, 2);
}

#[test]
fn a_real_toast_goes_when_its_timer_is_due() {
    let mut k = desk();
    assert!(k.tell("click Save").contains("+ status \"Saved\" #toast"));
    assert!(k.tell("snap").contains("a timer waits, due in "));
    let before = k.app.toast_until;
    assert!(k.tell("timer").contains("- status \"Saved\" #toast"));
    assert!(k.ui.now >= before && k.ui.now < before + 0.5);
}

#[test]
fn an_endless_animation_doesnt_hold_anything_up() {
    let mut k = desk();
    k.app.spins = true;
    k.tell("snap");
    let before = k.ui.now;
    assert!(!k.tell("click More").contains("still moving"));
    assert!(k.ui.now - before < 1.0);
}

#[test]
fn a_real_layout_is_linted_in_many_sizes() {
    let mut k = desk();
    assert_eq!(k.tell("lint"), "nothing found\n");
    // 82.4 is 20 + 57.6 + 16 + 32.8 + 16 + 120 + 20 - 200
    k.tell("resize 800 200");
    let text = k.tell("lint --rule overflow");
    let found = "overflow: box #all\n  sticks out 82.4 below window #window, 282.4 high from 0 in 200\n";
    assert!(text.contains(found), "{text}");
}

#[test]
fn a_list_whose_text_cant_be_copied_is_found() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut d = Drive::new();
    for (count, gives, found) in [(500, false, true), (500, true, false), (3, false, false)] {
        let text = d.tell(&mut ui, "lint --rule list-copy", |ui| {
            let how = Rows { style: style().h(Len::Px(200.0)).selectable(true), ..Rows::DEFAULT };
            ui.list("log", count, 20.0, how, |ui, i| ui.text(&format!("Row {i}"), Style::DEFAULT));
            if gives {
                ui.copy_rows("log", |i| format!("Row {i}"));
            }
        });
        let expected = "list-copy: list #log
  has text to select in 500 rows, but only that of rows in view can be copied
  fix: ui.copy_rows(\"..\") { i => .. } beside it, with the text of row i
1 finding
";
        assert_eq!(d.without_refs(text), if found { expected } else { "nothing found\n" });
    }
}

#[test]
fn a_list_without_a_height_in_a_page_is_found() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut d = Drive::new();
    for (count, height, found) in [(20000, Len::Fit, true), (20000, Len::Px(200.0), false), (5, Len::Fit, false)] {
        let text = d.tell(&mut ui, "lint --rule list-height", |ui| {
            ui.col(style().key("page").fill().scroll_y(true), |ui| {
                let how = Rows { style: style().h(height), ..Rows::DEFAULT };
                ui.list("log", count, 20.0, how, |ui, i| ui.text(&format!("Row {i}"), Style::DEFAULT));
            });
        });
        let expected = "list-height: list #log
  has no height in something that scrolls, so it's as high as the window and its 20000 rows scroll by themselves in there
  fix: h: .Px(..) in its style, or h: .Fill in something that has a height and doesn't scroll
1 finding
";
        assert_eq!(d.without_refs(text), if found { expected } else { "nothing found\n" });
    }
}
