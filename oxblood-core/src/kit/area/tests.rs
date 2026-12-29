//! With [`MonoFonts`] at size 10: characters are 6 wide and lines 12 high. An area has 10 left and right and 6 above
//! and below, so one 81.5 wide has lines of 10 characters.

use super::*;
use crate::test_support::*;

const PLAIN: AreaOptions = AreaOptions::DEFAULT;

fn test_area(ui: &mut Ui, app: &mut FieldTest, mut options: AreaOptions) {
    options.style.w = Len::Px(81.5);
    if ui.text_area("Notes", &mut app.text, options) {
        app.log.push('!');
    }
    if ui.submitted() {
        app.log.push_str("sent");
    }
}

fn play_with(ui: &mut Ui, app: &mut FieldTest, batches: impl IntoIterator<Item = Vec<Event>>, options: &AreaOptions) {
    let mut now = ui.now;
    for batch in batches {
        now += 1.0;
        live_frame(ui, batch, now, |ui| test_area(ui, app, options.clone()));
    }
}

fn play(ui: &mut Ui, app: &mut FieldTest, batches: impl IntoIterator<Item = Vec<Event>>) {
    play_with(ui, app, batches, &PLAIN);
}

fn press_key(ui: &mut Ui, app: &mut FieldTest, key: Key) {
    play(ui, app, [vec![plain_key(key)]]);
}

fn with_text(text: impl Into<String>) -> FieldTest {
    FieldTest { text: text.into(), ..FieldTest::DEFAULT }
}

fn caret_at(ui: &Ui) -> (f32, f32) {
    test_caret(ui).map_or((-1.0, -1.0), |r| (test_caret_x(ui), r.y))
}

fn editor(ui: &Ui) -> &Editor {
    &ui.input.fields[0].editor
}

fn area_kept(ui: &Ui) -> &Kept {
    let n = ui.find_node(id_of(top_id("Notes"), b"field"));
    &ui.kept[ui.nodes[n as usize].kept as usize]
}

fn area_scroll(ui: &Ui) -> f32 {
    area_kept(ui).scroll.y
}

#[test]
fn an_area_wraps_grows_with_its_text_and_then_scrolls() {
    let mut ui = mono_ui();
    let mut app = FieldTest::DEFAULT;
    let o = PLAIN.min_lines(2u32).max_lines(3u32);
    play_with(&mut ui, &mut app, [vec![]], &o);
    assert_eq!(field_box(&ui, "Notes").h, 36.0);
    play_with(&mut ui, &mut app, [vec![plain_key(Key::Tab)], vec![typed("aaaa bbbb cccc")]], &o);
    assert_eq!(field_box(&ui, "Notes").h, 36.0);
    assert_eq!(caret_at(&ui), (34.75, 18.0));
    play_with(&mut ui, &mut app, [vec![plain_key(Key::Enter)]], &o);
    // At once, and the caret is already there
    assert_eq!(field_box(&ui, "Notes").h, 48.0);
    assert_eq!(caret_at(&ui), (10.75, 30.0));
    play_with(&mut ui, &mut app, [vec![plain_key(Key::Enter)], vec![type_key(Key::Enter, WITH_CTRL)]], &o);
    assert_eq!(field_box(&ui, "Notes").h, 48.0);
    assert_eq!(area_scroll(&ui), 12.0);
    assert_eq!(caret_at(&ui), (10.75, 30.0));
    assert_eq!((app.text.as_str(), app.log.as_str()), ("aaaa bbbb cccc\n\n", "!!!sent"));
    let s = field_sem(&ui, "Notes");
    assert_eq!((s.role, s.name.as_str(), s.value), (Role::TextArea, "Notes", app.text));
    assert!(s.scrolls);
}

#[test]
fn up_and_down_go_through_wrapped_lines_and_keep_the_column() {
    let mut ui = mono_ui();
    let mut app = with_text("aaaa bbbb cccc dddd\nee\nffff gggg hhhh");
    // aaaa bbbb| cccc dddd| ee| ffff gggg| hhhh
    play(&mut ui, &mut app, [vec![], click_on(vec2(57.0, 10.0))]);
    assert_eq!(caret_at(&ui), (58.75, 6.0));
    for caret in [(58.75, 18.0), (22.75, 30.0), (58.75, 42.0), (34.75, 54.0)] {
        press_key(&mut ui, &mut app, Key::Down);
        assert_eq!(caret_at(&ui), caret);
    }
    press_key(&mut ui, &mut app, Key::Up);
    assert_eq!(caret_at(&ui), (58.75, 42.0));
    press_key(&mut ui, &mut app, Key::Home);
    press_key(&mut ui, &mut app, Key::Left);
    assert_eq!(caret_at(&ui), (22.75, 30.0));
    play(&mut ui, &mut app, [vec![type_key(Key::End, WITH_CTRL)], vec![type_key(Key::Home, WITH_CTRL)]]);
    assert_eq!(caret_at(&ui), (10.75, 6.0));
}

#[test]
fn a_selection_over_lines_covers_their_newlines() {
    let mut ui = mono_ui();
    let mut app = with_text("ab\n\ncd");
    play(&mut ui, &mut app, [vec![], vec![press_at(16.0, 10.0, 1), Event::Move(vec2(16.0, 35.0))], vec![]]);
    let s = test_selected(&ui);
    assert_eq!(s.len(), 4);
    assert!(is_near(s[0], 16.0, 6.0, 6.0, 12.0));
    assert!(is_near(s[1], 22.0, 6.0, 3.0, 12.0));
    assert!(is_near(s[2], 10.0, 18.0, 3.0, 12.0));
    assert!(is_near(s[3], 10.0, 30.0, 6.0, 12.0));
    play(&mut ui, &mut app, [vec![release_at(16.0, 35.0)], vec![plain_key(Key::Backspace)]]);
    assert_eq!(app.text, "ad");
    assert_eq!(test_selected(&ui).len(), 0);
    assert_eq!(caret_at(&ui), (16.75, 6.0));
}

#[test]
fn tab_is_text_when_its_wanted_and_escape_lets_it_leave() {
    let mut ui = mono_ui();
    let mut app = FieldTest::DEFAULT;
    let o = PLAIN.tabs(true);
    let batches = [vec![], vec![plain_key(Key::Tab)], vec![plain_key(Key::Tab)], vec![typed("a")]];
    play_with(&mut ui, &mut app, batches, &o);
    assert_eq!(app.text, "\ta");
    assert_ne!(ui.focus, 0);
    let now = ui.now;
    for key in [Key::Escape, Key::Tab] {
        live_frame(&mut ui, vec![plain_key(key)], now, |ui| {
            test_area(ui, &mut app, o.clone());
            test_button(ui, "ok", 0.0, 100.0, 40.0, 20.0);
        });
    }
    assert_eq!(app.text, "\ta");
    assert_eq!(ui.focus, top_id("ok"));
}

/// "line 0" to "line 9999", some long enough to wrap.
fn many_lines(count: usize) -> String {
    let line = |i| if i % 7 == 3 { format!("line {i} goes on") } else { format!("line {i}") };
    (0..count).map(line).collect::<Vec<_>>().join("\n")
}

#[test]
fn of_a_long_text_only_whats_seen_is_declared_and_typing_shapes_one_line() {
    let mut ui = mono_ui();
    let mut app = with_text(many_lines(10000));
    let end = vec![type_key(Key::End, WITH_CTRL)];
    play(&mut ui, &mut app, [vec![], vec![plain_key(Key::Tab)], end, vec![], vec![]]);
    assert_eq!(editor(&ui).caret, app.text.len());
    assert!(ui.nodes.len() < 140);
    let kept = area_kept(&ui);
    assert_eq!(kept.scroll.y, kept.scroll_max.y);
    assert!(kept.scroll.y > 120000.0);
    let y = caret_at(&ui).1;
    assert!((y + 12.0 - (field_box(&ui, "Notes").h - 6.0)).abs() < 0.1);
    let shaped = |ui: &Ui| ui.texts.paras.len() - ui.texts.free.len();
    let before = shaped(&ui);
    play(&mut ui, &mut app, [vec![typed("x")]]);
    assert!(app.text.ends_with("line 9999 goes onx"));
    assert_eq!(shaped(&ui), before + 1);
    play(&mut ui, &mut app, [vec![type_key(Key::Home, WITH_CTRL)], vec![], vec![]]);
    assert_eq!(area_scroll(&ui), 0.0);
    assert_eq!(caret_at(&ui), (10.75, 6.0));
}

#[test]
fn lines_that_were_seen_long_ago_are_forgotten() {
    let mut ui = mono_ui();
    let mut app = with_text(many_lines(60));
    play(&mut ui, &mut app, [vec![], vec![plain_key(Key::Tab)]]);
    for _ in 0..8 {
        press_key(&mut ui, &mut app, Key::PageDown);
    }
    for _ in 0..PARA_LIFE * 2 {
        play(&mut ui, &mut app, [vec![]]);
    }
    for _ in 0..70 {
        press_key(&mut ui, &mut app, Key::Up);
    }
    // 60 lines, of which 9 have two
    assert_eq!(editor(&ui).caret, 0);
    for _ in 0..68 {
        press_key(&mut ui, &mut app, Key::Down);
    }
    assert_eq!(line_around(&app.text, editor(&ui).caret).to, app.text.len());
}

#[test]
fn page_keys_go_as_far_as_can_be_seen() {
    let mut ui = mono_ui();
    let mut app = with_text(many_lines(1000));
    play(&mut ui, &mut app, [vec![], vec![plain_key(Key::Tab)], vec![plain_key(Key::PageDown)]]);
    // 12 lines and 12 points around them are 13 high, so 12 on. Lines 3 and 10 have two lines.
    let line = line_around(&app.text, editor(&ui).caret);
    assert_eq!(&app.text[line.from..line.to], "line 10 goes on");
    for key in [Key::PageDown, Key::PageUp, Key::PageUp] {
        press_key(&mut ui, &mut app, key);
    }
    assert_eq!(editor(&ui).caret, 0);
}

#[test]
fn scrolling_up_past_lines_nobody_has_seen_doesnt_make_the_others_jump() {
    let mut ui = mono_ui();
    let mut app = with_text(many_lines(2000));
    let end = vec![type_key(Key::End, WITH_CTRL)];
    play(&mut ui, &mut app, [vec![], vec![plain_key(Key::Tab)], end, vec![]]);
    ui.reduced_motion = true;
    for _ in 0..60 {
        let was = seen_line(&ui, 60.0);
        play(&mut ui, &mut app, [vec![wheel_at(30.0, 60.0, -40.0, false)], vec![]]);
        assert_eq!(was, seen_line(&ui, 100.0));
    }
}

/// The line at a height of the window, and where it starts there.
fn seen_line(ui: &Ui, y: f32) -> Option<(String, f32)> {
    ui.nodes.iter().find_map(|n| {
        let r = ui.kept[n.kept as usize].shown;
        let text = &ui.text_pool[n.text_from as usize..n.text_to as usize];
        (!text.is_empty() && y >= r.y && y < r.bottom()).then(|| (text.into(), (y - r.y).round()))
    })
}

#[test]
fn selecting_with_the_pointer_below_an_area_scrolls_on() {
    let mut ui = mono_ui();
    let mut app = with_text(many_lines(100));
    let press = vec![press_at(10.0, 10.0, 1), Event::Move(vec2(30.0, 200.0))];
    play(&mut ui, &mut app, [vec![], press, vec![], vec![], vec![], vec![]]);
    assert!(ui.awake);
    assert!(area_scroll(&ui) > 100.0);
    assert_eq!(editor(&ui).anchor, 0);
    assert!(editor(&ui).caret > 100);
}

#[test]
fn a_hint_read_only_and_an_area_as_high_as_its_box() {
    let mut ui = mono_ui();
    let mut app = FieldTest::DEFAULT;
    play_with(&mut ui, &mut app, [vec![]], &PLAIN.hint("Write something"));
    assert!(ui.text_pool.contains("Write something"));
    app.text = "abc".into();
    let batches = [vec![], vec![plain_key(Key::Tab)], vec![typed("x")], vec![plain_key(Key::Enter)]];
    play_with(&mut ui, &mut app, batches, &PLAIN.read_only(true));
    assert_eq!((app.text.as_str(), app.log.as_str()), ("abc", ""));
    let high = PLAIN.style(style().h(100.0));
    play_with(&mut ui, &mut app, [vec![]], &high);
    live_frame(&mut ui, vec![], 99.0, |ui| test_area(ui, &mut app, high.clone()));
    live_settle(&mut ui, 100.0, |ui| test_area(ui, &mut app, high.clone()));
    assert!((field_box(&ui, "Notes").h - 100.0).abs() < 0.1);
}

#[test]
fn a_word_longer_than_a_line_goes_on_in_the_next_or_sideways_when_lines_dont_wrap() {
    let mut ui = mono_ui();
    let mut app = FieldTest::DEFAULT;
    // In a box that would grow with it
    for events in [vec![], vec![plain_key(Key::Tab)], vec![typed("aaaaaaaaaaaaaaaaaaaaaaaa")]] {
        let now = ui.now + 1.0;
        live_frame(&mut ui, events, now, |ui| {
            ui.row(style().w(81.5), |ui| {
                ui.text_area("Notes", &mut app.text, PLAIN.min_lines(1u32).style(style().w(Len::Fill)));
            });
        });
    }
    let r = kit_sem(&ui, Role::TextArea, "Notes", 0).bounds;
    assert_eq!((r.w, r.h), (81.5, 48.0));

    let mut ui = mono_ui();
    let mut app = FieldTest::DEFAULT;
    let o = PLAIN.min_lines(1u32).wrap(false);
    let batches = [vec![], vec![plain_key(Key::Tab)], vec![typed("aaaaaaaaaa aaaaaaaaaaaaa\nb")], vec![]];
    play_with(&mut ui, &mut app, batches, &o);
    let r = field_box(&ui, "Notes");
    assert_eq!((r.w, r.h), (81.5, 36.0));
    play_with(&mut ui, &mut app, [vec![plain_key(Key::Up)], vec![plain_key(Key::End)], vec![]], &o);
    let (x, y) = caret_at(&ui);
    assert!(x > 11.0 && x < 72.5, "{x}");
    assert_eq!(y, 6.0);
    play_with(&mut ui, &mut app, [vec![plain_key(Key::Home)], vec![]], &o);
    assert_eq!(caret_at(&ui), (10.75, 6.0));
}
