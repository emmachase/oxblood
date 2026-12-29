use std::rc::Rc;

use oxblood_core::{
    CLEAR, Fonts, Glyph, GlyphImage, ImageId, MonoFonts, Para, Shaped, TextRun, TextSpec, linear, rgb, span, style,
};

use super::*;
use crate::pretend::*;

const NOTHING: &str = "nothing found\n";

/// What the lint finds in a hand-made tree, without refs.
fn linted(body: impl FnOnce(&mut Ui)) -> String {
    let mut ui = small_window();
    let mut refs = Refs::new();
    hand_made(&mut ui, body);
    let text = findings_text(&lint(&ui, &mut refs), None);
    refs.strip(text)
}

fn hint(ui: &mut Ui, bg: Color, fg: Color, size: f32, opacity: f32) {
    ui.col(style().key("card").bg(bg).size(size), |ui| {
        put_open(ui, 0.0, 0.0, 200.0, 40.0);
        ui.text("Hint", style().key("hint").fg(fg).opacity(opacity));
        put(ui, 0.0, 0.0, 50.0, 18.0);
    });
}

#[test]
fn a_child_that_sticks_out_is_found() {
    let text = linted(|ui| {
        ui.row(style().key("bar"), |ui| {
            put_open(ui, 0.0, 0.0, 320.0, 40.0);
            ui.block(style().key("wide"));
            put(ui, 10.0, 0.0, 346.0, 40.0);
        });
    });
    assert_eq!(
        text,
        r##"overflow: box #wide
  sticks out 36 to the side of box #bar, 346 wide from 10 in 320
  fix: w(Len::Fill).min_w(0.0) on what may shrink, or wrap(true) on the row
1 finding
"##
    );
}

#[test]
fn whats_cut_off_scrolls_or_is_off_by_half_a_pixel_doesnt_stick_out() {
    let inside = |around: Style, x: f32, w: f32, h: f32| {
        linted(|ui| {
            ui.row(around, |ui| {
                put_open(ui, 0.0, 0.0, 320.0, 40.0);
                ui.block(style().key("big"));
                put(ui, x, 0.0, w, h);
            });
        })
    };
    assert_eq!(inside(style().key("bar").clip(true), 10.0, 346.0, 40.0), NOTHING);
    assert_eq!(inside(style().key("bar").flow(Flow::Column).scroll_y(true), 0.0, 320.0, 400.0), NOTHING);
    assert_eq!(inside(style().key("bar"), 0.0, 320.4, 40.4), NOTHING);
}

fn cut_text(ui: &mut Ui, lines: u32) {
    ui.text("Longer than this", style().key("t").lines(lines));
    put(ui, 0.0, 0.0, 50.0, 18.0);
    let me = ui.nodes.last_mut().unwrap();
    me.para = 0;
    ui.kept[me.kept as usize].cut = true;
    let mut para = Para::default();
    (para.w, para.h) = (120.0, 18.0);
    ui.texts.paras = vec![para];
}

#[test]
fn text_without_enough_room_is_found_unless_an_ellipsis_was_asked_for() {
    assert_eq!(
        linted(|ui| cut_text(ui, 0)),
        r##"text-clipped: text "Longer than this" #t
  the text needs 120x18 and has 50x18
  fix: a bigger box, h(Len::Fit), or lines(1) for an ellipsis
1 finding
"##
    );
    assert_eq!(linted(|ui| cut_text(ui, 1)), NOTHING);
}

#[test]
fn faint_text_is_found_with_a_color_that_would_do() {
    // 0x777777 on white has 4.478, one step of 20 to black is 0x717171 with 4.876
    assert_eq!(
        linted(|ui| hint(ui, WHITE, rgb(0x777777), 14.0, 1.0)),
        r##"contrast: text "Hint" #hint
  4.48 of 4.5: rgb(0x777777) on rgb(0xffffff)
  fix: fg: rgb(0x717171) has 4.88
1 finding
"##
    );
    // Large text needs only 3
    assert_eq!(linted(|ui| hint(ui, WHITE, rgb(0x777777), 24.0, 1.0)), NOTHING);
}

/// What's found about a black text on a white page, with a box behind it that's its neighbor.
fn on_backdrop(back: Style, w: f32) -> String {
    linted(|ui| {
        ui.stack(style().key("page").bg(WHITE), |ui| {
            put_open(ui, 0.0, 0.0, 200.0, 100.0);
            ui.block(back);
            put(ui, 0.0, 0.0, w, 100.0);
            ui.col(style().key("front"), |ui| {
                put_open(ui, 0.0, 0.0, 200.0, 100.0);
                ui.text("Hint", style().key("hint").fg(BLACK).size(14.0));
                put(ui, 10.0, 10.0, 50.0, 18.0);
            });
        });
    })
}

const DARK: Color = rgb(0x101010);

#[test]
fn a_box_under_a_text_counts_for_contrast_also_when_the_text_isnt_inside_of_it() {
    assert!(on_backdrop(style().bg(DARK), 200.0).contains("rgb(0x000000) on rgb(0x101010)"));
    assert!(on_backdrop(style().gradient(linear(DARK, WHITE, 0.25)), 200.0).contains("on rgb(0x101010)"));
    // One that isn't behind all of it, can't be seen or has a picture on it says nothing
    assert_eq!(on_backdrop(style().bg(DARK), 40.0), NOTHING);
    assert_eq!(on_backdrop(style().bg(DARK).opacity(0.0), 200.0), NOTHING);
}

#[test]
fn a_text_over_a_picture_is_told_as_one_that_wasnt_checked() {
    let picture = ImageId { n: 1 };
    let said = "nothing found\nnot checked: contrast of text \"Hint\" #hint. A picture or something the app painted is behind, look at it with shot\n";
    assert_eq!(on_backdrop(style().image(picture).label(" "), 200.0), said);
    // The picture is around it, with a solid box between them or not
    for solid in [false, true] {
        let text = linted(|ui| {
            ui.col(style().key("page").image(picture).label(" "), |ui| {
                put_open(ui, 0.0, 0.0, 200.0, 100.0);
                ui.col(style().key("card").bg(if solid { WHITE } else { CLEAR }), |ui| {
                    put_open(ui, 0.0, 0.0, 200.0, 40.0);
                    ui.text("Hint", style().key("hint").fg(BLACK));
                    put(ui, 0.0, 0.0, 50.0, 18.0);
                });
            });
        });
        assert_eq!(text, if solid { NOTHING } else { said });
    }
}

#[test]
fn what_fades_out_behind_a_text_counts_for_contrast_as_far_as_its_there() {
    let left = |l: f32| Edges { l, ..Edges::DEFAULT };
    let right = |r: f32| Edges { r, ..Edges::DEFAULT };
    // The text goes from 10 to 60. Gone at its end, half there, and all there again.
    assert_eq!(on_backdrop(style().bg(WHITE).fade(right(50.0)), 200.0), NOTHING);
    assert_eq!(on_backdrop(style().bg(DARK).fade(left(2000.0)), 200.0), NOTHING);
    assert!(on_backdrop(style().bg(DARK).fade(left(80.0)), 200.0).contains("contrast: "));
    assert!(on_backdrop(style().bg(DARK).fade(right(50.0)), 200.0).contains("on rgb(0x101010)"));
    // The same for a mask, which is the more of it the more opaque
    let thin = linear(WHITE.alpha(0.02), WHITE.alpha(0.0), 0.25);
    assert_eq!(on_backdrop(style().bg(DARK).mask(thin), 200.0), NOTHING);
}

/// Black text from 0 to 50 on a white card over a black page.
fn on_fading(l: f32, scrolls: bool) -> String {
    linted(|ui| {
        ui.col(style().key("page").bg(BLACK), |ui| {
            put_open(ui, 0.0, 0.0, 200.0, 100.0);
            let card = style().key("card").bg(WHITE).fade(Edges { l, ..Edges::DEFAULT }).scroll_x(scrolls);
            ui.col(card, |ui| {
                put_open(ui, 0.0, 0.0, 200.0, 40.0);
                ui.text("Hint", style().key("hint").fg(BLACK).size(14.0));
                put(ui, 0.0, 0.0, 50.0, 18.0);
            });
        });
    })
}

#[test]
fn text_that_fades_out_with_its_box_is_judged_where_its_seen_best() {
    assert_eq!(on_fading(50.0, false), NOTHING);
    assert!(on_fading(500.0, false).contains("at opacity 0.1 on rgb("));
    // It can be scrolled out of there
    assert_eq!(on_fading(500.0, true), NOTHING);
}

#[test]
fn opacity_counts_for_contrast() {
    // White on black at 0.5 is 0x808080 with 5.28, at 0.4 it's 0x666666 with 3.66
    assert_eq!(linted(|ui| hint(ui, BLACK, WHITE, 14.0, 0.5)), NOTHING);
    let text = linted(|ui| hint(ui, BLACK, WHITE, 14.0, 0.4));
    assert!(text.contains("3.66 of 4.5: rgb(0xffffff) at opacity 0.4 on rgb(0x000000)"), "{text}");
}

#[test]
fn one_faint_part_of_a_rich_text_is_enough() {
    let text = linted(|ui| {
        ui.col(style().key("card").bg(WHITE), |ui| {
            put_open(ui, 0.0, 0.0, 200.0, 40.0);
            ui.rich(style().key("r").fg(BLACK), |p| {
                p.text("12:40 ", span().fg(rgb(0x777777)));
                p.text("hello", span());
            });
            put(ui, 0.0, 0.0, 100.0, 18.0);
        });
    });
    let expected = "contrast: text \"12:40 hello\" #r\n  4.48 of 4.5: rgb(0x777777) on rgb(0xffffff)\n";
    assert!(text.starts_with(expected), "{text}");
}

#[test]
fn neighbors_that_overlap_are_found_in_a_stack_they_may() {
    let two = |flow: Flow| {
        linted(|ui| {
            ui.col(style().key("bar").flow(flow), |ui| {
                put_open(ui, 0.0, 0.0, 300.0, 40.0);
                press(ui, "a", 0.0, 0.0, 100.0, 40.0);
                press(ui, "b", 90.0, 0.0, 100.0, 40.0);
            });
        })
    };
    assert_eq!(
        two(Flow::Row),
        r##"overlap: button "Go" #a
  shares 10x40 with its neighbor button "Go" #b
  fix: less fixed sizes, or ui.stack when it's meant
1 finding
"##
    );
    assert_eq!(two(Flow::Stack), NOTHING);
}

#[test]
fn buttons_from_different_places_that_cover_each_other_are_found_but_not_under_a_dialog() {
    // 80 to 100 across and 10 to 40 down
    let text = linted(|ui| {
        ui.row(style().key("x"), |ui| {
            put_open(ui, 0.0, 0.0, 100.0, 40.0);
            press(ui, "a", 0.0, 0.0, 100.0, 40.0);
        });
        ui.row(style().key("y"), |ui| {
            put_open(ui, 100.0, 0.0, 100.0, 60.0);
            press(ui, "b", 80.0, 10.0, 100.0, 40.0);
        });
    });
    let expected = "overlap: button \"Go\" #a\n  button \"Go\" #b covers 20x30 of it, so presses there miss\n";
    assert!(text.contains(expected), "{text}");
    let text = linted(|ui| {
        press(ui, "a", 0.0, 0.0, 100.0, 40.0);
        ui.col(style().key("dlg").role(Role::Dialog).label("D").place(Place::Center), |ui| {
            put_open(ui, 0.0, 0.0, 200.0, 200.0);
            press(ui, "b", 10.0, 10.0, 100.0, 40.0);
        });
    });
    assert_eq!(text, NOTHING);
}

#[test]
fn small_targets_are_not_close_to_whats_behind_them_and_24_apart_is_enough() {
    let text = linted(|ui| {
        press(ui, "a", 0.0, 0.0, 100.0, 20.0);
        press(ui, "b", 0.0, 24.0, 100.0, 20.0);
        ui.col(style().key("sheet").place(Place::Window), |ui| {
            put_open(ui, 0.0, 0.0, 100.0, 60.0);
            press(ui, "c", 0.0, 12.0, 100.0, 20.0);
        });
    });
    assert_eq!(text, NOTHING);
}

#[test]
fn small_targets_are_found_when_theyre_close_to_others() {
    let beside = |x: f32| {
        linted(|ui| {
            press(ui, "a", 0.0, 0.0, 16.0, 16.0);
            press(ui, "b", x, 0.0, 40.0, 30.0);
        })
    };
    // The middle is at 8,8: 10 away from 18, 12 away from 20
    assert_eq!(
        beside(18.0),
        r##"target-size: button "Go" #a
  is 16x16 and close to button "Go" #b
  fix: min_w(24.0).min_h(24.0) on it, or more gap
1 finding
"##
    );
    assert_eq!(beside(20.0), NOTHING);
}

#[test]
fn names_and_roles_are_asked_for() {
    let text = linted(|ui| ui.row(style().key("x").pressable(true), |ui| put_open(ui, 0.0, 0.0, 40.0, 40.0)));
    assert_eq!(
        text,
        r##"no-name: box #x
  nothing says what it is
  fix: label("..") on it
no-role: box #x
  can be pressed but has no role
  fix: role(Role::Button), or what it is
2 findings
"##
    );
}

#[test]
fn pictures_need_a_description() {
    let text = linted(|ui| {
        ui.block(style().key("logo").image(ImageId { n: 1 }));
        put(ui, 0.0, 0.0, 40.0, 40.0);
        ui.block(style().key("face").image(ImageId { n: 1 }).label("Ann"));
        put(ui, 50.0, 0.0, 40.0, 40.0);
    });
    assert!(text.starts_with("no-alt: image #logo\n") && text.ends_with("1 finding\n"), "{text}");
}

#[test]
fn the_same_key_twice_is_found_but_not_in_ui_each() {
    let text = linted(|ui| [0.0, 100.0, 200.0].into_iter().for_each(|x| press(ui, "a", x, 0.0, 40.0, 40.0)));
    let expected = "duplicate-key: button \"Go\" #a and 1 more\n  the key 'a' is there twice in the same parent";
    assert!(text.starts_with(expected), "{text}");
    let text = linted(|ui| {
        for x in [0.0, 100.0] {
            ui.row(style().label("Go").role(Role::Button).pressable(true), |ui| put_open(ui, x, 0.0, 40.0, 40.0));
        }
    });
    assert!(text.contains("the label 'Go', which is its key, is there twice"), "{text}");
    let text = linted(|ui| {
        for i in 0..3 {
            ui.each(i, |ui| press(ui, "a", i as f32 * 100.0, 0.0, 40.0, 40.0));
        }
    });
    assert_eq!(text, NOTHING);
}

#[test]
fn what_nobody_can_get_to_is_found() {
    let text = linted(|ui| {
        ui.stack(style().key("all"), |ui| {
            put_open(ui, 0.0, 0.0, 400.0, 300.0);
            press(ui, "flat", 0.0, 0.0, 40.0, 0.0);
            press(ui, "out", 500.0, 0.0, 40.0, 40.0);
            let k = ui.nodes.last().unwrap().kept;
            ui.kept[k as usize].visible = Rect::DEFAULT;
        });
    });
    assert!(text.contains("unreachable: button \"Go\" #flat\n  is 40x0, so nobody can press it\n"), "{text}");
    assert!(text.contains("unreachable: button \"Go\" #out\n  is at 500,0, outside of what can be seen\n"), "{text}");
}

/// How many items of an unkeyed list moved to a neighbor's place.
fn moved_items(old: &[&str], new: &[&str], keyed: bool) -> usize {
    let mut ui = small_window();
    let mut was = Lists::default();
    for texts in [old, new] {
        was = lists_of(&ui);
        hand_made(&mut ui, |ui| {
            for text in texts {
                let row = |ui: &mut Ui| ui.row(style(), |ui| ui.text(text, style()));
                if keyed { ui.each(text.len() as u64, row) } else { row(ui) }
            }
        });
    }
    was.moved(&lists_of(&ui)).iter().map(|(_, count)| count).sum()
}

#[test]
fn a_list_that_shifts_without_keys_is_found_one_that_grows_or_changes_isnt() {
    assert_eq!(moved_items(&["a", "b", "c"], &["new", "a", "b", "c"], false), 2);
    assert_eq!(moved_items(&["a", "b", "c"], &["a", "c"], false), 1);
    assert_eq!(moved_items(&["a", "b"], &["a", "b", "c"], false), 0);
    assert_eq!(moved_items(&["1 left"], &["2 left"], false), 0);
    assert_eq!(moved_items(&["a", "bb", "ccc"], &["a", "ccc"], true), 0);
}

#[test]
fn a_view_that_changes_by_itself_is_found_and_one_rule_can_be_asked_for() {
    let mut app = Pretend { dirty: true, ..Pretend::default() };
    let mut ui = small_window();
    let mut d = Drive::new();
    let text = app.says(&mut d, &mut ui, "lint");
    let expected = "impure-view: the view\n  is different when it's declared twice without input: ~ e9wj text \"";
    assert!(text.contains(expected), "{text}");
    assert_eq!(app.says(&mut d, &mut ui, "lint --rule contrast"), NOTHING);
    let text = app.says(&mut d, &mut ui, "lint --rule nope");
    assert!(text.starts_with("refused: there's no rule nope. They are overflow, text-clipped,"), "{text}");
}

fn finding(rule: &'static str, id: u64, who: &str, what: &str) -> Finding {
    Finding { rule, id, who: who.into(), what: what.into(), fix: "f".into() }
}

#[test]
fn a_finding_in_many_windows_is_one_whatever_its_numbers() {
    let f = finding("overflow", 1, "a", "sticks out 36 to the side of e1b box #b2, 346 wide");
    assert!(f.is_like(&finding("overflow", 1, "a", "sticks out 4 to the side of e1b box #b2, 314 wide")));
    assert!(!f.is_like(&finding("overflow", 1, "a", "sticks out 36 to the side of e1b box #b3, 346 wide")));
}

#[test]
fn very_many_findings_are_cut() {
    let found: Vec<_> = (0..25).map(|i| finding("overlap", i, &format!("n{i}"), &format!("w{i}"))).collect();
    let text = findings_text(&found, None);
    assert!(text.contains("n19\n") && !text.contains("n20\n"));
    assert!(text.ends_with("… 5 more kinds, --rule <name> shows those of one rule\n25 findings\n"));
}

#[test]
fn a_matrix_says_where_something_is_wrong_and_puts_the_window_back() {
    let mut app = Pretend::default();
    let mut ui = small_window();
    let mut d = Drive::new();
    app.says(&mut d, &mut ui, "resize 200 300");
    let text = app.says(&mut d, &mut ui, "lint --matrix --rule overflow");
    assert!(ui.size == vec2(200.0, 300.0) && ui.scale == 1.0 && ui.dark);
    // The bar goes from 20 to 320, the name and the list from 20 to 220
    assert_eq!(
        text,
        r##"overflow: e7rm box #bar
  sticks out 120 to the side of es2m window #window, 300 wide from 20 in 200 (only 200 to 300 wide)
  fix: w(Len::Fill) or max_w(..) on it, or scroll_x(true) on what's around
overflow: e0q8 textfield "Name" #name and 1 more
  sticks out 20 to the side of es2m window #window, 200 wide from 20 in 200 (only 200 wide)
  fix: w(Len::Fill) or max_w(..) on it, or scroll_x(true) on what's around
3 findings
in 8 windows: 2 widths (200, 320), 2 scales, dark and light
and every 20 between them, at scale 1 and dark
"##
    );
}

#[test]
fn a_matrix_says_when_the_app_only_has_one_theme_to_look_at() {
    let mut app = Pretend { always_dark: true, ..Pretend::default() };
    let mut ui = small_window();
    let mut d = Drive::new();
    let text = app.says(&mut d, &mut ui, "lint --matrix --rule contrast");
    let expected = "all of them dark\nand every 20 between them, at scale 1 and dark\nnot checked: light. The app chooses its theme itself";
    assert!(text.contains(expected), "{text}");
    app.always_dark = false;
    let text = app.says(&mut d, &mut ui, "lint --matrix --rule contrast");
    assert!(text.contains("2 scales, dark and light\n"), "{text}");
}

#[test]
fn asked_for_contrast_alone_the_lint_lists_every_text_it_couldnt_judge() {
    let found: Vec<_> = (0..5).map(|i| finding(UNJUDGED, i + 1, &format!("text {i}"), "")).collect();
    let all = findings_text(&found, None);
    assert!(all.contains("contrast of text 0, text 1, text 2, 2 more (--rule contrast lists them)."), "{all}");
    let alone = findings_text(&found, Some("contrast"));
    assert!(alone.contains("contrast of 5 texts. A picture") && alone.ends_with("\n  text 3\n  text 4\n"), "{alone}");
    assert_eq!(findings_text(&found, Some("overflow")), NOTHING);
}

#[test]
fn a_matrix_finds_whats_wrong_only_between_its_widths() {
    let mut app = Pretend { breaks: vec2(230.0, 290.0), ..Pretend::default() };
    let mut ui = small_window();
    let mut d = Drive::new();
    app.says(&mut d, &mut ui, "resize 200 300");
    let text = app.says(&mut d, &mut ui, "lint --matrix --rule no-alt");
    assert!(text.contains("(only 240 to 280 wide)"), "{text}");
    let end =
        "in 8 windows: 2 widths (200, 320), 2 scales, dark and light\nand every 20 between them, at scale 1 and dark\n";
    assert!(text.ends_with(end), "{text}");
}

/// Has every font but "Intre"
struct FewFonts;

impl Fonts for FewFonts {
    fn shape(&self, text: &str, spec: &TextSpec, out: &mut Shaped) {
        out.glyphs.extend((0..text.len()).map(|i| Glyph::new(65, 8.0, i as u32)));
        let len = text.len() as u32;
        out.runs.push(TextRun::new(0, 0, len, 0, len, 10.0, 3.0, 1.0));
        out.missing = spec.font == "Intre";
    }

    fn raster(&self, font: u32, glyph: u32, px: f32, sub: u32, out: &mut GlyphImage) {
        MonoFonts.raster(font, glyph, px, sub, out);
    }

    fn add(&self, _file: &[u8]) -> Vec<String> {
        vec![]
    }
}

#[test]
fn a_font_nobody_has_is_found_once_for_all_text_in_it() {
    let mut ui = Ui::new(Rc::new(FewFonts));
    let text = Drive::new().tell(&mut ui, "lint", |ui| {
        ui.col(style().font("Intre"), |ui| {
            ui.text("One", style());
            ui.text("Two", style());
            ui.text("Three", style().font("Inter"));
            ui.rich(style().font("Inter"), |p| p.text("Four", span().font("Intre")));
        });
    });
    let expected = " and 1 more\n  nobody has the font 'Intre', so it's in the system's\n";
    assert!(text.contains("no-font: ") && text.contains(expected), "{text}");
    assert!(text.contains("nobody has one of the fonts 'Inter' and 'Intre'"), "{text}");
}
