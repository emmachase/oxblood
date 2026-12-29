use super::*;

/// `text` with a letter for each class: capitals are Hebrew, `~` an Arabic letter, `^` an Arabic digit, `_` a mark.
fn told(text: &str) -> String {
    let chars: Vec<u32> = text.bytes().map(u32::from).collect();
    let classes: Vec<Bidi> = text
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' => L,
            b'A'..=b'Z' => R,
            b'~' => AL,
            b'^' => AN,
            b'_' => NSM,
            _ => fixed_class(b.into()).unwrap_or(ON),
        })
        .collect();
    levels(&chars, &classes).iter().map(u8::to_string).collect()
}

#[test]
fn the_first_letter_gives_a_line_its_direction() {
    assert_eq!(told("abc"), "000");
    assert_eq!(told("ABC"), "111");
    assert_eq!(told("123"), "000");
    assert_eq!(told("a BC d"), "001100");
    assert_eq!(told("A bc D"), "112211");
    assert_eq!(told("!A"), "11");
    assert_eq!(told("!a"), "00");
}

#[test]
fn numbers_run_left_to_right_inside_right_to_left_text() {
    assert_eq!(told("A 12"), "1122");
    assert_eq!(told("a B 12 c"), "00112200");
    // Signs and separators inside a number belong to it, others don't
    assert_eq!(told("A 1.5"), "11222");
    assert_eq!(told("A 1,"), "1121");
    assert_eq!(told("A 5%"), "1122");
    assert_eq!(told("A $5"), "1122");
    // After Arabic letters a plus or percent isn't part of the number
    assert_eq!(told("~ 5%"), "1121");
    assert_eq!(told("~ ^,^"), "11222");
    assert_eq!(told("a 1-2"), "00000");
}

#[test]
fn spaces_and_marks_follow_whats_around_them() {
    assert_eq!(told("A B"), "111");
    assert_eq!(told("a A_ b"), "001100");
    assert_eq!(told("ab CD "), "000110");
    assert_eq!(told("AB cd "), "111221");
}

#[test]
fn brackets_go_the_same_way() {
    // Hebrew with Latin in brackets: they are the paragraph's, not the Latin's
    assert_eq!(told("A (bc) 1"), "11122112");
    assert_eq!(told("a (BC) d"), "00011000");
    // Hebrew in brackets after Hebrew in Latin text keeps them with it
    assert_eq!(told("a B (C) d"), "001111100");
    assert_eq!(told("a B[(C)] d"), "0011111100");
}
