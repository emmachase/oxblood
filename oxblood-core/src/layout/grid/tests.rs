//! With [`MonoFonts`] at size 10, so every character is 6 wide and a line is 12 high.

use std::rc::Rc;

use crate::{test_support::*, *};

#[test]
fn a_fit_column_is_as_wide_as_its_widest_cell_in_any_row_and_fill_gets_the_rest() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().key("g").w(200.0).columns(vec![Len::Fit, Len::Fill, Len::Px(40.0)]).gap(8.0), |ui| {
            ui.text("ab", style().key("a"));
            ui.text("aaaaaaaaaaaaa bbbbb", style().key("b"));
            ui.block(style().key("c").h(5.0));
            ui.text("abcd", style().key("d"));
            ui.block(style().key("e").w(10.0).h(5.0).self_align(Align::End));
            ui.block(style().key("f").w(Len::Part(0.5)).h(5.0));
        });
        ui.grid(style().key("h").w(200.0).columns(vec![Len::Part(0.25), Len::Share(1.0), Len::Share(3.0)]), |ui| {
            for i in 0..3 {
                ui.block(style().key(format!("h{i}")).h(5.0));
            }
        });
    });
    // 24 + 8 + 120 + 8 + 40, and 19 characters are 114
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 24.0, 12.0));
    assert!(is_near(test_rect(&ui, "b"), 32.0, 0.0, 120.0, 12.0));
    assert!(is_near(test_rect(&ui, "c"), 160.0, 0.0, 40.0, 5.0));
    assert!(is_near(test_rect(&ui, "d"), 0.0, 20.0, 24.0, 12.0));
    assert!(is_near(test_rect(&ui, "e"), 142.0, 27.0, 10.0, 5.0));
    assert!(is_near(test_rect(&ui, "f"), 160.0, 20.0, 20.0, 5.0));
    assert!(test_rect(&ui, "g").h == 32.0);
    // 50 of 200, then 150 as 1 to 3
    assert!(is_near(test_rect(&ui, "h1"), 50.0, 0.0, 37.5, 5.0));
    assert!(is_near(test_rect(&ui, "h2"), 87.5, 0.0, 112.5, 5.0));
}

#[test]
fn a_grid_that_isnt_stretched_is_as_wide_as_its_columns_want() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(
            style()
                .key("g")
                .self_align(Align::Start)
                .columns(vec![Len::Fit, Len::Fill, Len::Share(2.0), Len::Px(7.0)])
                .gap(1.0),
            |ui| {
                ui.text("ab", style());
                ui.block(style().w(10.0).h(1.0));
                ui.block(style().w(40.0).h(1.0));
            },
        );
        // 10 characters over both columns, which are 25 each then
        ui.grid(style().key("e").self_align(Align::Start).cols(2).gap(10.0), |ui| {
            ui.text("ab", style());
            ui.text("ab", style());
            ui.text("abcdefghij", style().span(2));
        });
    });
    // 12 + 20 + 40 + 7 + 3, as the second share needs 20 for each 1
    assert!(test_rect(&ui, "g").w == 82.0);
    assert!(test_rect(&ui, "e").w == 60.0);
}

#[test]
fn a_cell_over_fit_columns_widens_them_evenly_by_whats_missing_and_not_at_all_next_to_fill() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().w(200.0).columns(vec![Len::Fit, Len::Fit, Len::Fill]).gap(10.0), |ui| {
            ui.text("ab", style().key("a"));
            ui.text("abcd", style().key("b"));
            ui.block(style().key("c").h(5.0));
            ui.text("abcdefghij", style().key("d").span(2));
            ui.block(style().h(5.0));
            ui.block(style().h(5.0));
            ui.block(style().key("e").min_w(90.0).h(5.0).span(2));
            ui.text("abc", style().key("f").span(2));
        });
    });
    // 60 - 12 - 24 - 10 = 14, so 7 for each. The last fits as it is.
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 19.0, 12.0));
    assert!(is_near(test_rect(&ui, "b"), 29.0, 0.0, 31.0, 12.0));
    assert!(is_near(test_rect(&ui, "c"), 70.0, 0.0, 130.0, 5.0));
    assert!(is_near(test_rect(&ui, "d"), 0.0, 22.0, 60.0, 12.0));
    assert!(is_near(test_rect(&ui, "e"), 29.0, 44.0, 171.0, 5.0));
    assert!(is_near(test_rect(&ui, "f"), 0.0, 59.0, 60.0, 12.0));
}

#[test]
fn a_span_wider_than_the_grid_is_cut_to_it() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().w(110.0).cols(2).gap(10.0), |ui| {
            ui.block(style().key("a").h(5.0));
            ui.block(style().key("b").h(5.0).span(9));
            ui.block(style().key("c").h(5.0).span(0));
        });
        // 3 columns of 40
        ui.grid(style().key("g").w(120.0).col_min(35.0), |ui| {
            ui.block(style().key("d").h(5.0).span(2));
            ui.block(style().key("e").h(5.0).span(2));
            ui.block(style().key("f").h(5.0));
            ui.block(style().key("h").h(5.0).span(4));
        });
    });
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 50.0, 5.0));
    assert!(is_near(test_rect(&ui, "b"), 0.0, 15.0, 110.0, 5.0));
    assert!(is_near(test_rect(&ui, "c"), 0.0, 30.0, 50.0, 5.0));
    assert!(is_near(test_rect(&ui, "d"), 0.0, 0.0, 80.0, 5.0));
    assert!(is_near(test_rect(&ui, "e"), 0.0, 5.0, 80.0, 5.0));
    assert!(is_near(test_rect(&ui, "f"), 80.0, 5.0, 40.0, 5.0));
    assert!(is_near(test_rect(&ui, "h"), 0.0, 10.0, 120.0, 5.0));
}

#[test]
fn later_cells_flow_around_a_row_span_which_gets_the_height_it_needs() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().key("g").w(100.0).cols(3).gap(5.0), |ui| {
            ui.block(style().key("a").h(50.0).row_span(2));
            ui.block(style().key("b").h(10.0));
            // Only one column is left next to b
            ui.block(style().key("c").h(10.0).span(2));
            ui.block(style().key("d").h(10.0));
        });
        // All the way down, which is 2 rows, and then nothing is left of it
        ui.grid(style().key("s").w(100.0).columns(vec![Len::Px(20.0), Len::Fill]).gap(5.0), |ui| {
            ui.block(style().key("side").row_span(1000));
            ui.block(style().h(10.0));
            ui.block(style().key("t").h(10.0));
            ui.block(style().key("u").h(10.0).span(2));
        });
    });
    // 50 - 10 - 10 - 5 = 25, so 12.5 more for each of the two rows
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 30.0, 50.0));
    assert!(is_near(test_rect(&ui, "b"), 35.0, 0.0, 30.0, 10.0));
    assert!(is_near(test_rect(&ui, "c"), 35.0, 27.5, 65.0, 10.0));
    assert!(is_near(test_rect(&ui, "d"), 0.0, 55.0, 30.0, 10.0));
    assert!(test_rect(&ui, "g").h == 65.0);
    assert!(is_near(test_rect(&ui, "side"), 0.0, 0.0, 20.0, 25.0));
    assert!(is_near(test_rect(&ui, "t"), 25.0, 15.0, 75.0, 10.0));
    assert!(is_near(test_rect(&ui, "u"), 0.0, 30.0, 100.0, 10.0));
    assert!(test_rect(&ui, "s").h == 40.0);
}

#[test]
fn rows_under_a_cell_that_fills_share_the_height_unless_one_of_them_does_already() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style(), |ui| {
            ui.grid(style().w(100.0).h(100.0).cols(2), |ui| {
                ui.block(style().key("a").h(Len::Fill).row_span(2));
                ui.block(style().h(10.0));
                ui.block(style().key("b").h(10.0));
                ui.block(style().key("c").h(20.0));
            });
            ui.grid(style().w(100.0).h(100.0).cols(2), |ui| {
                ui.block(style().key("d").h(Len::Fill).row_span(2));
                ui.block(style().h(10.0));
                ui.block(style().key("e").h(Len::Fill));
                ui.block(style().key("f").h(20.0));
            });
        });
    });
    // 80 for two rows
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 50.0, 80.0));
    assert!(is_near(test_rect(&ui, "b"), 50.0, 40.0, 50.0, 10.0));
    assert!(is_near(test_rect(&ui, "c"), 0.0, 80.0, 50.0, 20.0));
    assert!(is_near(test_rect(&ui, "d"), 0.0, 0.0, 50.0, 80.0));
    assert!(is_near(test_rect(&ui, "e"), 50.0, 10.0, 50.0, 70.0));
    assert!(is_near(test_rect(&ui, "f"), 0.0, 80.0, 50.0, 20.0));
}

#[test]
fn with_too_little_width_fit_columns_shrink_down_to_their_longest_word() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    for w in [100.0, 40.0] {
        test_layout(&mut ui, |ui| {
            ui.grid(style().key("g").w(w).columns(vec![Len::Fit, Len::Fit, Len::Px(20.0)]), |ui| {
                ui.text("aaaa bbbb cc", style().key("a"));
                ui.text("aaaaaaaa bb", style().key("b"));
                ui.block(style().key("c").h(5.0));
            });
        });
        if w == 100.0 {
            // 72 + 66 + 20 is 58 too much, of the 48 + 18 they can give
            assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 29.818, 36.0));
            assert!(is_near(test_rect(&ui, "b"), 29.818, 0.0, 50.182, 36.0));
            assert!(is_near(test_rect(&ui, "c"), 80.0, 0.0, 20.0, 5.0));
        } else {
            assert!(is_near(test_rect(&ui, "b"), 24.0, 0.0, 48.0, 36.0));
            assert!(is_near(test_rect(&ui, "c"), 72.0, 0.0, 20.0, 5.0));
        }
    }
    // Fill is never narrower than its longest word, and the Fit column gives way for it
    test_layout(&mut ui, |ui| {
        ui.grid(style().w(80.0).columns(vec![Len::Fit, Len::Fill]), |ui| {
            ui.text("aaaa bbbb cc", style().key("a"));
            ui.text("aaaaaa bb", style().key("b"));
        });
    });
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 44.0, 24.0));
    assert!(is_near(test_rect(&ui, "b"), 44.0, 0.0, 36.0, 24.0));
}

#[test]
fn a_long_word_over_several_columns_keeps_them_from_getting_too_narrow() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().w(10.0).columns(vec![Len::Fit, Len::Fit]), |ui| {
            ui.text("aa aa", style().key("a"));
            ui.text("bb bb bb bb", style().key("b"));
            ui.text("cccccccc", style().key("c").span(2));
        });
    });
    // 30 and 66 at best, 12 and 12 at least. The 24 missing for 48 go 18 to 54.
    assert!(is_near(test_rect(&ui, "a"), 0.0, 0.0, 18.0, 24.0));
    assert!(is_near(test_rect(&ui, "b"), 18.0, 0.0, 30.0, 24.0));
    assert!(is_near(test_rect(&ui, "c"), 0.0, 24.0, 48.0, 12.0));
}

#[test]
fn min_w_of_a_cell_widens_its_column_max_w_only_limits_the_cell() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().w(200.0).columns(vec![Len::Fit, Len::Fit, Len::Fill]), |ui| {
            ui.text("ab", style().min_w(30.0));
            ui.text("aaaa bbbb", style().key("b").max_w(30.0));
            ui.block(style().key("c").max_w(40.0).h(5.0).self_align(Align::End));
            ui.text("ab", style().key("d"));
            ui.text("abcdefgh", style().key("e"));
        });
    });
    // 48 for e, and b has 2 lines in 30
    assert!(is_near(test_rect(&ui, "b"), 30.0, 0.0, 30.0, 24.0));
    assert!(is_near(test_rect(&ui, "d"), 0.0, 24.0, 30.0, 12.0));
    assert!(is_near(test_rect(&ui, "e"), 30.0, 24.0, 48.0, 12.0));
    assert!(test_rect(&ui, "c").right() == 200.0);
}

#[test]
fn texts_in_a_row_of_a_grid_stand_on_one_line_and_the_grid_on_its_first() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.row(style().align(Align::Baseline), |ui| {
            ui.grid(style().key("g").columns(vec![Len::Fit, Len::Fit]).gap(4.0).align(Align::Baseline), |ui| {
                ui.text("ab", style().key("a"));
                ui.text("b", style().key("b").size(20.0));
                ui.block(style().key("box").w(5.0).h(5.0));
                ui.text("c", style().key("c"));
                ui.text("d", style().key("d").row_span(2));
                ui.text("e", style().key("e").size(20.0));
                ui.block(style().w(5.0).h(1.0));
            });
            ui.grid(style().key("h").columns(vec![Len::Fit, Len::Fit]), |ui| {
                ui.block(style().w(5.0).h(30.0));
                ui.text("a", style().self_align(Align::End));
            });
            ui.text("t", style().key("t"));
        });
    });
    // They stand 9 below their tops, or 18 when large. The second grid's text is 18 down, so 27.
    assert!(test_rect(&ui, "g").y == 9.0 && test_rect(&ui, "h").y == 0.0 && test_rect(&ui, "t").y == 18.0);
    assert!(is_near(test_rect(&ui, "a"), 0.0, 9.0, 12.0, 12.0));
    assert!(is_near(test_rect(&ui, "b"), 16.0, 0.0, 12.0, 24.0));
    assert!(test_rect(&ui, "box").y == 32.0 && test_rect(&ui, "c").y == 28.0);
    assert!(test_rect(&ui, "d").y == 53.0 && test_rect(&ui, "e").y == 44.0);
    // 24 + 4 + 12 + 4 + 24 + 4 + 1
    assert!(test_rect(&ui, "g").h == 73.0);
}

#[test]
fn a_grid_in_a_cell_of_another() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        ui.grid(style().w(100.0).columns(vec![Len::Fit, Len::Fill]).gap(6.0), |ui| {
            ui.grid(style().key("in").columns(vec![Len::Fit, Len::Fit]).gap(4.0), |ui| {
                ui.text("ab", style());
                ui.text("abc", style().key("a"));
                ui.text("a", style().key("b").span(2));
            });
            ui.grid(style().columns(vec![Len::Fill, Len::Share(2.0)]), |ui| {
                ui.block(style().h(1.0));
                ui.block(style().key("c").h(1.0));
            });
            ui.block(style().key("d").h(1.0));
        });
    });
    // 12 + 4 + 18, which leaves 60 as 20 and 40
    assert!(is_near(test_rect(&ui, "in"), 0.0, 0.0, 34.0, 28.0));
    assert!(is_near(test_rect(&ui, "a"), 16.0, 0.0, 18.0, 12.0));
    assert!(is_near(test_rect(&ui, "b"), 0.0, 16.0, 34.0, 12.0));
    assert!(is_near(test_rect(&ui, "c"), 20.0, 0.0, 40.0, 1.0));
    assert!(is_near(test_rect(&ui, "d"), 0.0, 34.0, 34.0, 1.0));
}

#[test]
fn cells_never_lie_on_each_other_and_come_in_the_order_theyre_declared() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut seed: u32 = 7;
    for round in 0..60 {
        let mut cells = Vec::new();
        for _ in 0..25 {
            seed = (seed * 75 + 74) % 65537;
            cells.push(((seed % 7) / 2 + 1, (seed / 7 % 9) / 2 + 1));
        }
        test_layout(&mut ui, |ui| {
            ui.grid(style().w(400.0).cols(1 + round % 6).gap(2.0), |ui| {
                for &(span, row_span) in &cells {
                    ui.block(style().h(Len::Fill).min_h(3.0).span(span).row_span(row_span));
                }
            });
        });
        for i in 2..ui.nodes.len() {
            let a = ui.nodes[i].rect;
            assert!(a.w > 1.0 && a.h > 2.9 && a.right() < 400.1);
            if i == 2 {
                continue;
            }
            let last = ui.nodes[i - 1].rect;
            assert!(a.y > last.y + 0.5 || (a.y > last.y - 0.01 && a.x > last.right()));
            for node in &ui.nodes[2..i] {
                let b = node.rect;
                assert!(
                    a.x > b.right() + 1.9 || b.x > a.right() + 1.9 || a.y > b.bottom() + 1.9 || b.y > a.bottom() + 1.9
                );
            }
        }
    }
}

#[test]
fn laying_out_a_grid_again_allocates_nothing() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    test_layout(&mut ui, |ui| {
        for i in 0..20 {
            ui.grid(style().columns(vec![Len::Fit, Len::Fill, Len::Fit]).gap(8.0).align(Align::Baseline), |ui| {
                ui.text(&format!("Name {i}"), style().row_span(2));
                ui.text("Something longer", style().size(20.0));
                ui.text("Open", style());
                ui.text("More of it", style().span(2));
            });
        }
    });
    layout(&mut ui);
    let before = layout_buffers(&ui);
    layout(&mut ui);
    assert!(layout_buffers(&ui) == before);
}
