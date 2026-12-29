use super::*;
use crate::test_support::*;

/// Lines of `cols` characters, each 10 wide, broken anywhere.
struct EditTestLines {
    text: String,
    lines: Vec<EditRange>,
}

fn edit_test_lines(text: &str, cols: usize) -> EditTestLines {
    let mut lines = Vec::new();
    let (mut from, mut at, mut n) = (0, 0, 0);
    while at < text.len() {
        if text.as_bytes()[at] == b'\n' {
            lines.push(bytes(from, at));
            at += 1;
            from = at;
            n = 0;
            continue;
        }
        if n == cols {
            lines.push(bytes(from, at));
            from = at;
            n = 0;
        }
        at = next_grapheme(text, at);
        n += 1;
    }
    lines.push(bytes(from, text.len()));
    EditTestLines { text: text.into(), lines }
}

impl EditTestLines {
    /// The start of the `nth` character of a line, or its end.
    fn nth(&self, line: usize, nth: usize) -> usize {
        let r = self.lines[line];
        (0..nth).fold(r.from, |at, _| if at < r.to { next_grapheme(&self.text, at) } else { at })
    }
}

impl EditLines for EditTestLines {
    fn total(&self) -> usize {
        self.lines.len()
    }

    fn bytes(&self, line: usize) -> EditRange {
        self.lines[line]
    }

    fn x_at(&self, line: usize, at: usize) -> f32 {
        grapheme_count(&self.text[self.lines[line].from..at]) as f32 * 10.0
    }

    fn at_x(&self, line: usize, x: f32) -> usize {
        self.nth(line, ((x + 5.0) / 10.0) as usize)
    }

    fn under(&self, line: usize, x: f32) -> Option<usize> {
        if x < 0.0 {
            return None;
        }
        Some(self.nth(line, (x / 10.0) as usize)).filter(|&at| at < self.lines[line].to)
    }
}

fn bytes(from: usize, to: usize) -> EditRange {
    EditRange { from, to }
}

fn compose(text: &str, caret: u32) -> Event {
    Event::Compose { text: text.into(), caret }
}

/// Gives the editor one event, with lines so wide that nothing wraps.
fn give_at(e: &mut Editor, text: &mut String, event: Event, now: f64) -> EditReply {
    let lines = edit_test_lines(text, 1000);
    e.handle(text, &event, &lines, now)
}

fn give(e: &mut Editor, text: &mut String, event: Event) -> EditReply {
    give_at(e, text, event, 0.0)
}

fn press_key(e: &mut Editor, text: &mut String, key: Key) -> EditReply {
    give(e, text, plain_key(key))
}

fn many_lined() -> Editor {
    Editor { multiline: true, ..Editor::DEFAULT }
}

const WITH_BOTH: Mods = Mods { ctrl: true, shift: true, ..Mods::DEFAULT };

#[test]
fn typing_and_deleting_takes_whole_characters() {
    let mut e = Editor::DEFAULT;
    let mut text = String::new();
    give(&mut e, &mut text, typed("a"));
    give(&mut e, &mut text, typed(FAMILY));
    give(&mut e, &mut text, typed("日e\u{301}"));
    assert_eq!(text.len(), 1 + 18 + 3 + 3);
    assert_eq!(e.caret, 25);
    press_key(&mut e, &mut text, Key::Backspace);
    assert_eq!((e.caret, text.len()), (22, 22));
    press_key(&mut e, &mut text, Key::Left);
    assert_eq!(e.caret, 19);
    press_key(&mut e, &mut text, Key::Left);
    assert_eq!(e.caret, 1);
    press_key(&mut e, &mut text, Key::Delete);
    assert_eq!((text.as_str(), e.caret), ("a日", 1));
}

#[test]
fn a_combining_mark_typed_after_a_letter_becomes_one_character_with_it() {
    let mut e = Editor::DEFAULT;
    let mut text = String::new();
    give(&mut e, &mut text, typed("e"));
    give(&mut e, &mut text, typed("\u{301}"));
    assert_eq!(e.caret, 3);
    press_key(&mut e, &mut text, Key::Left);
    assert_eq!(e.caret, 0);
    // Something typed before a mark takes it over, so the caret can't stay in between
    let mut marked = String::from("x\u{301}");
    let mut f = Editor::DEFAULT;
    f.move_to(&marked, 0, false);
    give(&mut f, &mut marked, typed("e"));
    assert_eq!(f.caret, 1);
    press_key(&mut f, &mut marked, Key::Delete);
    assert_eq!(marked, "e");
}

#[test]
fn a_selection_is_replaced_and_left_and_right_go_to_its_ends() {
    let mut e = Editor::DEFAULT;
    let mut text = String::from("one two three");
    e.move_to(&text, 4, false);
    give(&mut e, &mut text, type_key(Key::Right, WITH_BOTH));
    assert_eq!(e.selection(), bytes(4, 8));
    assert_eq!(e.selected(&text), "two ");
    press_key(&mut e, &mut text, Key::Left);
    assert_eq!(e.caret, 4);
    assert!(!e.has_selection());
    give(&mut e, &mut text, type_key(Key::Right, WITH_BOTH));
    give(&mut e, &mut text, typed("2"));
    assert_eq!((text.as_str(), e.caret), ("one 2three", 5));
}

#[test]
fn words_are_deleted_with_ctrl() {
    let mut e = Editor::DEFAULT;
    let mut text = String::from("one two  three");
    e.move_to(&text, 9, false);
    give(&mut e, &mut text, type_key(Key::Backspace, WITH_CTRL));
    assert_eq!(text, "one three");
    give(&mut e, &mut text, type_key(Key::Delete, WITH_CTRL));
    assert_eq!(text, "one ");
}

#[test]
fn up_and_down_keep_the_column_over_shorter_lines() {
    let mut e = many_lined();
    let mut text = String::from("abcdef\nab\nabcdef");
    e.move_to(&text, 5, false);
    for caret in [9, 15, 16] {
        press_key(&mut e, &mut text, Key::Down);
        assert_eq!(e.caret, caret);
    }
    press_key(&mut e, &mut text, Key::Up);
    give(&mut e, &mut text, type_key(Key::Up, WITH_SHIFT));
    assert_eq!(e.selection(), bytes(5, 9));
    press_key(&mut e, &mut text, Key::Up);
    assert_eq!(e.caret, 0);
}

#[test]
fn the_end_of_a_wrapped_line_and_the_start_of_the_next_are_the_same_byte() {
    let mut e = many_lined();
    let text = "abcdefgh";
    let lines = edit_test_lines(text, 4);
    assert_eq!(lines.total(), 2);
    e.move_to(text, 1, false);
    e.go(text, EditMove::LineEnd, false, &lines);
    assert_eq!((e.caret, e.at_line_end, e.line(text, &lines)), (4, true, 0));
    e.go(text, EditMove::LineStart, false, &lines);
    assert_eq!(e.caret, 0);
    e.go(text, EditMove::Down, false, &lines);
    assert_eq!((e.caret, e.at_line_end, e.line(text, &lines)), (4, false, 1));
    e.go(text, EditMove::LineEnd, false, &lines);
    assert_eq!(e.caret, 8);
    e.go(text, EditMove::Up, false, &lines);
    assert_eq!((e.caret, e.line(text, &lines)), (4, 0));
    // A click beyond the end of the first line stays in it
    e.press(text, &lines, 0, 99.0, 1, false);
    assert_eq!((e.caret, e.line(text, &lines)), (4, 0));
    e.press(text, &lines, 1, 0.0, 1, false);
    assert_eq!((e.caret, e.line(text, &lines)), (4, 1));
}

#[test]
fn two_clicks_select_a_word_and_dragging_adds_whole_words() {
    let mut e = many_lined();
    let text = "one two three\nfour";
    let lines = edit_test_lines(text, 1000);
    // On the right half of the o in two, x 60 to 70
    e.press(text, &lines, 0, 68.0, 2, false);
    assert_eq!(e.selection(), bytes(4, 7));
    e.drag(text, &lines, 0, 95.0);
    assert_eq!((e.selection(), e.caret), (bytes(4, 13), 13));
    e.drag(text, &lines, 0, 5.0);
    assert_eq!((e.selection(), e.caret), (bytes(0, 7), 0));
    e.press(text, &lines, 0, 68.0, 3, false);
    assert_eq!(e.selection(), bytes(0, 13));
    e.drag(text, &lines, 1, 0.0);
    assert_eq!(e.selection(), bytes(0, 18));
    e.press(text, &lines, 0, 20.0, 1, false);
    e.press(text, &lines, 0, 50.0, 1, true);
    assert_eq!((e.anchor, e.caret), (2, 5));
    e.drag(text, &lines, 0, 0.0);
    assert_eq!((e.anchor, e.caret), (2, 0));
}

#[test]
fn undo_takes_back_a_word_at_a_time_a_pause_starts_a_new_step() {
    let mut e = Editor::DEFAULT;
    let mut text = String::new();
    for c in ["o", "n", "e", " ", "t", "w", "o"] {
        give_at(&mut e, &mut text, typed(c), 0.1);
    }
    give_at(&mut e, &mut text, typed("!"), 5.0);
    let undo = || type_key(Key::Z, WITH_CTRL);
    give(&mut e, &mut text, undo());
    assert_eq!(text, "one two");
    give(&mut e, &mut text, undo());
    assert_eq!((text.as_str(), e.caret), ("one ", 4));
    give(&mut e, &mut text, undo());
    assert_eq!(text, "");
    assert!(!e.can_undo());
    let r = give(&mut e, &mut text, undo());
    assert!(!r.changed && r.used);
    give(&mut e, &mut text, type_key(Key::Y, WITH_CTRL));
    give(&mut e, &mut text, type_key(Key::Z, WITH_BOTH));
    assert_eq!((text.as_str(), e.caret), ("one two", 7));
    assert!(e.can_redo());
    give(&mut e, &mut text, typed("x"));
    assert!(!e.can_redo());
}

#[test]
fn undo_of_deleting_brings_back_all_of_it_moving_the_caret_starts_a_new_step() {
    let mut e = Editor::DEFAULT;
    let mut text = String::from("abcdef");
    e.move_to(&text, 6, false);
    for key in [Key::Backspace, Key::Backspace, Key::Left, Key::Backspace] {
        press_key(&mut e, &mut text, key);
    }
    assert_eq!(text, "abd");
    assert!(e.undo(&mut text));
    assert_eq!((text.as_str(), e.caret), ("abcd", 3));
    assert!(e.undo(&mut text));
    assert_eq!((text.as_str(), e.caret), ("abcdef", 6));
    e.move_to(&text, 0, false);
    press_key(&mut e, &mut text, Key::Delete);
    press_key(&mut e, &mut text, Key::Delete);
    assert_eq!(text, "cdef");
    assert!(e.undo(&mut text));
    assert_eq!((text.as_str(), e.caret), ("abcdef", 0));
}

#[test]
fn undo_selects_again_what_typing_replaced() {
    let mut e = Editor::DEFAULT;
    let mut text = String::from("one two");
    e.move_to(&text, 0, false);
    e.move_to(&text, 3, true);
    give(&mut e, &mut text, typed("1"));
    give(&mut e, &mut text, typed("2"));
    assert_eq!(text, "12 two");
    assert!(e.undo(&mut text));
    assert_eq!(text, "one two");
    assert_eq!(e.selection(), bytes(0, 3));
}

#[test]
fn the_clipboard() {
    let mut e = Editor::DEFAULT;
    let mut text = String::from("one two");
    give(&mut e, &mut text, type_key(Key::A, WITH_CTRL));
    let c = give(&mut e, &mut text, type_key(Key::C, WITH_CTRL));
    assert_eq!((c.copy.as_deref(), c.changed), (Some("one two"), false));
    let x = give(&mut e, &mut text, type_key(Key::X, WITH_CTRL));
    assert_eq!((x.copy.as_deref(), x.changed, text.as_str()), (Some("one two"), true, ""));
    let nothing = give(&mut e, &mut text, type_key(Key::X, WITH_CTRL));
    assert_eq!((nothing.copy, nothing.changed), (None, false));
    assert!(give(&mut e, &mut text, type_key(Key::V, WITH_CTRL)).paste);
    // One line: breaks inside become spaces, the one at the end goes
    give(&mut e, &mut text, Event::Paste("a\r\nb\tc\u{7}\n".into()));
    assert_eq!(text, "a b\tc");
    let mut m = many_lined();
    let mut long = String::new();
    give(&mut m, &mut long, Event::Paste("a\r\nb\rc\n".into()));
    assert_eq!(long, "a\nb\nc\n");
}

#[test]
fn composing_shows_in_the_view_and_leaves_the_text_alone_until_its_committed() {
    let mut e = Editor::DEFAULT;
    let mut text = String::from("ab");
    e.move_to(&text, 1, false);
    give(&mut e, &mut text, compose("にほ", 3));
    let v = e.view(&text);
    assert_eq!((text.as_str(), v.text.as_str()), ("ab", "aにほb"));
    assert_eq!((v.caret, v.composed), (4, bytes(1, 7)));
    // Bytes of the view and of the text
    assert_eq!([1, 2].map(|at| e.to_view(&text, at)), [1, 8]);
    assert_eq!([4, 8].map(|at| e.from_view(&text, at)), [1, 2]);
    // Keys are the input method's
    assert!(!press_key(&mut e, &mut text, Key::Backspace).used);
    assert_eq!(text, "ab");
    give(&mut e, &mut text, typed("日本"));
    assert_eq!((text.as_str(), e.caret), ("a日本b", 7));
    assert!(!e.is_composing());
    assert!(e.undo(&mut text));
    assert_eq!(text, "ab");
}

#[test]
fn composing_over_a_selection_is_one_step_however_long_it_takes() {
    let mut e = Editor::DEFAULT;
    let mut text = String::from("one two");
    e.move_to(&text, 0, false);
    e.move_to(&text, 3, true);
    assert!(give_at(&mut e, &mut text, compose("に", 3), 1.0).changed);
    assert_eq!(text, " two");
    give_at(&mut e, &mut text, compose("にほ", 6), 1.9);
    give_at(&mut e, &mut text, typed("日"), 2.8);
    give_at(&mut e, &mut text, compose("", 0), 2.8);
    assert_eq!(text, "日 two");
    assert!(e.undo(&mut text));
    assert_eq!(text, "one two");
    assert!(!e.can_undo());
}

#[test]
fn a_password_shows_dots_and_gives_nothing_away() {
    let mut e = Editor { secret: true, ..Editor::DEFAULT };
    let mut text = String::new();
    give(&mut e, &mut text, typed("a b日"));
    let v = e.view(&text);
    assert_eq!((v.text.as_str(), v.caret), ("••••", 12));
    give(&mut e, &mut text, type_key(Key::Left, WITH_CTRL));
    assert_eq!(e.caret, 0);
    give(&mut e, &mut text, type_key(Key::A, WITH_CTRL));
    assert!(give(&mut e, &mut text, type_key(Key::C, WITH_CTRL)).copy.is_none());
    assert!(!give(&mut e, &mut text, type_key(Key::X, WITH_CTRL)).changed);
    assert_eq!(text.len(), 6);
    let lines = edit_test_lines(&e.view(&text).text, 100);
    e.press(&text, &lines, 0, 31.0, 1, false);
    assert_eq!(e.caret, 3);
    e.press(&text, &lines, 0, 31.0, 2, false);
    assert_eq!(e.selection(), bytes(0, 6));
}

#[test]
fn the_length_limit_counts_characters() {
    let mut e = Editor { max: 3, ..Editor::DEFAULT };
    let mut text = String::new();
    give(&mut e, &mut text, typed(&format!("a{FAMILY}bcd")));
    assert_eq!(text, format!("a{FAMILY}b"));
    assert!(!give(&mut e, &mut text, typed("x")).changed);
    // Belongs to the last one, so it's no longer
    assert!(give(&mut e, &mut text, typed("\u{301}")).changed);
    give(&mut e, &mut text, type_key(Key::A, WITH_CTRL));
    give(&mut e, &mut text, typed("1234"));
    assert_eq!(text, "123");
}

#[test]
fn the_app_changing_the_text_is_noticed() {
    let mut e = Editor::DEFAULT;
    let mut text = String::new();
    assert!(!e.sync(&text));
    give(&mut e, &mut text, typed("hello"));
    assert!(!e.sync(&text));
    assert!(e.sync("hello world"));
    assert_eq!(e.caret, 11);
    assert!(!e.can_undo());
    e.move_to("hello world", 5, false);
    assert!(e.sync("日本"));
    assert_eq!(e.caret, 6);
    e.move_to("日本", 3, false);
    assert!(e.sync("日"));
    assert_eq!(e.caret, 3);
    text.clear();
    press_key(&mut e, &mut text, Key::Backspace);
    assert_eq!(e.caret, 0);
}

#[test]
fn enter_submits_one_line_and_breaks_others() {
    let mut e = Editor::DEFAULT;
    let mut text = String::from("a");
    assert!(press_key(&mut e, &mut text, Key::Enter).submitted);
    assert_eq!(text, "a");
    assert!(!press_key(&mut e, &mut text, Key::Down).used);
    let mut m = many_lined();
    m.move_to(&text, 1, false);
    assert!(press_key(&mut m, &mut text, Key::Enter).changed);
    assert_eq!(text, "a\n");
    assert!(give(&mut m, &mut text, type_key(Key::Enter, WITH_CTRL)).submitted);
    assert_eq!(text, "a\n");
}

const PIECES: [&str; 10] = ["a", " ", "\n", "日", "\u{301}", "\u{200D}", "\u{1F468}", "\u{1F1E9}", "word ", "-"];

/// Plain replacing of bytes, to compare with.
fn naive(text: &str, from: usize, to: usize, with: &str) -> String {
    [&text[..from], with, &text[to..]].concat()
}

#[test]
fn random_edits_undo_and_redo_to_exactly_what_was_there() {
    for seed in 0..40 {
        let mut rng = TestRandom(seed);
        let mut e = many_lined();
        let mut text = String::from("start 日本 e\u{301}");
        // The model: every state, and which one is current. A pause before each edit makes each a step.
        let mut states = vec![text.clone()];
        let mut current = 0;
        for i in 1..=120 {
            let now = f64::from(i) * 10.0;
            let choice = rng.below(10);
            let from = caret_near(&text, rng.below(text.len() + 1));
            let to = caret_near(&text, rng.below(text.len() + 1));
            let mut changed = false;
            match choice {
                0..5 => {
                    e.move_to(&text, from, false);
                    if choice < 2 {
                        e.move_to(&text, to, true);
                    }
                    let s = e.selection();
                    let piece = PIECES[rng.below(10)];
                    let expected = naive(&text, s.from, s.to, piece);
                    assert!(e.insert(&mut text, piece, now));
                    assert_eq!(text, expected);
                    changed = true;
                }
                5 | 6 => {
                    e.move_to(&text, from, false);
                    let (go, other) = if choice == 5 {
                        (EditMove::Left, caret_before(&text, from))
                    } else {
                        (EditMove::Right, caret_after(&text, from))
                    };
                    let expected = naive(&text, from.min(other), from.max(other), "");
                    changed = e.delete(&mut text, go, now);
                    assert_eq!(text, expected);
                    assert_eq!(changed, from != other);
                }
                7 | 8 => {
                    assert_eq!(e.undo(&mut text), current > 0);
                    current = current.max(1) - 1;
                }
                _ => {
                    assert_eq!(e.redo(&mut text), current + 1 < states.len());
                    current = (current + 1).min(states.len() - 1);
                }
            }
            if changed {
                current += 1;
                states.truncate(current);
                states.push(text.clone());
            }
            assert_eq!(text, states[current]);
            assert_eq!(caret_near(&text, e.caret), e.caret);
            assert_eq!(caret_near(&text, e.anchor), e.anchor);
        }
        while e.undo(&mut text) {}
        assert_eq!(text, states[0]);
        while e.redo(&mut text) {}
        assert_eq!(text, states[states.len() - 1]);
    }
}

#[test]
fn random_typing_without_pauses_undoes_to_the_start_whatever_was_joined() {
    for seed in 100..140 {
        let mut rng = TestRandom(seed);
        let mut e = many_lined();
        let mut text = String::from("ab");
        let mut edits = 0;
        for _ in 0..80 {
            let changed = match rng.below(12) {
                0..7 => e.insert(&mut text, PIECES[rng.below(10)], 0.0),
                7 | 8 => e.delete(&mut text, EditMove::Left, 0.0),
                9 | 10 => e.delete(&mut text, EditMove::WordRight, 0.0),
                _ => {
                    let at = rng.below(text.len() + 1);
                    e.move_to(&text, at, rng.below(2) == 0);
                    false
                }
            };
            edits += usize::from(changed);
        }
        let end = text.clone();
        let mut steps = 0;
        while e.undo(&mut text) {
            steps += 1;
        }
        assert_eq!(text, "ab");
        assert!(steps < edits);
        while e.redo(&mut text) {}
        assert_eq!(text, end);
    }
}

#[test]
fn pressing_twice_takes_the_word_under_the_pointer_beside_a_line_and_from_right_to_left() {
    let text = "one two\nthree four";
    let lines = edit_test_lines(text, 40);
    let mut e = many_lined();
    e.press(text, &lines, 1, -5.0, 2, false);
    assert_eq!(e.selected(text), "three");
    // From 90 down to 60, 6 each
    for (x, word) in [(89.0, "אב"), (85.0, "אב"), (83.0, "אב"), (79.0, "אב"), (71.0, "גד"), (61.0, "גד")] {
        assert_eq!(word_under("אב גד", x), word, "at {x}");
    }
    // The other way in the middle, from 36 down to 18
    for (x, word) in [(7.0, "ab"), (19.0, "אבג"), (22.0, "אבג"), (35.0, "אבג"), (43.0, "cd"), (53.0, "cd")] {
        assert_eq!(word_under("ab אבג cd", x), word, "at {x}");
    }
}

/// What pressing twice at `x` selects in a line 90 wide.
fn word_under(text: &str, x: f32) -> String {
    let p = test_para(TestBidi, text, 90.0, Style::DEFAULT);
    let mut e = Editor::DEFAULT;
    e.press(&p.text, &p, 0, x, 2, false);
    e.selected(&p.text).into()
}
