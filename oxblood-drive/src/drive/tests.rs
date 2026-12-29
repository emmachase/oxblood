use std::rc::Rc;

use oxblood_core::{FileKind, MonoFonts, Question, style};

use super::*;
use crate::pretend::*;

/// One app for a whole test, so refs and state stay.
struct Bench {
    app: Pretend,
    ui: Ui,
    d: Drive,
}

fn bench() -> Bench {
    Bench { app: Pretend::default(), ui: small_window(), d: Drive::new() }
}

impl Bench {
    fn say(&mut self, line: &str) -> String {
        self.app.says(&mut self.d, &mut self.ui, line)
    }

    fn answer(&mut self, line: &str) -> Answered {
        Answered::parse(&self.app.does(&mut self.d, &mut self.ui, line)).unwrap()
    }
}

#[test]
fn a_snapshot_is_the_tree_in_a_few_lines() {
    let mut b = bench();
    assert_eq!(
        b.say("snap"),
        r##"window 400x300 dark
e9wj text "0" #count
e7rm box #bar
  ef3k button "Less" #less [disabled]
  eqz2 button "More" #more
  e8zx button "Ask" #ask
e0q8 textfield "Name" #name = ""
en6r list "Lines" #list [scroll 0 of 100]
  e4ry listitem "Line 0" #l0
  eh0n listitem "Line 1" #l1
  ef02 listitem "Line 2" #l2
  e6f2 listitem "Line 3" #l3 (offscreen)
  ecyk listitem "Line 4" #l4 (offscreen)
"##
    );
    assert_eq!(
        b.say("snap --depth 0"),
        r##"window 400x300 dark
e9wj text "0" #count
e7rm box #bar (+3 inside)
e0q8 textfield "Name" #name = ""
en6r list "Lines" #list [scroll 0 of 100] (+5 inside)
"##
    );
    assert_eq!(
        b.say("snap '#bar' --rects"),
        r##"window 400x300 dark
e7rm box #bar 300x32 at 20,70
  ef3k button "Less" #less [disabled] 80x32 at 20,70
  eqz2 button "More" #more 80x32 at 110,70
  e8zx button "Ask" #ask 80x32 at 200,70
"##
    );
}

#[test]
fn a_click_is_answered_with_what_it_changed() {
    let mut b = bench();
    assert_eq!(
        b.say("click '#more'"),
        r##"~ e9wj text "1" #count (was "0")
~ ef3k button "Less" #less (was [disabled])
focus eqz2 button "More" #more
"##
    );
    assert_eq!(b.app.heard, "down1 up ");
    // By ref, and back
    assert_eq!(
        b.say("click ef3k"),
        r##"~ e9wj text "0" #count (was "1")
~ ef3k button "Less" #less [disabled] (was [])
focus ef3k button "Less" #less
"##
    );
}

#[test]
fn a_double_click_says_so_with_its_second_press() {
    let mut b = bench();
    b.say("click '#more' --double");
    assert!(b.app.heard == "down1 up down2 up " && b.app.count == 2);
}

#[test]
fn whats_disabled_covered_or_dead_isnt_clicked() {
    let mut b = bench();
    assert_eq!(b.say("click '#less'"), "refused: ef3k button \"Less\" #less is disabled");
    assert_eq!(
        b.say("click '#count'"),
        "refused: e9wj text \"0\" #count doesn't react to the mouse, and nothing around it does. snap shows what can be pressed"
    );
    assert_eq!(
        b.say("click '#ask'"),
        r##"+ e5xz dialog "Sure?" #dlg
+   eqhg button "Yes" #yes
focus e8zx button "Ask" #ask
"##
    );
    // It waited until the dialog had slid in
    assert_eq!(b.app.slide, 0.0);
    assert_eq!(
        b.say("click '#more'"),
        "refused: eqz2 button \"More\" #more is covered by e5xz dialog \"Sure?\" #dlg at 150,86. Close or move that first, or use --at x,y"
    );
    assert_eq!(b.app.count, 0);
    assert!(b.say("click '#yes'").starts_with("- e5xz dialog \"Sure?\" #dlg (+1 inside)\n"));
    assert_eq!(b.say("click eqhg"), "refused: eqhg is gone. It was button \"Yes\" #yes. snap shows what's there.");
}

#[test]
fn a_click_scrolls_there_first() {
    let mut b = bench();
    assert_eq!(b.say("click '#l4'"), "~ en6r list \"Lines\" #list [scroll 100 of 100] (was [scroll 0 of 100])\n");
    assert_eq!(b.app.heard, "down1 up ");
}

#[test]
fn typing_goes_to_the_end_of_a_field_or_where_the_focus_is() {
    let mut b = bench();
    assert_eq!(b.say("type 'x'"), "refused: nothing has the focus. Name the field: type '#name' 'text'");
    assert_eq!(
        b.say("type '#name' 'Ann'"),
        r##"~ e0q8 textfield "Name" #name = "Ann" (was = "")
focus e0q8 textfield "Name" #name
"##
    );
    assert_eq!(b.app.heard, "down1 up ctrl+key 'Ann' ");
    b.app.heard.clear();
    // It has the focus already, so there's no click
    assert_eq!(
        b.say("type '#name' ' B' --replace --enter"),
        "~ e0q8 textfield \"Name\" #name = \"Ann B\" (was = \"Ann\")\n"
    );
    assert_eq!(b.app.heard, "ctrl+key ' B' key ");
    b.app.heard.clear();
    b.say("key ctrl+s a");
    assert_eq!(b.app.heard, "ctrl+key key 'a' ");
}

#[test]
fn scrolling_and_dragging_happen_where_the_node_is() {
    let mut b = bench();
    assert_eq!(b.say("scroll '#list' 30"), "~ en6r list \"Lines\" #list [scroll 30 of 100] (was [scroll 0 of 100])\n");
    b.say("drag '#l1' --by 10,-20");
    // Line 1 is at 170 + 40 - 30 and 40 high
    assert_eq!(b.app.dragged, vec2(130.0, 180.0));
    b.say("drag '#l1' '#more'");
    assert_eq!(b.app.dragged, vec2(150.0, 86.0));
    b.app.dragged = Vec2::DEFAULT;
    b.say("strip --every 50 --count 2 --of '#bar' drag '#l1' '#more'");
    assert_eq!(b.app.dragged, vec2(150.0, 86.0));
}

#[test]
fn the_window_can_be_changed() {
    let mut b = bench();
    assert_eq!(b.say("resize 500 300"), "window 500x300 dark\n");
    assert_eq!(b.say("scale 1.5"), "window 500x300 scale 1.5 dark\n");
    assert_eq!(b.say("theme light"), "window 500x300 scale 1.5 light\n");
    assert_eq!(b.say("theme pink"), "refused: theme is dark or light");
}

#[test]
fn time_passes_only_when_asked_and_exactly_that_much() {
    let mut b = bench();
    b.say("snap");
    let before = b.ui.now;
    b.say("snap");
    assert_eq!(b.ui.now, before);
    b.say("step 100");
    assert!((b.ui.now - before - 0.1).abs() < 0.000001);
}

#[test]
fn what_never_stands_still_is_named() {
    let mut b = bench();
    b.say("snap");
    b.app.spin = true;
    assert_eq!(b.say("idle"), "no change\n");
    let k = b.ui.nodes[4].kept;
    b.ui.kept[k as usize].moving = true;
    b.app.stuck = true;
    assert_eq!(
        b.say("idle --max 200"),
        "still moving after 200 ms: the text in ef3k button \"Less\" #less\nno change\n"
    );
}

#[test]
fn waiting_gives_up_in_time() {
    let mut b = bench();
    assert_eq!(
        b.say("wait '#dlg' --max 100"),
        "refused: #dlg is not there after 100 ms. --max ms waits longer, snap shows what's there"
    );
    assert_eq!(b.say("wait '#dlg' gone"), "no change\n");
    b.app.dialog = true;
    assert!(b.say("wait '#dlg'").starts_with("+ e5xz dialog \"Sure?\" #dlg\n"));
}

#[test]
fn pictures_are_cut_to_a_node_and_enlarged() {
    let mut b = bench();
    let a = b.answer("shot --of '#more' --pad 5 --zoom 2");
    assert_eq!(a.text, "180x84 pixels\n");
    let p = png::decode(&a.save).unwrap();
    assert!(p.w == 180 && p.h == 84 && p.at(0, 0) == 0x204060ff);
}

#[test]
fn a_strip_shows_an_action_as_it_goes_on() {
    let mut b = bench();
    // 3 pictures of 300x32: below each other, 8 around and 16 for the numbers
    assert_eq!(
        b.say("strip --every 50 --count 3 --of '#bar' click '#ask'"),
        r##"3 pictures on 316x176 pixels, with their milliseconds
+ e5xz dialog "Sure?" #dlg
+   eqhg button "Yes" #yes
focus e8zx button "Ask" #ask
"##
    );
    assert_eq!(b.app.pictures, 3);
    let r = b.answer("record");
    assert_eq!(r.text, "1 action\n");
    assert!(String::from_utf8(r.save).unwrap().contains("{\"do\":\"click '#ask'\",\"text\":\"+ e5xz"));
}

#[test]
fn time_passes_between_the_pictures_of_a_strip() {
    let mut b = bench();
    b.say("snap");
    let before = b.ui.now;
    assert!(b.say("strip --every 50 --count 4").starts_with("4 pictures on "));
    // Three steps between four pictures
    assert!(b.ui.now - before >= 0.1499);
}

#[test]
fn a_host_that_cant_draw_says_why() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut d = Drive::new();
    let text = d.tell(&mut ui, "shot", |ui| ui.text("hi", style().key("a")));
    assert!(!d.ok && text == "no picture: tests have no renderer");
}

#[test]
fn a_view_can_be_driven_in_a_test() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut d = Drive::new();
    let text = d.tell(&mut ui, "find hi", |ui| ui.text("hi", style().key("a")));
    assert!(d.ok && text.ends_with("text \"hi\" #a\n"));
}

#[test]
fn a_recording_does_the_same_again_and_stops_where_it_doesnt() {
    let mut b = bench();
    b.say("click '#more'");
    b.say("type '#name' 'its Ann'");
    b.say("click '#nope'");
    let r = b.answer("record");
    assert_eq!(r.text, "2 actions\n");
    let file = String::from_utf8(r.save).unwrap();
    let ask = ask_line(9, &["replay"], &file);

    let mut again = bench();
    let same = again.answer(&ask);
    assert!(same.id == 9 && same.ok && same.text == "2 actions, all as recorded\n", "{}", same.text);
    assert!(again.app.count == 1 && again.app.name == "its Ann");

    let mut other = bench();
    other.app.count = 1;
    let start = other.answer(&ask);
    assert!(!start.ok && start.text.starts_with("the app isn't where the recording began."));

    let mut changed = bench();
    let edited = file.replace("= \\\"its Ann\\\"", "= \\\"Bob\\\"");
    let diff = changed.answer(&ask_line(9, &["replay"], &edited));
    let expected = "action 2 of 2 came out different: type '#name' 'its Ann'\nrecorded:\n~ e0q8 textfield \"Name\" #name = \"Bob\"";
    assert!(!diff.ok && diff.text.starts_with(expected), "{}", diff.text);
}

#[test]
fn copying_is_told_and_pasted_back() {
    let mut b = bench();
    b.say("snap");
    b.app.asks = true;
    assert_eq!(b.say("step 1"), "copied \"abc\"\nno change\n");
    b.say("step 1");
    assert_eq!(b.app.heard, "paste 'abc' ");
}

#[test]
fn commands_come_as_json_or_as_words() {
    let a = Asked::parse("{\"id\": 3, \"do\": [\"click\", \"#a b\"]}").unwrap();
    assert!(a.id == 3 && a.words == ["click", "#a b"]);
    assert_eq!(Asked::parse("click '#a b'").unwrap().words, ["click", "#a b"]);
    assert_eq!(Asked::parse(&ask_line(4, &["x", "ä\n\""], "in")).unwrap().words, ["x", "ä\n\""]);
    let line = answer_line(4, false, 2, "no\n", b"abc");
    assert_eq!(line, "{\"id\":4,\"ok\":false,\"rev\":2,\"text\":\"no\\n\",\"save\":\"YWJj\"}");
    let back = Answered::parse(&line).unwrap();
    assert!(back.id == 4 && !back.ok && back.text == "no\n" && back.save == b"abc");
}

#[test]
fn files_of_any_length_go_over_the_pipe() {
    for len in 0..7 {
        let file: Vec<u8> = (0..len).map(|i| 255 - i * 37).collect();
        assert_eq!(Answered::parse(&answer_line(1, true, 0, "", &file)).unwrap().save, file);
    }
    for save in ["YWJ", "YW=j", "YWK=", "YW*j"] {
        assert!(Answered::parse(&format!("{{\"id\":1,\"ok\":true,\"text\":\"\",\"save\":\"{save}\"}}")).is_err());
    }
}

#[test]
fn a_timer_is_told_not_waited_for_and_can_be_jumped_to() {
    let mut b = bench();
    b.say("snap");
    b.app.toast_until = b.ui.now + 5.0;
    let text = b.say("idle");
    assert!(text.contains("a timer waits, due in ") && text.contains("status \"Saved\" #toast"), "{text}");
    // Calm long before the toast goes
    assert!(b.ui.now + 4.0 < b.app.toast_until);
    assert!(b.say("snap '#toast'").contains(" ms, timer jumps there\n"));
    let gone = b.say("timer");
    assert!(gone.starts_with("- ") && gone.contains("status \"Saved\" #toast"), "{gone}");
    assert!(b.ui.now >= b.app.toast_until && b.ui.now < b.app.toast_until + 0.1);
    assert_eq!(b.say("timer"), "refused: no timer is waiting");
}

#[test]
fn questions_to_the_system_are_listed_and_answered() {
    let mut b = bench();
    b.say("snap");
    assert_eq!(b.say("answer cancel"), "refused: the app doesn't ask anything. snap lists open questions");
    b.app.question = Some(Question::SaveFile {
        title: String::new(),
        kinds: vec![FileKind { name: "JSON".into(), endings: vec!["json".into()] }],
        name: "a.json".into(),
        folder: String::new(),
    });
    assert_eq!(b.say("idle"), "asks 'file': save a file as \"a.json\" (json). answer 'file' <path>, or cancel\n");
    assert!(b.say("snap '#count'").contains("\nasks 'file': save a file"));
    assert_eq!(b.say("answer a b"), "refused: it takes one path, quote it when it has spaces: answer 'file' <path>");
    assert_eq!(b.say("answer file 'C:/x y.json'"), "no change\n");
    assert_eq!(b.app.heard, "file: C:/x y.json ");
    assert!(!b.say("snap '#count'").contains("asks"));
}

#[test]
fn a_menu_is_answered_by_item_or_number() {
    let mut b = bench();
    b.say("snap");
    let menu = || Some(Question::Menu { items: ["Open", "", "Quit now"].map(String::from).to_vec() });
    b.app.question = menu();
    assert_eq!(
        b.say("idle"),
        "asks 'file': menu 0 \"Open\" 2 \"Quit now\". answer 'file' <item or number>, or cancel\n"
    );
    assert_eq!(b.say("answer 1"), "refused: there's no item 1 in this menu 0 \"Open\" 2 \"Quit now\"");
    b.say("answer 'Quit now'");
    b.app.question = menu();
    b.say("idle");
    b.say("answer file 0");
    b.app.question = menu();
    b.say("idle");
    b.say("answer cancel");
    assert_eq!(b.app.heard, "file: item 2 file: item 0 file: cancelled ");
}

#[test]
fn pinching_goes_to_where_the_node_is() {
    let mut b = bench();
    b.say("pinch '#list' 1.5");
    assert_eq!(b.app.heard, "pinch 1.5 ");
    assert_eq!(b.say("pinch '#list' 0"), "refused: pinch takes a selector and a factor, 2 makes things twice as big");
}

#[test]
fn a_node_with_two_faults_of_a_kind_has_both_once_in_a_matrix() {
    let mut d = Drive::new();
    let mut ui = small_window();
    hand_made(&mut ui, |ui| {
        ui.row(style().key("bar"), |ui| {
            put_open(ui, 0.0, 0.0, 300.0, 40.0);
            press(ui, "a", 0.0, 0.0, 200.0, 40.0);
            press(ui, "b", 90.0, 0.0, 30.0, 40.0);
            press(ui, "c", 150.0, 0.0, 30.0, 40.0);
        });
    });
    d.lint_pass(&ui, false);
    d.lint_pass(&ui, false);
    assert!(d.seen.len() == 2 && d.seen.iter().all(|s| s.at.len() == 2));
}

#[test]
fn a_matrix_keeps_to_the_sizes_the_user_can_make() {
    let mut ui = small_window();
    ui.size = vec2(1000.0, 700.0);
    assert_eq!(matrix_widths(&ui), [600.0, 1000.0, 1600.0]);
    ui.least_size = vec2(420.0, 300.0);
    assert_eq!(matrix_widths(&ui), [420.0, 1000.0, 1600.0]);
    ui.most_size = vec2(1200.0, 0.0);
    assert_eq!(matrix_widths(&ui), [420.0, 1000.0, 1200.0]);
    // One that can't be resized
    ui.least_size = ui.size;
    ui.most_size = ui.size;
    assert_eq!(matrix_widths(&ui), [1000.0]);
    // Made narrower than the user could
    ui.least_size = vec2(420.0, 300.0);
    ui.most_size = Vec2::DEFAULT;
    ui.size = vec2(300.0, 300.0);
    assert_eq!(matrix_widths(&ui), [420.0, 672.0]);
    // Every 20 between those, and never more than 60 steps
    assert_eq!(widths_between(&[420.0, 480.0, 505.0]), [440.0, 460.0, 500.0]);
    assert!(widths_between(&[400.0, 2800.0]).len() == 59 && widths_between(&[400.0]).is_empty());
}
