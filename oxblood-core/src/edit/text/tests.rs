use super::*;
use crate::test_support::*;

fn bytes(from: usize, to: usize) -> EditRange {
    EditRange { from, to }
}

#[test]
fn a_caret_inside_a_character_moves_to_its_end() {
    // e and a combining acute, 3 bytes
    let text = "e\u{301}x";
    assert_eq!([0, 1, 2, 3, 9].map(|at| caret_near(text, at)), [0, 3, 3, 3, 4]);
    assert_eq!(FAMILY.len(), 18);
    for i in 1..19 {
        assert_eq!(caret_near(FAMILY, i), 18);
    }
    // Two flags of two letters of 4 bytes each
    let flags = "\u{1F1E9}\u{1F1EA}\u{1F1EB}\u{1F1F7}";
    assert_eq!([4, 8, 12].map(|at| caret_near(flags, at)), [8, 8, 16]);
}

#[test]
fn words_go_to_the_start_of_the_next_one_and_back() {
    let text = "don't stop, now";
    assert_eq!([0, 6, 10, 12].map(|at| word_after(text, at)), [6, 10, 12, 15]);
    assert_eq!([15, 12, 10, 6].map(|at| word_before(text, at)), [12, 10, 6, 0]);
}

#[test]
fn words_stop_at_the_ends_of_lines() {
    let text = "ab \n  cd";
    assert_eq!([0, 3, 4].map(|at| word_after(text, at)), [3, 4, 6]);
    assert_eq!([6, 4].map(|at| word_before(text, at)), [4, 3]);
}

#[test]
fn a_script_is_a_word_where_there_are_no_spaces() {
    // Three Han, three Hiragana, two Katakana, 3 bytes each
    let text = "日本語をよむテス";
    assert_eq!([0, 9, 18].map(|at| word_after(text, at)), [9, 18, 24]);
    assert_eq!(word_before(text, 24), 18);
    assert_eq!(word_around(text, 12), bytes(9, 18));
}

#[test]
fn the_word_around_a_character() {
    let text = "one two";
    assert_eq!(word_around(text, 5), bytes(4, 7));
    assert_eq!(word_around(text, 0), bytes(0, 3));
    assert_eq!(word_around(text, 3), bytes(3, 4));
    assert_eq!(word_around("cafe\u{301}s!", 3), bytes(0, 7));
}

#[test]
fn words_are_letters_and_whats_between_them_stops_too() {
    let s = "foo bar.baz, don't";
    assert_eq!([0, 4, 11, 13, 18, 3].map(|at| word_after(s, at)), [4, 11, 13, 18, 18, 4]);
    assert_eq!([18, 13, 6, 0].map(|at| word_before(s, at)), [13, 11, 4, 0]);
    assert_eq!(word_around(s, 5), bytes(4, 11));
    assert_eq!(word_around(s, 11), bytes(11, 12));
    assert_eq!(word_around("漢字かな", 3), bytes(0, 6));
    assert_eq!([0, 1].map(|at| word_after("a\n\nb", at)), [1, 2]);
    assert_eq!(caret_after("a👍🏽", 1), 9);
    assert_eq!(caret_before("a👍🏽", 9), 1);
    assert_eq!(caret_before("", 0), 0);
}

#[test]
fn a_line_ends_at_every_kind_of_newline() {
    // U+2028 has 3 bytes
    let text = "ab\u{2028}cd\r\nef";
    assert_eq!(line_around(text, 1), bytes(0, 2));
    assert_eq!(line_around(text, 6), bytes(5, 7));
    assert_eq!(line_around(text, 10), bytes(9, 11));
}
