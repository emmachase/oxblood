//! With [`MonoFonts`] at size 10, so every character is 6 wide and a line is 12 high.

use std::rc::Rc;

use crate::{test_support::*, *};

fn kept<'a>(ui: &'a Ui, key: &str) -> &'a Kept {
    &ui.kept[ui.nodes[test_node(ui, key)].kept as usize]
}

fn kept_mut<'a>(ui: &'a mut Ui, key: &str) -> &'a mut Kept {
    let k = ui.nodes[test_node(ui, key)].kept;
    &mut ui.kept[k as usize]
}

#[test]
fn a_column_stretches_its_children_and_stacks_them_with_gaps() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.col(style().key("c").w(100.0).pad(5.0).pad_l(10.0).gap(4.0), |ui| {
            ui.text("ab", style().key("a"));
            ui.block(style().key("b").w(20.0).h(30.0).self_align(Align::End));
            ui.block(style().key("m").w(20.0).h(1.0).self_align(Align::Center));
        });
    });
    // 5 + 12 + 4 + 30 + 4 + 1 + 5
    assert!(is_near(test_rect(&ui, "c"), 0.0, 0.0, 100.0, 61.0));
    assert!(is_near(test_rect(&ui, "a"), 10.0, 5.0, 85.0, 12.0));
    assert!(is_near(test_rect(&ui, "b"), 75.0, 21.0, 20.0, 30.0));
    assert!(is_near(test_rect(&ui, "m"), 42.5, 55.0, 20.0, 1.0));
}

#[test]
fn whats_in_a_row_is_as_wide_as_its_text_when_the_row_isnt_stretched() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().key("r").self_align(Align::Start).gap(8.0).pad(2.0), |ui| {
            ui.text("abc", style().key("a"));
            ui.text("de", style().key("b").size(20.0));
        });
    });
    // 2 + 18 + 8 + 24 + 2, and 24 high because of the larger text
    assert!(is_near(test_rect(&ui, "r"), 0.0, 0.0, 54.0, 28.0));
    assert!(is_near(test_rect(&ui, "a"), 2.0, 2.0, 18.0, 24.0));
    assert!(is_near(test_rect(&ui, "b"), 28.0, 2.0, 24.0, 24.0));
}

#[test]
fn shares_split_whats_left_and_limits_give_theirs_to_the_others() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().w(300.0).gap(10.0), |ui| {
            ui.block(style().key("a").w(40.0));
            ui.block(style().key("b").w(Len::Fill));
            ui.block(style().key("c").w(Len::Share(2.0)));
        });
        // 300: d stops at 30, e wants at least 150, f gets the rest
        ui.row(style().w(300.0), |ui| {
            ui.block(style().key("d").w(Len::Fill).max_w(30.0));
            ui.block(style().key("e").w(Len::Fill).min_w(150.0));
            ui.block(style().key("f").w(Len::Fill));
        });
    });
    assert!(is_near(test_rect(&ui, "b"), 50.0, 0.0, 80.0, 0.0));
    assert!(is_near(test_rect(&ui, "c"), 140.0, 0.0, 160.0, 0.0));
    assert!(test_rect(&ui, "d").w == 30.0 && test_rect(&ui, "e").w == 150.0);
    assert!(is_near(test_rect(&ui, "f"), 180.0, 0.0, 120.0, 0.0));
}

#[test]
fn nested_rows_grow_and_shrink_within_their_limits() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().w(200.0).h(50.0), |ui| {
            ui.row(style().key("side").w(Len::Fill).min_w(120.0), |ui| {
                ui.block(style().key("s1").w(Len::Fill).max_w(20.0));
                ui.block(style().key("s2").w(Len::Fill));
            });
            ui.row(style().key("main").w(Len::Fill), |ui| {
                ui.text("aaaa bbbb", style().key("t"));
                ui.block(style().key("fixed").w(30.0));
            });
        });
    });
    assert!(is_near(test_rect(&ui, "side"), 0.0, 0.0, 120.0, 50.0));
    assert!(is_near(test_rect(&ui, "s1"), 0.0, 0.0, 20.0, 50.0));
    assert!(is_near(test_rect(&ui, "s2"), 20.0, 0.0, 100.0, 50.0));
    // 80 are left: the text gives 4 of its 54, the fixed one nothing
    assert!(is_near(test_rect(&ui, "main"), 120.0, 0.0, 80.0, 50.0));
    assert!(is_near(test_rect(&ui, "t"), 0.0, 0.0, 50.0, 50.0));
    assert!(is_near(test_rect(&ui, "fixed"), 50.0, 0.0, 30.0, 50.0));
}

#[test]
fn texts_shrink_to_their_longest_word_and_no_further() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().w(60.0), |ui| {
            ui.text("aaaa bbbbbb cc", style().key("a"));
            ui.text("dddddd", style().key("b"));
        });
    });
    // 36 + 36 is more than 60, so it sticks out
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 36.0, 36.0));
    assert!(is_near(test_rect(&ui, "b"), 36.0, 0.0, 36.0, 36.0));
}

#[test]
fn a_text_that_wraps_pushes_down_whats_below() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    for w in [120.0, 60.0, 120.0] {
        test_layout(&mut ui, |ui| {
            ui.col(style().w(w).gap(3.0), |ui| {
                ui.row(style().key("card").pad(6.0), |ui| {
                    ui.text("aaaa bbbb cccc", style().key("t"));
                });
                ui.text("next", style().key("n"));
            });
        });
        // 14 characters are 84 wide, 108 fit, and 48 only one word
        let lines: f32 = if w == 120.0 { 1.0 } else { 3.0 };
        assert!(is_near(test_rect(&ui, "card"), 0.0, 0.0, w, 12.0 * lines + 12.0));
        assert!(is_near(test_rect(&ui, "n"), 0.0, 12.0 * lines + 15.0, w, 12.0));
    }
}

#[test]
fn justify_spreads_whats_left() {
    let mut xs: Vec<f32> = Vec::new();
    for j in [Justify::Start, Justify::Center, Justify::End, Justify::Between, Justify::Around, Justify::Evenly] {
        let mut ui = Ui::new(Rc::new(MonoFonts));
        test_layout(&mut ui, |ui| {
            ui.row(style().w(100.0).justify(j), |ui| {
                ui.block(style().key("a").w(20.0));
                ui.block(style().key("b").w(20.0));
            });
        });
        xs.push(test_rect(&ui, "a").x);
        xs.push(test_rect(&ui, "b").x);
    }
    assert!(xs == [0.0, 20.0, 30.0, 50.0, 60.0, 80.0, 0.0, 80.0, 15.0, 65.0, 20.0, 60.0]);
}

#[test]
fn a_wrapping_row_starts_a_new_line_when_its_full() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().key("r").w(100.0).wrap(true).gap(10.0).gap_cross(5.0), |ui| {
            ui.block(style().key("a").w(45.0).h(10.0));
            ui.block(style().key("b").w(45.0).h(20.0));
            ui.block(style().key("c").w(45.0).h(10.0).self_align(Align::End));
            ui.block(style().key("d").w(Len::Fill));
            ui.block(style().key("e").w(80.0).h(7.0));
        });
    });
    assert!(is_near(test_rect(&ui, "b"), 55.0, 0.0, 45.0, 20.0));
    assert!(is_near(test_rect(&ui, "c"), 0.0, 25.0, 45.0, 10.0));
    assert!(is_near(test_rect(&ui, "d"), 55.0, 25.0, 45.0, 10.0));
    assert!(is_near(test_rect(&ui, "e"), 0.0, 40.0, 80.0, 7.0));
    assert!(test_rect(&ui, "r").h == 47.0);
}

#[test]
fn a_stack_puts_things_on_top_of_each_other() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.stack(style().key("s").self_align(Align::Start).align(Align::Center).justify(Justify::End), |ui| {
            ui.block(style().key("a").w(50.0).h(40.0));
            ui.text("ab", style().key("b"));
            ui.block(style().key("c").w(Len::Fill).h(Len::Fill));
        });
    });
    assert!(is_near(test_rect(&ui, "s"), 0.0, 0.0, 50.0, 40.0));
    assert!(is_near(test_rect(&ui, "b"), 19.0, 28.0, 12.0, 12.0));
    assert!(is_near(test_rect(&ui, "c"), 0.0, 0.0, 50.0, 40.0));
}

#[test]
fn a_grid_has_equal_columns_and_rows_as_high_as_their_highest_cell() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().key("g").w(110.0).cols(3).gap(10.0).gap_cross(4.0), |ui| {
            ui.block(style().key("a").h(10.0));
            ui.text("aa bb cc", style().key("b"));
            ui.block(style().h(5.0));
            ui.block(style().key("d").h(8.0));
        });
        // 4 of at least 40 and 10 between don't fit in 180, 3 do
        ui.grid(style().key("h").w(180.0).col_min(40.0).gap(10.0), |ui| {
            for i in 0..4 {
                ui.block(style().key(format!("h{i}")).h(10.0));
            }
        });
    });
    // Columns of 30, so the text takes 2 lines of "aa bb" and "cc"
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 30.0, 10.0));
    assert!(is_near(test_rect(&ui, "b"), 40.0, 0.0, 30.0, 24.0));
    assert!(is_near(test_rect(&ui, "d"), 0.0, 28.0, 30.0, 8.0));
    assert!(test_rect(&ui, "g").h == 36.0);
    assert!(is_near(test_rect(&ui, "h2"), 126.667, 0.0, 53.333, 10.0));
    assert!(is_near(test_rect(&ui, "h3"), 0.0, 20.0, 53.333, 10.0));
}

#[test]
fn rows_of_a_grid_that_fill_share_its_height() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().w(100.0).h(100.0).cols(1).gap(10.0), |ui| {
            ui.block(style().h(20.0));
            ui.block(style().key("b").h(Len::Fill));
            ui.block(style().key("c").h(Len::Fill));
        });
    });
    assert!(is_near(test_rect(&ui, "b"), 0.0, 30.0, 100.0, 30.0));
    assert!(is_near(test_rect(&ui, "c"), 0.0, 70.0, 100.0, 30.0));
}

#[test]
fn aspect_makes_the_height_or_the_width_when_only_the_height_is_known() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.block(style().key("a").w(Len::Part(0.5)).aspect(2.0));
        ui.row(style(), |ui| {
            ui.block(style().key("b").h(30.0).aspect(1.5));
            ui.block(style().key("c").w(Len::Fill).aspect(5.0).max_h(50.0));
        });
    });
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 200.0, 100.0));
    assert!(is_near(test_rect(&ui, "b"), 0.0, 0.0, 45.0, 30.0));
    assert!(is_near(test_rect(&ui, "c"), 45.0, 0.0, 355.0, 50.0));
}

#[test]
fn a_scroll_area_has_no_limit_inside_and_keeps_its_scroll_in_range() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    for i in 0..2 {
        test_layout(&mut ui, |ui| {
            ui.col(style().h(Len::Fill), |ui| {
                ui.block(style().h(50.0));
                ui.col(style().key("s").scroll_y(true).pad(10.0).gap(5.0), |ui| {
                    ui.block(style().h(200.0));
                    ui.block(style().key("b").h(if i == 0 { 200.0 } else { 100.0 }));
                });
                ui.block(style().key("foot").h(20.0));
            });
        });
        let n = test_node(&ui, "s");
        let k = ui.nodes[n].kept as usize;
        assert!(is_near(ui.nodes[n].rect, 0.0, 50.0, 400.0, 230.0));
        assert!(test_rect(&ui, "foot").y == 280.0);
        assert!(test_rect(&ui, "b").y == 215.0);
        if i == 0 {
            assert!(ui.nodes[n].content.y == 425.0 && ui.kept[k].scroll_max.y == 195.0);
            ui.kept[k].scroll.y = 180.0;
            ui.kept[k].scroll_to.y = 190.0;
        } else {
            assert!(ui.kept[k].scroll_max.y == 95.0 && ui.kept[k].scroll.y == 95.0 && ui.kept[k].scroll_to.y == 95.0);
        }
    }
}

#[test]
fn a_row_that_scrolls_sideways_doesnt_shrink_whats_in_it() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().key("s").w(100.0).scroll_x(true), |ui| {
            ui.text("aaaa bbbb cccc", style().key("a"));
            ui.block(style().key("b").w(60.0));
        });
    });
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 84.0, 12.0));
    assert!(ui.nodes[test_node(&ui, "s")].content.x == 144.0);
    assert!(kept(&ui, "s").scroll_max.x == 44.0);
}

#[test]
fn absolute_nodes_go_to_the_sides_that_are_set_and_leave_the_flow() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.col(style().key("p").w(100.0).h(80.0).pad(9.0), |ui| {
            ui.block(style().key("a").place(Place::Absolute).right(-4.0).top(-4.0).w(10.0).h(10.0));
            ui.block(style().key("b").place(Place::Absolute).left(5.0).right(15.0).top(10.0).bottom(20.0));
            ui.block(style().key("c").place(Place::Absolute).w(Len::Fill).h(Len::Part(0.5)).bottom(0.0));
            ui.text("ab", style().key("d"));
        });
    });
    assert!(is_near(test_rect(&ui, "a"), 94.0, -4.0, 10.0, 10.0));
    assert!(is_near(test_rect(&ui, "b"), 5.0, 10.0, 80.0, 50.0));
    assert!(is_near(test_rect(&ui, "c"), 0.0, 40.0, 100.0, 40.0));
    assert!(is_near(test_rect(&ui, "d"), 9.0, 9.0, 82.0, 12.0));
}

#[test]
fn a_picture_between_all_four_sides_is_as_big_as_they_say_and_keeps_its_proportions_where_one_is_open() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let image = ui.images.add(80, 50, vec![0; 16000], Keeping::DEFAULT);
    test_layout(&mut ui, |ui| {
        ui.col(style().key("p").w(100.0).h(130.0), |ui| {
            ui.block(style().key("all").place(Place::Absolute).image(image).left(0.0).right(0.0).top(0.0).bottom(0.0));
            ui.block(style().key("wide").place(Place::Absolute).image(image).left(0.0).right(20.0).top(0.0));
            ui.block(style().key("tall").place(Place::Absolute).image(image).left(5.0).top(10.0).bottom(95.0));
            ui.block(style().key("bar").place(Place::Absolute).image(image).left(0.0).right(0.0).h(10.0));
            ui.block(
                style()
                    .key("own")
                    .place(Place::Absolute)
                    .image(image)
                    .aspect(2.0)
                    .left(0.0)
                    .right(0.0)
                    .top(0.0)
                    .bottom(0.0),
            );
            ui.block(style().key("box").place(Place::Absolute).aspect(2.0).left(0.0).top(0.0).bottom(100.0));
        });
    });
    assert!(is_near(test_rect(&ui, "all"), 0.0, 0.0, 100.0, 130.0));
    assert!(is_near(test_rect(&ui, "wide"), 0.0, 0.0, 80.0, 50.0));
    assert!(is_near(test_rect(&ui, "tall"), 5.0, 10.0, 40.0, 25.0));
    assert!(is_near(test_rect(&ui, "bar"), 0.0, 0.0, 100.0, 10.0));
    assert!(is_near(test_rect(&ui, "own"), 0.0, 0.0, 100.0, 50.0));
    assert!(is_near(test_rect(&ui, "box"), 0.0, 0.0, 60.0, 30.0));
}

/// An anchor 20 high at `y` with a menu below it, and where the menu is in the window.
fn test_menu(ui: &mut Ui, y: f32, h: f32, scroll: f32) -> Rect {
    test_layout(ui, |ui| {
        ui.col(style().key("s").h(Len::Fill).scroll_y(true), |ui| {
            ui.block(style().h(y));
            ui.row(style().key("a").h(20.0).pad_l(30.0), |ui| {
                ui.col(style().key("m").place(Place::Below).offset(4.0).scroll_y(true), |ui| {
                    ui.block(style().w(50.0).h(h));
                });
            });
            ui.block(style().h(900.0));
        });
    });
    let k = kept_mut(ui, "s");
    if scroll > 0.0 && k.scroll.y != scroll {
        k.scroll.y = scroll;
        return test_menu(ui, y, h, scroll);
    }
    test_rect(ui, "m").offset(vec2(0.0, test_rect(ui, "a").y - scroll))
}

#[test]
fn a_menu_flips_when_theres_no_room_stays_there_while_it_fits_and_gets_lower_when_it_fits_nowhere() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    // The window ends at 292
    assert!(is_near(test_menu(&mut ui, 100.0, 60.0, 0.0), 8.0, 124.0, 50.0, 60.0));
    assert!(is_near(test_menu(&mut ui, 220.0, 60.0, 0.0), 8.0, 156.0, 50.0, 60.0));
    // It would fit below again, but it doesn't jump
    assert!(is_near(test_menu(&mut ui, 200.0, 60.0, 0.0), 8.0, 136.0, 50.0, 60.0));
    // Above is too little now
    assert!(is_near(test_menu(&mut ui, 60.0, 60.0, 0.0), 8.0, 84.0, 50.0, 60.0));
    // 292 - 84 is all there is
    assert!(is_near(test_menu(&mut ui, 60.0, 500.0, 0.0), 8.0, 84.0, 50.0, 208.0));
    assert!(kept(&ui, "m").scroll_max.y == 292.0);
    // The same place in the window, but scrolled there
    assert!(is_near(test_menu(&mut ui, 360.0, 500.0, 300.0), 8.0, 84.0, 50.0, 208.0));
}

#[test]
fn floating_nodes_line_up_with_their_anchor_and_stay_in_the_window() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().h(20.0), |ui| {
            ui.block(style().w(300.0));
            let mut anchor = 0;
            ui.row(style().key("a").w(40.0), |ui| {
                anchor = ui.id();
            });
            ui.col(style().place(Place::Center).key("dialog").w(100.0).h(50.0), |ui| {
                ui.block(style().key("end").place(Place::Below).anchor(anchor).self_align(Align::End).w(60.0).h(10.0));
                ui.block(style().key("wide").place(Place::Below).anchor(anchor).self_align(Align::Stretch).h(10.0));
                ui.block(style().key("shift").place(Place::Below).anchor(anchor).w(200.0).h(10.0));
                ui.block(style().key("left").place(Place::LeftOf).anchor(anchor).offset(5.0).w(60.0).h(10.0));
                ui.block(style().key("right").place(Place::RightOf).anchor(anchor).w(80.0).h(10.0));
            });
        });
    });
    assert!(is_near(test_rect(&ui, "dialog"), 150.0, 125.0, 100.0, 50.0));
    let at = vec2(150.0, 125.0);
    assert!(is_near(test_rect(&ui, "end").offset(at), 280.0, 20.0, 60.0, 10.0));
    assert!(is_near(test_rect(&ui, "wide").offset(at), 300.0, 20.0, 40.0, 10.0));
    assert!(is_near(test_rect(&ui, "shift").offset(at), 192.0, 20.0, 200.0, 10.0));
    // 8 from the top, as the anchor is closer than that
    assert!(is_near(test_rect(&ui, "left").offset(at), 235.0, 8.0, 60.0, 10.0));
    assert!(is_near(test_rect(&ui, "right").offset(at), 220.0, 8.0, 80.0, 10.0));
}

#[test]
fn text_styles_come_from_above_then_from_the_theme() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.col(style().size(20.0).weight(Weight::Bold).fg(WHITE), |ui| {
            ui.col(style().italic(true).line_height(2.0).font("Mono"), |ui| {
                ui.text("ab", style().key("a").spacing(1.0));
            });
            ui.text("ab", style().key("b").size(5.0));
        });
    });
    let a = ui.text_look(test_node(&ui, "a") as u32);
    let b = ui.text_look(test_node(&ui, "b") as u32);
    assert!(a.size == 20.0 && a.weight == 700 && a.italic && a.fg.b == 1.0 && a.spacing == 1.0);
    assert!(b.size == 5.0 && b.weight == 700 && !b.italic && b.font_node == NIL);
    assert!(test_rect(&ui, "a").h == 40.0 && test_rect(&ui, "b").h == 6.0);
    assert!(ui.texts.paras[ui.nodes[test_node(&ui, "a")].para as usize].w == 26.0);
    assert!(ui.text_look(0).size == 10.0 && ui.text_look(0).weight == 400);
}

/// A list of `rows` rows with a few texts each, one that changes, and some layout around them.
fn test_app(ui: &mut Ui, rows: u64, count: u64) {
    ui.row(style().h(Len::Fill), |ui| {
        ui.col(style().w(150.0).pad(8.0).gap(4.0), |ui| ui.text(&format!("Count: {count}"), style()));
        ui.col(style().w(Len::Fill).scroll_y(true).key("list"), |ui| {
            for i in 0..rows {
                ui.each(i, |ui| test_row(ui, i));
            }
        });
    });
}

fn test_row(ui: &mut Ui, i: u64) {
    ui.row(style().key("row").gap(8.0).pad(6.0).align(Align::Center), |ui| {
        ui.block(style().w(16.0).h(16.0));
        ui.col(style().w(Len::Fill), |ui| {
            ui.text(&format!("Row number {i}"), style().weight(Weight::Bold));
            ui.text(
                &format!("Something longer about row {i} that has to be wrapped when there isn't much room for it"),
                style(),
            );
        });
        ui.row(style().gap(4.0), |ui| ui.block(style().w(12.0).h(12.0)));
        ui.stack(style(), |ui| ui.text("Open", style()));
    });
}

#[test]
fn laying_out_again_allocates_nothing_and_texts_that_arent_used_go_away() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    for _ in 0..3 {
        test_layout(&mut ui, |ui| test_app(ui, 50, 0));
    }
    layout(&mut ui);
    let before = layout_buffers(&ui);
    layout(&mut ui);
    assert!(layout_buffers(&ui) == before);
    // "Open" 50 times is one text
    assert!(ui.texts.paras.len() == 102);
    let used = |ui: &Ui| ui.texts.paras.iter().filter(|p| !p.text.is_empty()).count() as u64;
    for i in 0..PARA_LIFE + 40 {
        test_layout(&mut ui, |ui| test_app(ui, 10, i));
    }
    // 21 of the list, and the numbers of the last while
    assert!(used(&ui) < 21 + PARA_LIFE + 40 && used(&ui) > 21);
    for _ in 0..PARA_LIFE + 40 {
        test_layout(&mut ui, |ui| test_app(ui, 10, 0));
    }
    assert!(used(&ui) == 22);
}

#[test]
fn a_node_that_plays_its_exit_keeps_its_place_and_takes_no_room() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    ui.begin(Vec::new(), 0.0);
    ui.col(style().key("gone").h(50.0), |ui| {
        ui.block(style().key("in").h(10.0));
    });
    ui.block(style().key("next").h(10.0));
    for key in ["gone", "in"] {
        let n = test_node(&ui, key);
        ui.nodes[n].rect = rect(1.0, 2.0, 3.0, 4.0);
        if key == "gone" {
            ui.kept[ui.nodes[n].kept as usize].node = NIL;
        }
    }
    layout(&mut ui);
    assert!(test_rect(&ui, "gone") == rect(1.0, 2.0, 3.0, 4.0) && test_rect(&ui, "in") == rect(1.0, 2.0, 3.0, 4.0));
    assert!(test_rect(&ui, "next").y == 0.0);
}

#[test]
fn columns_only_shrink_what_scrolls() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.col(style().h(100.0), |ui| {
            ui.col(style().key("a").pad(5.0), |ui| {
                ui.block(style().h(60.0));
            });
            ui.col(style().key("outer"), |ui| {
                ui.text("title", style());
                ui.col(style().key("list").scroll_y(true), |ui| {
                    ui.block(style().h(500.0));
                });
            });
        });
    });
    assert!(test_rect(&ui, "a").h == 70.0);
    assert!(is_near(test_rect(&ui, "outer"), 0.0, 70.0, 400.0, 30.0));
    assert!(is_near(test_rect(&ui, "list"), 0.0, 12.0, 400.0, 18.0));
}

#[test]
fn equal_shares_in_a_row_that_fits_are_all_as_wide_as_the_widest_needs() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().key("r").self_align(Align::Start).gap(2.0), |ui| {
            ui.text("a", style().key("a").w(Len::Fill));
            ui.text("bb bb", style().key("b").w(Len::Fill));
        });
    });
    assert!(is_near(test_rect(&ui, "r"), 0.0, 0.0, 62.0, 12.0));
    assert!(is_near(test_rect(&ui, "b"), 32.0, 0.0, 30.0, 12.0));
}

#[test]
fn texts_in_a_row_stand_on_the_same_line() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().key("r").align(Align::Baseline), |ui| {
            ui.text("a", style().key("a"));
            ui.text("b", style().key("b").size(20.0));
            ui.col(style().key("button").pad(6.0), |ui| {
                ui.text("c", style());
            });
            ui.block(style().key("box").w(5.0).h(5.0));
            ui.col(style().key("high").h(30.0).justify(Justify::Center), |ui| {
                ui.text("d", style());
            });
        });
        ui.row(style().key("w").w(20.0).wrap(true).align(Align::Baseline), |ui| {
            ui.block(style().w(20.0).h(10.0));
            ui.text("a", style().key("wa"));
            ui.text("b", style().size(20.0));
        });
    });
    // They stand 9, 18, 6 + 9, 5 and 9 + 9 below their tops, and the last has 12 below that
    assert!(is_near(test_rect(&ui, "a"), 0.0, 9.0, 6.0, 12.0) && test_rect(&ui, "b").y == 0.0);
    assert!(test_rect(&ui, "button").y == 3.0 && test_rect(&ui, "box").y == 13.0 && test_rect(&ui, "high").y == 0.0);
    assert!(test_rect(&ui, "r").h == 30.0);
    assert!(test_rect(&ui, "wa").y == 19.0 && test_rect(&ui, "w").h == 34.0);
}

#[test]
fn a_node_can_say_that_its_line_is_the_one_to_stand_on() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().key("r").align(Align::Baseline), |ui| {
            ui.col(style().key("two"), |ui| {
                ui.text("title", style());
                ui.col(style().pad(6.0).baseline(true), |ui| {
                    ui.text("value", style());
                });
            });
            ui.text("a", style().key("a"));
            ui.grid(style().key("g").cols(1), |ui| {
                ui.text("title", style());
                ui.text("value", style().baseline(true));
            });
            // Without a line it isn't one to stand on
            ui.col(style().key("none"), |ui| {
                ui.text("title", style());
                ui.block(style().h(20.0).baseline(true));
            });
        });
    });
    assert!(test_rect(&ui, "two").y == 0.0 && test_rect(&ui, "a").y == 18.0);
    assert!(test_rect(&ui, "g").y == 6.0 && test_rect(&ui, "none").y == 18.0);
}

/// Declares until it's painted, and says how often that was.
fn test_passes(ui: &mut Ui, mut body: impl FnMut(&mut Ui)) -> u32 {
    let mut count = 0;
    loop {
        count += 1;
        ui.begin(Vec::new(), 0.0);
        body(ui);
        if ui.finish() == Outcome::Painted {
            return count;
        }
        if count > 9 {
            return 0;
        }
    }
}

#[test]
fn the_app_declares_again_when_a_size_it_used_changes_but_not_forever() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    ui.size = vec2(400.0, 300.0);
    let mut got = Rect::DEFAULT;
    // The width first, then the height that comes from it
    for expected in [3, 1, 1] {
        let passes = test_passes(&mut ui, |ui| {
            ui.col(style().w(100.0).h(50.0).pad(7.0), |ui| {
                ui.col(style().key("a"), |ui| {
                    got = ui.laid();
                    ui.block(style().h(got.w * 0.5));
                });
            });
        });
        assert!(passes == expected);
        assert!(is_near(got, 7.0, 7.0, 86.0, 43.0));
    }
    // One that nobody asked for may change
    assert!(test_passes(&mut ui, |ui| ui.col(style().key("b").h(9.0), |_| {})) == 1);
    let passes = test_passes(&mut ui, |ui| {
        ui.col(style().key("b"), |ui| {
            let h = ui.laid().h;
            ui.block(style().h(h + 10.0));
        });
    });
    assert!(passes == 3);
}

#[test]
fn places_in_the_window_include_scrolling() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    for _ in 0..2 {
        test_layout(&mut ui, |ui| {
            ui.col(style().key("s").h(Len::Fill).scroll_y(true).pad(5.0), |ui| {
                ui.block(style().h(400.0));
                ui.col(style().key("a").pad(3.0), |ui| {
                    ui.block(style().key("b").h(10.0));
                });
            });
        });
        kept_mut(&mut ui, "s").scroll.y = 100.0;
    }
    assert!(is_near(kept(&ui, "b").laid, 8.0, 308.0, 384.0, 10.0));
    assert!(is_near(test_rect(&ui, "b"), 3.0, 3.0, 384.0, 10.0));
}

#[test]
fn whats_around_a_text_knows_that_it_was_cut() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    for w in [30.0, 90.0] {
        test_layout(&mut ui, |ui| {
            ui.col(style().key("a").w(w), |ui| {
                ui.text("aaaa bbbb", style().lines(1));
            });
            ui.col(style().key("b"), |ui| {
                ui.text("aaaa bbbb", style());
            });
        });
        assert!(kept(&ui, "a").cut == (w == 30.0));
        assert!(!kept(&ui, "b").cut);
    }
}

#[test]
fn a_scroll_area_at_its_end_stays_there_when_it_grows_and_elsewhere_stays_where_it_was() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut at: Vec<f32> = Vec::new();
    for h in [500.0, 600.0, 700.0, 350.0, 400.0] {
        test_layout(&mut ui, |ui| {
            ui.col(style().key("s").h(Len::Fill).scroll_y(true).stick_end(true), |ui| {
                ui.block(style().h(h));
            });
        });
        let k = ui.nodes[test_node(&ui, "s")].kept as usize;
        at.push(ui.kept[k].scroll.y);
        if h == 600.0 {
            ui.kept[k].scroll.y = 250.0;
            ui.kept[k].scroll_to.y = 250.0;
        }
    }
    // Moved up by hand after the second, and back at the end when it got shorter
    assert!(at == [200.0, 300.0, 250.0, 50.0, 100.0]);
}

#[test]
fn a_board_of_absolute_nodes_scrolls_and_keeps_its_place() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    for _ in 0..2 {
        test_layout(&mut ui, |ui| {
            ui.col(style().key("s").h(Len::Fill).scroll_y(true), |ui| {
                ui.block(style().place(Place::Absolute).top(100.0).h(100.0));
                ui.block(style().place(Place::Absolute).top(500.0).h(100.0));
            });
        });
        let k = ui.nodes[test_node(&ui, "s")].kept as usize;
        assert!(ui.kept[k].scroll_max.y == 300.0);
        ui.kept[k].scroll.y = 250.0;
    }
    test_layout(&mut ui, |ui| {
        ui.col(style().key("s").h(Len::Fill).scroll_y(true), |ui| {
            ui.block(style().place(Place::Absolute).top(100.0).h(100.0));
            ui.block(style().place(Place::Absolute).top(500.0).h(100.0));
        });
    });
    assert!(kept(&ui, "s").scroll.y == 250.0);
}

#[test]
fn nodes_at_the_sides_of_the_window_dont_care_where_theyre_declared() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    for _ in 0..2 {
        test_layout(&mut ui, |ui| {
            ui.col(style().key("s").h(Len::Fill).scroll_y(true).pad(20.0), |ui| {
                ui.block(style().h(900.0));
                ui.col(style().key("in"), |ui| {
                    ui.text("toast", style().key("toast").place(Place::Window).right(10.0).bottom(20.0));
                    ui.block(style().key("bar").place(Place::Window).left(0.0).right(0.0).bottom(0.0).h(30.0));
                    ui.block(
                        style().key("top").place(Place::Window).top(5.0).self_align(Align::Center).w(100.0).h(10.0),
                    );
                });
            });
        });
        kept_mut(&mut ui, "s").scroll.y = 300.0;
    }
    assert!(is_near(kept(&ui, "toast").laid, 360.0, 268.0, 30.0, 12.0));
    assert!(is_near(kept(&ui, "bar").laid, 0.0, 270.0, 400.0, 30.0));
    assert!(is_near(kept(&ui, "top").laid, 150.0, 5.0, 100.0, 10.0));
}

#[test]
fn pictures_have_their_own_size_and_keep_their_proportions() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let id = ui.images.add(60, 30, vec![0; 60 * 30 * 4], Keeping::DEFAULT);
    test_layout(&mut ui, |ui| {
        ui.block(style().key("a").image(id));
        ui.block(style().key("b").image(id).w(20.0));
        ui.row(style(), |ui| {
            ui.block(style().key("c").image(id).h(20.0));
        });
        ui.block(style().key("d").image(id).w(20.0).h(20.0));
        ui.col(style().w(40.0), |ui| {
            ui.block(style().key("e").image(id));
        });
        ui.block(style().key("f").image(id).max_h(15.0));
        ui.col(style().key("g").image(id), |ui| {
            ui.text("over it", style());
        });
        ui.row(style().w(70.0), |ui| {
            ui.block(style().key("h").image(id));
            ui.text("a b c", style().key("t"));
        });
    });
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 60.0, 30.0) && is_near(test_rect(&ui, "b"), 0.0, 30.0, 20.0, 10.0));
    assert!(test_rect(&ui, "c").w == 40.0 && test_rect(&ui, "d").h == 20.0);
    assert!(is_near(test_rect(&ui, "e"), 0.0, 0.0, 40.0, 20.0) && is_near(test_rect(&ui, "f"), 0.0, 100.0, 30.0, 15.0));
    assert!(is_near(test_rect(&ui, "g"), 0.0, 115.0, 400.0, 12.0));
    assert!(test_rect(&ui, "h").w == 60.0 && test_rect(&ui, "t").w == 10.0);
}
