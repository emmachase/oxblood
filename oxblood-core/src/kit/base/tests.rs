use std::rc::Rc;

use crate::*;

fn mono() -> Ui {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    ui.begin(Vec::new(), 0.0);
    ui
}

fn steps(from: f32, to: f32, step: f32) -> Range {
    range(from, to, Steps { step })
}

fn smooth(from: f32, to: f32) -> Range {
    range(from, to, Steps::DEFAULT)
}

#[test]
fn the_apps_style_wins_field_by_field() {
    let base = style()
        .pad_x(12.0)
        .gap(6.0)
        .bg(rgb(0x202020))
        .radius(8.0)
        .min_h(32.0)
        .cursor(Cursor::Pointer)
        .pressable(true)
        .key("base");
    let s = base.under(style().gap(10.0).w(Len::Fill).key("mine"));
    assert!(s.gap == 10.0 && s.pad_x == 12.0 && s.radius == 8.0 && s.min_h == 32.0);
    assert!(matches!(s.w, Len::Fill));
    assert!(s.cursor == Cursor::Pointer && s.pressable && s.key == "mine");
}

#[test]
fn whats_said_in_general_wins_over_the_widgets_details() {
    let base =
        style().pad_x(12.0).pad_t(3.0).corners(corners(4.0)).borders(Edges { l: 1.0, ..Edges::DEFAULT }).min_h(32.0);
    let s = base.under(style().pad(2.0).radius(9.0).border(1.0).h(20.0));
    assert_eq!(s.padding(), Edges { l: 2.0, t: 2.0, r: 2.0, b: 2.0 });
    assert!(s.corners.is_none() && s.borders.is_none() && !is_set(s.min_h));
    let x = style().pad_l(12.0).pad_t(3.0).under(style().pad_x(5.0));
    assert_eq!(x.padding(), Edges { l: 5.0, t: 3.0, r: 5.0, b: 0.0 });
}

#[test]
fn another_background_gets_states_and_text_of_its_own() {
    let c = Theme::dark().colors(Tone::Plain);
    let s =
        style().bg(c.bg).fg(c.fg).hover(look().bg(c.hover)).press(look().bg(c.press)).under(style().bg(rgb(0xffe000)));
    assert!(contrast(s.fg, s.bg) >= 4.5);
    assert!(s.hover.bg.luminance() > s.bg.luminance() && s.press.bg.luminance() > s.hover.bg.luminance());
    let own = style().bg(c.bg).hover(look().bg(c.hover)).under(style().bg(BLACK).hover(look().bg(WHITE)));
    assert_eq!(own.hover.bg.r, 1.0);
}

#[test]
fn every_tone_can_be_read_in_every_state() {
    let themes = [
        Theme::dark(),
        Theme::light(),
        Theme::dark().with_accent(rgb(0x3b82f6)),
        Theme::light().with_accent(rgb(0xffd400)),
    ];
    for t in themes {
        for tone in [Tone::Plain, Tone::Accent, Tone::Danger, Tone::Good] {
            let c = t.colors(tone);
            for bg in [c.bg, c.hover, c.press] {
                assert!(contrast(c.fg, bg) >= 4.5);
            }
        }
        // See-through ones on the panel
        let q = t.colors(Tone::Quiet);
        for over in [q.hover, q.press] {
            assert!(contrast(q.fg, t.panel.mix(over.alpha(1.0 / over.a), over.a)) >= 4.5);
        }
    }
}

#[test]
fn whats_disabled_is_faint_once_however_deep() {
    let mut ui = mono();
    let hand = || style().cursor(Cursor::Pointer);
    let off = || style().disabled(true);
    assert_eq!(ui.dress(hand(), off()).opacity, OFF);
    assert_eq!(ui.dress(hand(), off()).cursor, Cursor::Default);
    ui.col(off(), |ui| {
        assert_eq!(ui.dress(style(), style()).opacity, OFF);
        let s = ui.dress(style(), off());
        ui.col(s, |ui| assert_eq!(ui.dress(style(), off()).opacity, 1.0));
    });
    assert_eq!(ui.dress(hand(), style()).cursor, Cursor::Pointer);
}

#[test]
fn heights_follow_the_text() {
    let t = Theme::dark();
    assert_eq!(t.height(14.0), 32.0);
    assert_eq!(t.height(28.0), 64.0);
    let mut ui = mono();
    ui.col(style().size(20.0), |ui| {
        ui.col(style(), |ui| assert!(ui.text_size(UNSET) == 20.0 && ui.text_size(9.0) == 9.0));
    });
    assert_eq!(ui.text_size(UNSET), 14.0);
}

#[test]
fn ranges_snap_to_steps_and_to_both_ends() {
    let r = steps(0.0, 10.0, 4.0);
    assert!(r.snap(1.9) == 0.0 && r.snap(2.1) == 4.0 && r.snap(8.9) == 8.0 && r.snap(9.1) == 10.0);
    assert_eq!(r.snap(99.0), 10.0);
    assert_eq!(steps(0.0, 1.0, 0.1).snap(0.31), 0.3);
    assert_eq!(smooth(0.0, 1.0).snap(0.31), 0.31);
    let down = steps(10.0, 0.0, 1.0);
    assert!(down.part(10.0) == 0.0 && down.at(0.2) == 8.0 && down.moved(5.0, 1.0) == 4.0 && down.snap(-3.0) == 0.0);
    assert!(smooth(3.0, 3.0).part(3.0) == 0.0 && smooth(3.0, 3.0).at(0.7) == 3.0);
}

#[test]
fn numbers_are_written_with_as_many_digits_as_steps_need() {
    assert_eq!(steps(0.0, 10.0, 1.0).text(4.0), "4");
    assert_eq!(steps(0.0, 1.0, 0.25).text(0.5), "0.50");
    assert_eq!(steps(0.0, 1.0, 0.1).text(0.3), "0.3");
    assert_eq!(smooth(0.0, 1.0).text(0.5), "0.50");
    assert_eq!(smooth(0.0, 500.0).text(3.0), "3");
    assert_eq!(steps(0.0, 1.0, 0.05).text(0.0), "0.00");
    assert_eq!(fixed(-1.005, 1), "-1.0");
    assert_eq!(fixed(-0.01, 1), "0.0");
    assert_eq!(fixed(1.96, 1), "2.0");
    assert_eq!(fixed(12.05, 2), "12.05");
}

#[test]
fn steps_that_dont_begin_at_a_whole_number_show_where_they_are() {
    assert_eq!(steps(0.5, 5.5, 1.0).text(1.5), "1.5");
    assert_eq!(steps(0.0, 10.5, 1.0).text(10.5), "10.5");
    assert_eq!(steps(-1.5, 1.0, 0.25).text(0.25), "0.25");
    // Not more than needed
    assert_eq!(steps(0.0, std::f32::consts::TAU, 0.1).text(0.3), "0.30");
    assert_eq!(steps(-100.0, 100.0, 5.0).text(5.0), "5");
}
