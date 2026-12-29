//! With [`MonoFonts`] at size 10, so every character is 6 wide and a line is 12 high.

use std::rc::Rc;

use super::*;
use crate::test_support::*;

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

fn mono_para(text: &str, w: f32, style: Style) -> Para {
    test_para(MonoFonts, text, w, style)
}

/// The para of the node with this key.
fn para_of<'a>(ui: &'a Ui, key: &str) -> &'a Para {
    &ui.texts.paras[ui.nodes[test_node(ui, key)].para as usize]
}

/// The lines with `|` between, and `…` where one was cut.
fn test_lines(p: &Para) -> String {
    let line = |l: &ParaLine| {
        let text = &p.text[l.start as usize..l.end as usize];
        if l.dots { format!("{text}…") } else { text.to_string() }
    };
    p.lines.iter().map(line).collect::<Vec<_>>().join("|")
}

fn wrapped(text: &str, w: f32, style: Style) -> String {
    test_lines(&mono_para(text, w, style))
}

fn glyphs_of(p: &Para, line: usize) -> Vec<PlacedGlyph> {
    let mut glyphs = Vec::new();
    p.glyphs(line, &mut glyphs);
    glyphs
}

/// The clusters of a line from left to right.
fn test_order(p: &Para, line: usize) -> Vec<u32> {
    glyphs_of(p, line).iter().map(|g| g.cluster).collect()
}

fn rects_of(p: &Para, from: u32, to: u32) -> Vec<Rect> {
    let mut out = Vec::new();
    p.rects(from, to, &mut out);
    out
}

fn caret_x(p: &Para, at: u32) -> f32 {
    p.caret(TextSpot::new(at)).x
}

#[test]
fn lines_break_at_spaces_after_hyphens_between_cjk_characters_and_at_newlines() {
    // 10 characters
    assert_eq!(wrapped("aaa bbb ccc", 60.0, style()), "aaa bbb|ccc");
    assert_eq!(wrapped("aaaa bbbbb cc", 60.0, style()), "aaaa bbbbb|cc");
    assert_eq!(wrapped("aaaa   bbbbbbbb", 60.0, style()), "aaaa|bbbbbbbb");
    assert_eq!(wrapped("well-known-thing", 60.0, style()), "well-|known-|thing");
    assert_eq!(wrapped("on 2026-12-23 at", 60.0, style()), "on|2026-12-23|at");
    assert_eq!(wrapped("use --version", 60.0, style()), "use|--version");
    assert_eq!(wrapped("日本語。文字", 18.0, style()), "日本|語。文|字");
    assert_eq!(wrapped("ab「日本」", 24.0, style()), "ab「日|本」");
    assert_eq!(wrapped("ab「日本」", 18.0, style()), "ab|「日|本」");
    assert_eq!(wrapped("a\n\nb\r\nc\n", 60.0, style()), "a||b|c|");
    assert_eq!(wrapped("aa\u{2028}b", 60.0, style()), "aa|b");
}

#[test]
fn words_are_only_broken_inside_when_they_dont_fit_alone() {
    assert_eq!(wrapped("aa bbbbbbbbbbbbb c", 60.0, style()), "aa|bbbbbbbbbb|bbb c");
    // A family of three people is one character
    assert_eq!(wrapped(&format!("ab{FAMILY}cd"), 12.0, style()), format!("ab|{FAMILY}|cd"));
    assert_eq!(wrapped("ab", 0.0, style()), "a|b");
    assert_eq!(wrapped("aaaa bbbb cccc", 30.0, style().nowrap(true)), "aaaa bbbb cccc");
}

#[test]
fn too_many_lines_end_with_an_ellipsis() {
    let one = || style().lines(1u32);
    let two = || style().lines(2u32);
    assert_eq!(wrapped("aaa bbb ccc ddd", 60.0, one()), "aaa bbb c…");
    assert_eq!(wrapped("aaa bbb ccc ddd", 54.0, one()), "aaa bbb…");
    assert_eq!(wrapped("aaa bbb ccc ddd", 42.0, two()), "aaa bbb|ccc ddd");
    assert_eq!(wrapped("aaa bbb ccc ddd", 36.0, two()), "aaa|bbb c…");
    assert_eq!(wrapped("aaa bbb ccc", 30.0, one().nowrap(true)), "aaa…");
    assert_eq!(wrapped("aaaaaaaa", 30.0, two()), "aaaaa|aaa");
    assert_eq!(wrapped("aaaaaaaaaaaa", 30.0, two()), "aaaaa|aaaa…");
    assert_eq!(wrapped("a\nb", 60.0, one()), "a…");
    assert_eq!(wrapped("a\nb", 60.0, two()), "a|b");
    let p = mono_para("aaa bbb ccc ddd", 60.0, one());
    assert_eq!((p.w, p.h), (60.0, 12.0));
    let glyphs = glyphs_of(&p, 0);
    assert_eq!((glyphs.len(), glyphs[9].id), (10, 0x2026));
    assert!((glyphs[9].x - 54.0).abs() < 0.01);
}

#[test]
fn a_text_with_one_line_gets_as_narrow_as_its_row_wants() {
    let mut ui = mono();
    test_layout(&mut ui, |ui| {
        ui.row(style().w(70.0), |ui| {
            ui.text("aaaaaaaaaa", style().key("a").lines(1u32));
            ui.block(style().w(40.0));
        });
    });
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 30.0, 12.0));
    assert_eq!(test_lines(para_of(&ui, "a")), "aaaa…");
}

#[test]
fn lines_go_where_text_align_says() {
    let p = mono_para("aaaa bb", 30.0, style().text_align(Align::End));
    assert_eq!((p.lines[0].x, p.lines[1].x), (6.0, 18.0));
    let q = mono_para("aaaa bb", 30.0, style().text_align(Align::Center).line_height(2.0));
    assert_eq!((q.lines[0].x, q.lines[1].x, q.lines[1].y, q.h), (3.0, 9.0, 20.0, 40.0));
    // The font's 10 are in the middle of the 20
    assert_eq!((q.lines[0].base, p.lines[0].base), (13.0, 9.0));
}

#[test]
fn spacing_goes_after_every_character_and_a_tab_is_four_spaces() {
    let p = mono_para("ab", 90.0, style().spacing(2.0));
    let glyphs = glyphs_of(&p, 0);
    assert_eq!((p.w, glyphs[1].x, glyphs[1].y), (16.0, 8.0, 9.0));
    assert_eq!(mono_para("a\tb", 90.0, style()).w, 36.0);
}

#[test]
fn an_empty_text_is_one_line_high() {
    let p = mono_para("", 90.0, style());
    assert_eq!((p.h, p.lines.len(), p.w), (12.0, 1, 0.0));
    let c = p.caret(TextSpot::new(0));
    assert_eq!((c.x, c.h), (0.0, 12.0));
    assert_eq!(p.hit(vec2(50.0, 50.0)).at, 0);
}

#[test]
fn carets_only_stop_between_whole_characters() {
    // A thumb and its skin color are 4 bytes and 6 wide each, the character is both
    let p = mono_para("a👍🏽日b", 90.0, style());
    assert_eq!([1, 5, 9, 12, 13].map(|at| caret_x(&p, at)), [6.0, 6.0, 18.0, 24.0, 30.0]);
    assert_eq!([11.0, 13.0, 20.0, 22.0, -5.0, 500.0].map(|x| p.hit(vec2(x, 5.0)).at), [1, 9, 9, 12, 0, 13]);
}

#[test]
fn where_a_line_breaks_a_caret_can_be_at_its_end_or_at_the_start_of_the_next() {
    let p = mono_para("aaaaaaaaaaaa", 60.0, style());
    let next = p.caret(TextSpot::new(10));
    let end = p.caret(TextSpot { at: 10, upstream: true });
    assert_eq!((next.x, next.line, next.y), (0.0, 1, 12.0));
    assert!((end.x - 60.0).abs() < 0.01);
    assert_eq!(end.line, 0);
    assert_eq!(p.hit(vec2(59.0, 5.0)), TextSpot { at: 10, upstream: true });
    assert_eq!(p.hit(vec2(1.0, 13.0)), TextSpot::new(10));
    // With a space, the caret can be on both sides of it
    let q = mono_para("aaa bbb ccc", 60.0, style());
    assert_eq!((caret_x(&q, 7), q.caret(TextSpot::new(7)).line), (42.0, 0));
    assert_eq!((caret_x(&q, 8), q.caret(TextSpot::new(8)).line), (0.0, 1));
    assert_eq!(q.caret(TextSpot { at: 8, upstream: true }).x, 48.0);
    assert_eq!(caret_x(&q, 11), 18.0);
    // An empty line has one too
    let r = mono_para("a\n\nb", 60.0, style());
    assert_eq!([1, 2, 3].map(|at| r.caret(TextSpot::new(at)).line), [0, 1, 2]);
    assert_eq!(r.hit(vec2(9.0, 15.0)).at, 2);
}

#[test]
fn a_selection_is_a_rectangle_per_line() {
    let out = rects_of(&mono_para("aaa bbb ccc", 60.0, style()), 4, 10);
    // With the space the line was broken at
    assert_eq!(out.len(), 2);
    assert!(is_near(out[0], 24.0, 0.0, 24.0, 12.0) && is_near(out[1], 0.0, 12.0, 12.0, 12.0));
    let p = mono_para("aa\n\nb", 60.0, style());
    let out = rects_of(&p, 1, 5);
    // Newlines are 3 wide
    assert_eq!(out.len(), 3);
    assert!(is_near(out[0], 6.0, 0.0, 9.0, 12.0) && is_near(out[1], 0.0, 12.0, 3.0, 12.0));
    assert!(is_near(out[2], 0.0, 24.0, 6.0, 12.0));
    // Only the newline: after the two letters
    let out = rects_of(&p, 2, 3);
    assert_eq!(out.len(), 1);
    assert!(is_near(out[0], 12.0, 0.0, 3.0, 12.0));
}

#[test]
fn text_from_right_to_left_is_reordered() {
    // Letters at bytes 3, 5 and 7 between "ab " and " cd"
    let p = test_para(TestBidi, "ab אבג cd", 90.0, style());
    assert_eq!(test_order(&p, 0), [0, 1, 2, 7, 5, 3, 9, 10, 11]);
    assert_eq!([2, 3, 5, 9].map(|at| caret_x(&p, at)), [12.0, 36.0, 30.0, 36.0]);
    assert_eq!([33.5, 23.0, 10.0].map(|x| p.hit(vec2(x, 5.0)).at), [3, 7, 2]);
    let out = rects_of(&p, 1, 5);
    assert_eq!(out.len(), 2);
    assert!(is_near(out[0], 6.0, 0.0, 12.0, 12.0) && is_near(out[1], 30.0, 0.0, 6.0, 12.0));
    // Starts at the right
    let q = test_para(TestBidi, "אב גד", 18.0, style());
    assert_eq!(test_lines(&q), "אב|גד");
    assert!(q.lines[1].rtl);
    assert_eq!((q.lines[1].x, caret_x(&q, 5), caret_x(&q, 9)), (6.0, 18.0, 6.0));
}

#[test]
fn the_same_text_at_two_widths_is_kept_twice_and_once_at_the_same() {
    let mut ui = mono();
    for _ in 0..3 {
        test_layout(&mut ui, |ui| {
            ui.text("aaa bbb", style().key("a").w(20.0));
            ui.text("aaa bbb", style().key("b").w(60.0));
            ui.text("aaa bbb", style().key("c").w(90.0));
        });
        assert_eq!(ui.texts.paras.len(), 2);
        let [a, b, c] = ["a", "b", "c"].map(|key| ui.nodes[test_node(&ui, key)].para);
        assert!(c == b && a != b);
        assert_eq!((test_rect(&ui, "a").h, test_rect(&ui, "b").h), (24.0, 12.0));
    }
}

#[test]
fn a_held_text_stays_as_it_was() {
    let mut ui = mono();
    test_layout(&mut ui, |ui| ui.text("aaa bbb", style().key("a").w(20.0)));
    let para = ui.nodes[test_node(&ui, "a")].para;
    for _ in 0..PARA_LIFE * 2 {
        ui.texts.hold(para);
        test_layout(&mut ui, |ui| ui.text("aaa bbb", style().key("b").w(60.0)));
    }
    assert_eq!(ui.texts.paras[para as usize].lines.len(), 2);
}

#[test]
fn numbers_stay_from_left_to_right_inside_text_from_right_to_left() {
    let p = test_para(TestBidi, "אב 12 גד", 90.0, style());
    assert_eq!(test_order(&p, 0), [10, 8, 7, 5, 6, 4, 2, 0]);
    assert!(p.lines[0].rtl);
    assert_eq!(p.lines[0].x, 42.0);
    // 42 is where the last letter ends, and the number is after 3 characters
    assert_eq!([0, 5, 6].map(|at| caret_x(&p, at)), [90.0, 60.0, 66.0]);
}

#[test]
fn a_line_goes_the_way_of_its_paragraph_and_so_do_spaces_at_its_end() {
    let p = test_para(TestBidi, "ab אב גד", 30.0, style());
    assert_eq!(test_lines(&p), "ab אב|גד");
    assert!(!p.lines[1].rtl);
    assert_eq!(p.lines[1].x, 0.0);
    let q = test_para(TestBidi, "ab אב  ", 90.0, style());
    assert_eq!([3, 7, 8, 9].map(|at| caret_x(&q, at)), [30.0, 30.0, 36.0, 42.0]);
    let two = test_para(TestBidi, "ab\nאב", 30.0, style());
    assert!(!two.lines[0].rtl && two.lines[1].rtl);
    assert_eq!(two.lines[1].x, 18.0);
}

/// "aa ", "bbb" twice as large and " cc" in a box `w` wide.
fn test_rich(ui: &mut Ui, w: f32) -> Para {
    test_layout(ui, |ui| {
        ui.rich(style().key("r").w(w), |p| {
            p.text("aa ", span().fg(BLACK));
            p.text("bbb", span().size(20.0));
            p.text(" cc", span().underline(true));
        });
    });
    para_of(ui, "r").clone()
}

#[test]
fn a_text_of_several_styles_wraps_as_one() {
    let mut ui = mono();
    let p = test_rich(&mut ui, 90.0);
    // 18 + 36 + 18, and as high as its largest part
    assert!((p.w - 72.0).abs() < 0.01);
    assert_eq!((p.h, p.lines[0].base), (24.0, 18.0));
    let glyphs = glyphs_of(&p, 0);
    assert_eq!((glyphs.len(), glyphs[2].size, glyphs[3].size, glyphs[6].size), (9, 10.0, 20.0, 10.0));
    assert!((glyphs[4].x - 30.0).abs() < 0.01);
    assert_eq!(glyphs[4].y, 18.0);
    let n = test_node(&ui, "r") as u32;
    let spans: Vec<u32> = glyphs.iter().map(|g| ui.span_at(n, g.cluster)).collect();
    assert_eq!(spans, [0, 0, 0, 1, 1, 1, 2, 2, 2]);
    assert_eq!(ui.span_at(n, 9), NIL);
    let q = test_rich(&mut ui, 60.0);
    assert_eq!(test_lines(&q), "aa bbb|cc");
    assert_eq!((q.lines[1].h, q.h), (12.0, 36.0));
    test_layout(&mut ui, |ui| {
        ui.rich(style().key("w").w(30.0).line_height(2.0), |p| {
            p.text("x ab", span());
            p.text("cd", span().weight(Weight::Exact(650)));
            p.text("\ne", span().size(20.0));
        });
    });
    let r = para_of(&ui, "w");
    assert_eq!(test_lines(r), "x|abcd|e");
    assert_eq!((r.lines[1].h, r.lines[2].h), (20.0, 40.0));
}

#[test]
fn parts_that_only_have_other_colors_share_the_shaping_of_the_plain_text() {
    let mut ui = mono();
    test_layout(&mut ui, |ui| {
        ui.text("one two", style());
        ui.rich(style(), |p| {
            p.text("one ", span().fg(WHITE).link(1u32));
            p.text("two", span().strike(true));
        });
        ui.rich(style(), |p| {
            p.text("one ", span());
            p.text("two", span().features("tnum"));
        });
        ui.text("one two", style().features("tnum"));
    });
    assert_eq!(ui.texts.paras.len(), 3);
    assert_eq!(ui.nodes[1].para, ui.nodes[2].para);
    assert_ne!(ui.nodes[3].para, ui.nodes[4].para);
    assert_eq!(ui.texts.paras[ui.nodes[4].para as usize].spec.features, "tnum");
}

#[test]
fn parts_from_right_to_left_are_in_the_order_of_the_whole_line() {
    let mut ui = Ui::new(Rc::new(TestBidi));
    test_layout(&mut ui, |ui| {
        ui.rich(style().key("r").w(90.0), |p| {
            p.text("אב ", span());
            p.text("12", span().size(20.0));
            p.text(" גד", span().weight(Weight::Bold));
        });
    });
    let p = para_of(&ui, "r");
    assert_eq!(test_order(p, 0), [10, 8, 7, 5, 6, 4, 2, 0]);
    assert_eq!(p.w, 60.0);
}
