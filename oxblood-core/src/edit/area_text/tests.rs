use super::*;
use crate::test_support::*;

#[test]
fn a_long_text_that_changes_has_the_same_parts_as_if_it_was_new() {
    let pieces = ["a", "\n", "\r", "\r\n", "bc\nd", "\u{2028}", "日", "\n\n", "words here"];
    for seed in 0..60 {
        let mut rng = TestRandom(seed);
        let mut text = String::from(if seed % 3 == 0 { "" } else { "one\r\ntwo\n\nthree\u{2028}four\n" });
        let mut a = AreaText::DEFAULT;
        assert!(a.update(&text));
        assert!(!a.update(&text));
        for _ in 0..60 {
            let from = text.floor_char_boundary(rng.below(text.len() + 1));
            let to = text.floor_char_boundary((from + rng.below(6)).min(text.len())).max(from);
            let with = if rng.below(4) == 0 { "" } else { pieces[rng.below(9)] };
            text.replace_range(from..to, with);
            a.update(&text);
            let mut b = AreaText::DEFAULT;
            b.update(&text);
            assert_eq!(a.text, text);
            assert_eq!(a.parts.len(), b.parts.len());
            for (j, (a, b)) in a.parts.iter().zip(&b.parts).enumerate() {
                assert_eq!((a.from, a.to, a.first), (b.from, b.to, j));
            }
        }
    }
}

#[test]
fn the_lines_of_an_area_are_those_of_its_text_in_one_piece() {
    let text = "aaaa bbbb cccc\n\nddddddddddddddd e\nlast 日本 one\n";
    let whole = test_para(MonoFonts, text, 60.0, Style::DEFAULT);
    let mut ui = mono_ui();
    let mut area = AreaText::DEFAULT;
    area.update(text);
    area.w = 60.0;
    test_layout(&mut ui, |ui| {
        for (i, p) in area.parts.iter().enumerate() {
            let style = style().role(Role::Text).w(60.0).key(format!("p{i}"));
            let n = ui.start_text(&text[p.from..p.to], EditRange::DEFAULT, style);
            area.shown.push(AreaShown { part: i, id: ui.nodes[n as usize].id });
            ui.shut();
        }
    });
    area.learn(&ui);
    assert_eq!(area.height(), whole.h);
    assert_eq!(whole.lines.len(), 8);
    let lines = AreaLines { area, texts: ui.texts };
    assert_eq!(lines.total(), whole.total());
    for i in 0..whole.lines.len() {
        assert_eq!(lines.bytes(i), whole.bytes(i));
        assert_eq!(lines.line_at(i as f32 * 12.0 + 1.0), i);
        for x in 0..80 {
            assert_eq!(lines.at_x(i, x as f32), whole.at_x(i, x as f32));
        }
        for at in whole.bytes(i).from..=whole.bytes(i).to {
            assert_eq!(lines.x_at(i, at), whole.x_at(i, at));
        }
    }
}
