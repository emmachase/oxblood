//! With [`MonoFonts`] at size 10: characters are 6 wide, lines 12 high and controls 32.

use super::*;
use crate::test_support::*;

const PLAIN: FieldOptions = FieldOptions::DEFAULT;

/// Runs `view` once for each batch, a second apart.
fn play_fields(
    ui: &mut Ui,
    app: &mut FieldTest,
    batches: impl IntoIterator<Item = Vec<Event>>,
    mut view: impl FnMut(&mut Ui, &mut FieldTest),
) {
    let mut now = ui.now;
    for batch in batches {
        now += 1.0;
        live_frame(ui, batch, now, |ui| view(ui, app));
    }
}

fn with_text(text: &str) -> FieldTest {
    FieldTest { text: text.into(), ..FieldTest::DEFAULT }
}

fn name_field(ui: &mut Ui, app: &mut FieldTest) {
    ui.text_field("Name", &mut app.text, PLAIN);
}

fn copied(ui: &Ui) -> bool {
    ui.requests.iter().any(|r| matches!(r, Request::Copy(_)))
}

#[test]
fn a_field_mouse_keyboard_what_it_returns_and_what_it_says_about_itself() {
    let mut ui = mono_ui();
    let mut app = FieldTest::DEFAULT;
    let batches = [
        vec![],
        click_on(vec2(20.0, 10.0)),
        vec![typed("Ada")],
        vec![plain_key(Key::Enter)],
        vec![plain_key(Key::Tab)],
        vec![typed("x")],
    ];
    play_fields(&mut ui, &mut app, batches, |ui, app| {
        if ui.text_field("Name", &mut app.text, PLAIN.hint("Who")) {
            app.log.push_str("changed ");
        }
        if ui.submitted() {
            app.log.push_str("submitted ");
        }
        test_button(ui, "ok", 0.0, 100.0, 40.0, 20.0);
    });
    assert_eq!((app.text.as_str(), app.log.as_str()), ("Ada", "changed submitted "));
    assert_eq!(ui.focus, top_id("ok"));
    let s = field_sem(&ui, "Name");
    assert_eq!((s.role, s.name.as_str(), s.value.as_str()), (Role::TextField, "Name", "Ada"));
    assert!(s.focusable);
    let bounds = field_box(&ui, "Name");
    assert_eq!((bounds.w, bounds.h), (224.0, 32.0));
}

#[test]
fn tab_selects_all_of_a_field_a_click_doesnt() {
    let mut ui = mono_ui();
    let mut app = with_text("one two");
    play_fields(&mut ui, &mut app, [vec![], vec![plain_key(Key::Tab)]], name_field);
    let all = test_selected(&ui);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].w, 42.0);
    let batches = [vec![typed("x")], vec![type_key(Key::Z, WITH_CTRL)], vec![type_key(Key::C, WITH_CTRL)]];
    play_fields(&mut ui, &mut app, batches, name_field);
    // Undo selects it again
    assert_eq!(app.text, "one two");
    assert!(copied(&ui));
    play_fields(&mut ui, &mut app, [click_on(vec2(20.0, 10.0))], name_field);
    assert_eq!(test_selected(&ui).len(), 0);
    assert!(test_caret(&ui).is_some());
}

#[test]
fn a_selection_is_dragged_and_lies_behind_the_text() {
    let mut ui = mono_ui();
    let mut app = with_text("one two");
    // The text starts at the padding, 8 * 1.25
    let batches = [vec![], vec![press_at(10.0, 10.0, 1), Event::Move(vec2(29.0, 40.0))], vec![]];
    play_fields(&mut ui, &mut app, batches, name_field);
    let s = test_selected(&ui);
    assert_eq!(s.len(), 1);
    assert_eq!((s[0].x, s[0].w, s[0].h), (10.0, 18.0, 12.0));
    // Two clicks on "two"
    let batches =
        [vec![release_at(29.0, 40.0)], vec![press_at(40.0, 10.0, 2), release_at(40.0, 10.0)], vec![typed("2")]];
    play_fields(&mut ui, &mut app, batches, name_field);
    assert_eq!(app.text, "one 2");
}

#[test]
fn what_an_input_method_composes_is_shown_with_a_line_and_its_caret_and_isnt_in_the_text() {
    let mut ui = mono_ui();
    let mut app = with_text("ab");
    let compose = Event::Compose { text: "にほ".into(), caret: 3 };
    play_fields(&mut ui, &mut app, [vec![], click_on(vec2(16.5, 10.0)), vec![compose]], name_field);
    assert_eq!(app.text, "ab");
    assert!(ui.text_pool.starts_with("aにほb"));
    assert_eq!(ui.spans.iter().position(|s| s.underline), Some(1));
    assert_eq!((ui.spans[1].from, ui.spans[1].to), (1, 7));
    assert!((test_caret_x(&ui) - 22.75).abs() < 0.01);
    // The window of the input method goes there
    let r = ui.input.ime.expect("text is typed here");
    assert!((r.x - 22.0).abs() < 0.01);
    assert_eq!(r.h, 12.0);
    play_fields(&mut ui, &mut app, [vec![typed("日")]], name_field);
    assert_eq!(app.text, "a日b");
    assert_eq!(ui.spans.len(), 0);
}

#[test]
fn a_password_shows_dots_until_its_asked_for() {
    let mut ui = mono_ui();
    let mut app = with_text("geheim");
    let view = |ui: &mut Ui, app: &mut FieldTest| {
        ui.text_field("Password", &mut app.text, PLAIN.password(true));
    };
    play_fields(&mut ui, &mut app, [vec![]], view);
    assert!(!ui.text_pool.contains("geheim"));
    assert!(ui.text_pool.contains("••••••"));
    let s = field_sem(&ui, "Password");
    assert_eq!(s.value, "");
    assert!(ui.said[s.said as usize].meaning.secret);
    let show = button_at(&ui, "Show");
    play_fields(&mut ui, &mut app, [click_on(show)], view);
    assert!(ui.text_pool.contains("geheim"));
    assert!(button_at(&ui, "Hide").x > 0.0);
    assert_eq!(field_sem(&ui, "Password").value, "");
}

#[test]
fn the_clear_button_empties_the_field_keeps_the_focus_and_can_be_undone() {
    let mut ui = mono_ui();
    let mut app = with_text("abc");
    let view = |ui: &mut Ui, app: &mut FieldTest| {
        if ui.search_field("Find", &mut app.text, PLAIN) {
            app.log.push('!');
        }
    };
    play_fields(&mut ui, &mut app, [vec![], vec![plain_key(Key::Tab)]], view);
    let clear = button_at(&ui, "Clear");
    play_fields(&mut ui, &mut app, [click_on(clear)], view);
    assert_eq!((app.text.as_str(), app.log.as_str()), ("", "!"));
    assert_eq!(ui.focus, id_of(top_id("Find"), b"field"));
    assert!(button_at(&ui, "Clear").x < 0.0);
    play_fields(&mut ui, &mut app, [vec![type_key(Key::Z, WITH_CTRL)]], view);
    assert_eq!(app.text, "abc");
    play_fields(&mut ui, &mut app, [vec![plain_key(Key::Escape)]], view);
    assert_eq!((app.text.as_str(), app.log.as_str()), ("", "!!!"));
}

#[test]
fn read_only_and_disabled_fields() {
    let mut ui = mono_ui();
    let mut app = with_text("abc");
    let batches = [
        vec![],
        vec![plain_key(Key::Tab)],
        vec![typed("x")],
        vec![plain_key(Key::Backspace)],
        vec![type_key(Key::X, WITH_CTRL)],
    ];
    play_fields(&mut ui, &mut app, batches, |ui, app| {
        ui.text_field("Name", &mut app.text, PLAIN.read_only(true));
    });
    assert_eq!(app.text, "abc");
    assert!(copied(&ui));
    assert!(test_caret(&ui).is_none());
    let mut off = mono_ui();
    let batches = [vec![], click_on(vec2(20.0, 10.0)), vec![plain_key(Key::Tab)], vec![typed("x")]];
    play_fields(&mut off, &mut app, batches, |ui, app| {
        ui.text_field("Name", &mut app.text, PLAIN.style(style().disabled(true)));
    });
    assert_eq!(app.text, "abc");
    assert_eq!(off.focus, 0);
    assert!(field_sem(&off, "Name").disabled);
    assert_eq!(off.nodes[off.find_node(top_id("Name")) as usize].style.opacity, OFF);
}

#[test]
fn errors_helpers_titles_limits_and_whats_before_and_after() {
    let mut ui = mono_ui();
    let mut app = with_text("ab");
    let batches = [vec![], vec![plain_key(Key::Tab)], vec![plain_key(Key::End)], vec![typed("cdef")]];
    play_fields(&mut ui, &mut app, batches, |ui, app| {
        let o = PLAIN.titled(true).helper("Without tax").error("Too much").before("$").limit(4usize);
        ui.text_field("Price", &mut app.text, o.counter(true).required(true).style(style().w(Len::Fill)));
    });
    assert_eq!(app.text, "abcd");
    let s = field_sem(&ui, "Price");
    let says = &ui.said[s.said as usize].meaning;
    assert!(says.invalid && says.required);
    assert_ne!(says.described_by, 0);
    assert_eq!(ui.text_inside(ui.find_node(says.described_by) as usize), "Too much");
    assert!(ui.text_pool.contains("4/4"));
    assert!(!ui.text_pool.contains("Without tax"));
    assert!(ui.text_pool.starts_with("Price$"));
    assert_eq!(s.bounds.w, 400.0);
}

#[test]
fn a_very_small_field_and_a_very_long_name() {
    let mut ui = mono_ui();
    let mut app = with_text("some text");
    let name = "A name that goes on and on and on and on and on and on and on and on and on and on and on";
    let batches = [vec![], vec![plain_key(Key::Tab)], vec![plain_key(Key::End)]];
    play_fields(&mut ui, &mut app, batches, |ui, app| {
        ui.text_field(name, &mut app.text, PLAIN.titled(true).password(true).style(style().w(12.0)));
    });
    assert!(field_box(&ui, name).w >= 12.0);
    assert_ne!(ui.focus, 0);
}

#[test]
fn the_caret_blinks_by_asking_for_a_frame_and_stays_on_while_typing() {
    let mut ui = mono_ui();
    let mut text = String::new();
    let mut on = Vec::new();
    for i in 0..8 {
        let events = match i {
            1 => click_on(vec2(20.0, 10.0)),
            6 => vec![typed("a")],
            _ => vec![],
        };
        live_frame(&mut ui, events, f64::from(i) * 0.3, |ui| {
            ui.text_field("Name", &mut text, PLAIN);
        });
        let carets = ui.nodes.iter().filter(|n| matches!(n.style.w, Len::Px(CARET_W)));
        on.extend(carets.map(|n| n.style.opacity == 1.0));
        if i > 1 {
            assert!(ui.wake_at > ui.now);
            assert!(ui.wake_at < ui.now + 0.54);
        }
    }
    // Pressed at 0.3: off from 0.83 to 1.36, and typed at 1.8
    assert_eq!(on, [true, true, false, false, true, true, true]);
}

/// Where the caret is painted.
fn shown_caret(ui: &Ui) -> f32 {
    let caret = ui.nodes.iter().find(|n| matches!(n.style.w, Len::Px(CARET_W)));
    caret.map_or(-1.0, |n| ui.kept[n.kept as usize].shown.x)
}

#[test]
fn the_caret_is_where_it_belongs_at_once_also_after_a_selection() {
    let mut ui = mono_ui();
    let mut text = String::from("a long line");
    let mut view = |ui: &mut Ui| {
        ui.text_field("Name", &mut text, PLAIN);
    };
    live_frame(&mut ui, vec![], 0.0, &mut view);
    live_frame(&mut ui, click_on(vec2(10.0, 10.0)), 0.1, &mut view);
    live_settle(&mut ui, 0.2, &mut view);
    let from = shown_caret(&ui);
    live_frame(&mut ui, vec![plain_key(Key::Right)], 3.6, &mut view);
    live_frame(&mut ui, vec![], 3.616, &mut view);
    assert!(from < 11.0);
    assert!((shown_caret(&ui) - 16.0).abs() < 0.01);
    live_frame(&mut ui, vec![type_key(Key::A, WITH_CTRL)], 4.0, &mut view);
    live_frame(&mut ui, vec![], 4.016, &mut view);
    live_frame(&mut ui, vec![plain_key(Key::Left)], 4.1, &mut view);
    // As wide as ever, not as the selection that was drawn there
    for n in ui.nodes.iter().filter(|n| n.style.key == "caret") {
        let kept = &ui.kept[n.kept as usize];
        assert_eq!(kept.shown.w, CARET_W);
        assert!(!kept.moving);
    }
    live_frame(&mut ui, vec![plain_key(Key::End)], 9.0, &mut view);
    assert!((shown_caret(&ui) - 76.0).abs() < 0.01);
    ui.reduced_motion = true;
    live_frame(&mut ui, vec![plain_key(Key::Left)], 9.1, &mut view);
    assert!((shown_caret(&ui) - 70.0).abs() < 0.01);
}

#[test]
fn the_id_of_a_field_is_right_inside_of_lists_too() {
    let mut ui = mono_ui();
    let mut text = String::new();
    let mut id = 0;
    live_frame(&mut ui, vec![], 0.0, |ui| {
        ui.each(7, |ui| {
            ui.text_field("City", &mut text, PLAIN);
            id = ui.field_id("City");
        });
    });
    let n = ui.find_node(id);
    assert_ne!(n, NIL);
    assert_eq!(ui.nodes[n as usize].style.role, Role::TextField);
}

#[test]
fn a_button_beside_a_field_with_a_title_stands_on_the_line_of_its_text() {
    for (port, helper, error) in [("8080", "", ""), ("", "", ""), ("", "Listening", ""), ("80", "", "It's taken")] {
        let mut ui = mono_ui();
        let mut port = String::from(port);
        for i in 0..3 {
            live_frame(&mut ui, vec![], f64::from(i), |ui| {
                ui.row(style().align(Align::Baseline).gap(8.0), |ui| {
                    ui.text_field("Port", &mut port, PLAIN.titled(true).helper(helper).error(error));
                    ui.button("Apply", style());
                });
            });
        }
        let field = kit_sem(&ui, Role::TextField, "Port", 0).bounds;
        let button = kit_sem(&ui, Role::Button, "Apply", 0).bounds;
        assert!(field.y > 10.0);
        assert_eq!((field.y, field.h), (button.y, button.h));
    }
}

#[test]
fn escape_leaves_a_search_thats_read_only() {
    for (read_only, left) in [(true, "abc"), (false, "")] {
        let mut ui = mono_ui();
        let mut q = String::from("abc");
        for key in [Key::F1, Key::Tab, Key::Escape] {
            let now = ui.now + 1.0;
            live_frame(&mut ui, vec![plain_key(key)], now, |ui| {
                ui.search_field("Search", &mut q, PLAIN.read_only(read_only));
            });
        }
        assert_eq!(q, left);
    }
}
