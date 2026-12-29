use std::rc::Rc;

use crate::{test_support::*, *};

const INK: Ink = Ink::DEFAULT;
const JOIN: SdfJoin = SdfJoin::DEFAULT;

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// One canvas of 100 x 50 at 10, 10, and nothing else.
fn paint_canvas(ui: &mut Ui, body: impl Fn(&mut Painter)) {
    paint_view(ui, |ui| ui.canvas(style().left(10.0).top(10.0).w(100.0).h(50.0).fg(BLUE), |p| body(p)));
}

fn painted(body: impl Fn(&mut Painter)) -> Ui {
    let mut ui = mono();
    paint_canvas(&mut ui, body);
    ui
}

#[track_caller]
fn check_entry(ui: &Ui, i: u32, v: [f32; 4]) {
    let found = entry(ui, i);
    assert!(same_entry(found, v), "entry {i} is {found:?} and not {v:?}");
}

#[test]
fn a_canvas_draws_from_its_top_left_in_the_text_color() {
    let size = std::cell::Cell::new(Vec2::DEFAULT);
    let ui = painted(|p| {
        size.set(p.size);
        p.rect(rect(1.0, 2.0, 10.0, 5.0), INK);
        p.circle(vec2(20.0, 20.0), 5.0, INK.color(RED));
        p.rect(rect(10.0, 10.0, 10.0, 10.0), INK.width(2.0).radius(3.0));
        p.line(vec2(0.0, 5.0), vec2(100.0, 5.0), INK);
    });
    assert_eq!(size.get(), vec2(100.0, 50.0));
    let q = &ui.scene.quads;
    assert!(q[0].rect == rect(11.0, 12.0, 10.0, 5.0) && q[0].color == BLUE_PACKED && q[0].a == 0);
    assert_eq!(q[1].rect, rect(25.0, 25.0, 10.0, 10.0));
    check_entry(&ui, q[1].a, [5.0, 5.0, 5.0, 5.0]);
    // Half the width of the line on each side
    assert!(q[2].rect == rect(19.0, 19.0, 12.0, 12.0) && q[2].color == 0);
    check_entry(&ui, q[2].a, [4.0, 4.0, 4.0, 4.0]);
    check_entry(&ui, q[2].a + 1, [2.0, 2.0, 2.0, 2.0]);
    assert!(q[3].shape == Shape::Box && q[3].rect == rect(10.0, 15.0, 100.0, 1.0));
}

#[test]
fn a_polyline_knows_its_neighbors_and_how_far_along_it_is() {
    let ui = painted(|p| {
        p.polyline(
            &[vec2(0.0, 0.0), vec2(30.0, 40.0), vec2(30.0, 40.0), vec2(40.0, 40.0)],
            INK.width(2.0).cap(Cap::Round).dash(4.0),
        );
        p.polygon(&[vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(0.0, 10.0)], INK.width(2.0));
    });
    let q = &ui.scene.quads;
    assert!(q.len() == 5 && q[0].shape == Shape::Segment);
    assert_eq!(q[0].rect, rect(8.0, 8.0, 34.0, 44.0));
    check_entry(&ui, 1, [10.0, 10.0, 40.0, 50.0]);
    check_entry(&ui, 2, [10.0, 10.0, 50.0, 50.0]);
    check_entry(&ui, 3, [1.0, 1.0, 4.0, 0.0]);
    check_entry(&ui, 4, [40.0, 50.0, 50.0, 50.0]);
    check_entry(&ui, 5, [10.0, 10.0, 50.0, 50.0]);
    check_entry(&ui, 6, [1.0, 1.0, 4.0, 50.0]);
    // Around the triangle: before the first comes the last point, and after the last the second
    check_entry(&ui, 8, [10.0, 20.0, 10.0, 20.0]);
    check_entry(&ui, 13, [10.0, 20.0, 10.0, 10.0]);
    check_entry(&ui, 14, [20.0, 10.0, 20.0, 10.0]);
}

#[test]
fn thin_lines_are_a_pixel_wide_and_fainter() {
    let ui = painted(|p| p.line(vec2(0.0, 0.0), vec2(30.0, 40.0), INK.width(0.5).color(RED)));
    assert!(entry(&ui, 3)[0] == 0.5 && ui.scene.quads[0].color == 0x800000ff);
}

#[test]
fn dashes_with_their_own_space_are_cut_here() {
    let ui = painted(|p| {
        p.polyline(&[vec2(0.0, 5.0), vec2(6.0, 5.0), vec2(20.0, 5.0)], INK.dash(8.0).space(3.0));
    });
    // 0 to 8 around the point at 6, 11 to 19
    assert_eq!(ui.scene.quads.len(), 3);
    check_entry(&ui, 1, [10.0, 15.0, 16.0, 15.0]);
    check_entry(&ui, 4, [16.0, 15.0, 18.0, 15.0]);
    check_entry(&ui, 7, [21.0, 15.0, 29.0, 15.0]);
}

#[test]
fn arcs_and_pies_are_around_the_middle_of_their_quad() {
    let ui = painted(|p| {
        p.arc(vec2(20.0, 20.0), 10.0, 0.25, 0.5, INK.width(4.0).cap(Cap::Round));
        p.pie(vec2(20.0, 20.0), 10.0, 0.5, -0.25, INK);
    });
    assert_eq!(ui.scene.quads[0].rect, rect(17.0, 17.0, 26.0, 26.0));
    check_entry(&ui, 1, [10.0, 2.0, 0.25, 0.5]);
    assert_eq!(entry(&ui, 2)[0], 1.0);
    check_entry(&ui, 3, [10.0, 0.0, 0.25, 0.25]);
    assert_eq!(ui.scene.quads[1].rect, rect(19.0, 19.0, 22.0, 22.0));
}

#[test]
fn a_filled_path_is_written_in_bands_as_the_scene_describes_them() {
    let ui = painted(|p| {
        p.path(INK.color(RED).even_odd(true), |d| {
            d.move_to(vec2(0.0, 0.0));
            d.line_to(vec2(10.0, 0.0));
            d.line_to(vec2(10.0, 12.0));
            d.close();
        });
    });
    let q = ui.scene.quads[0];
    assert!(q.shape == Shape::Path && q.rect == rect(9.0, 9.0, 12.0, 14.0) && q.c == 1 && q.a == 1);
    // Two curves, so two bands of 6 from 10 on. The level line on top isn't one.
    check_entry(&ui, 1, [10.0, 6.0, 2.0, 2.0]);
    check_entry(&ui, 2, [0.0, 2.0, 0.0, 0.0]);
    check_entry(&ui, 3, [2.0, 2.0, 0.0, 0.0]);
    check_entry(&ui, 4, [0.0, 1.0, 0.0, 1.0]);
    check_entry(&ui, 5, [20.0, 10.0, 20.0, 16.0]);
    check_entry(&ui, 6, [20.0, 22.0, 0.0, 0.0]);
    check_entry(&ui, 7, [20.0, 22.0, 15.0, 16.0]);
    check_entry(&ui, 8, [10.0, 10.0, 0.0, 0.0]);
    assert_eq!(ui.scene.data.len(), 9);
}

#[test]
fn scopes_move_scale_cut_and_turn_and_end() {
    let ui = painted(|p| {
        let square = rect(0.0, 0.0, 10.0, 10.0);
        p.translate(vec2(5.0, 5.0), |p| {
            p.scale(2.0, vec2(0.0, 0.0), |p| p.rect(rect(1.0, 1.0, 4.0, 4.0), INK));
        });
        p.clip(square, Rounding::DEFAULT, |p| p.rect(rect(5.0, 5.0, 20.0, 2.0), INK));
        p.clip(square, Rounding::DEFAULT.radius(5.0), |p| p.rect(square, INK));
        p.rotate(0.5, vec2(0.0, 0.0), |p| p.rect(rect(-10.0, -10.0, 10.0, 10.0), INK));
        p.fade(0.5, |p| p.rect(square, INK.color(RED)));
        p.rect(square, INK);
    });
    let q = &ui.scene.quads;
    assert_eq!(q[0].rect, rect(17.0, 17.0, 8.0, 8.0));
    assert!(q[1].rect == rect(15.0, 15.0, 5.0, 2.0) && q[1].clip == 0);
    assert!(q[2].clip == 1 && ui.scene.clips[1].radii == corners(5.0));
    assert!(q[3].xform == 1 && q[3].rect == rect(0.0, 0.0, 10.0, 10.0));
    assert_eq!(q[4].color, 0x800000ff);
    assert!(q[5].rect == rect(10.0, 10.0, 10.0, 10.0) && q[5].xform == 0 && q[5].clip == 0);
    assert_eq!(q[5].color, BLUE_PACKED);
}

#[test]
fn text_goes_where_its_alignment_says() {
    let ui = painted(|p| {
        let ink = TextInk::DEFAULT.size(10.0);
        p.text(vec2(50.0, 20.0), "ab", ink);
        p.text(vec2(50.0, 20.0), "ab", ink.align(Align::Center).valign(Align::Center).color(RED));
        p.text(vec2(50.0, 20.0), "ab", ink.align(Align::End).valign(Align::End));
    });
    // 12 wide and 12 high with the baseline at 9, 7 above it are drawn
    let q = &ui.scene.quads;
    assert!(q[0].rect == rect(60.0, 32.0, 5.0, 7.0) && q[1].rect.x == 66.0);
    assert!(q[2].rect == rect(54.0, 26.0, 5.0, 7.0) && q[2].color == RED_PACKED);
    assert_eq!(q[4].rect, rect(48.0, 20.0, 5.0, 7.0));
}

#[test]
fn sdf_shapes_keep_their_joins_and_one_quad_covers_them() {
    let ui = painted(|p| {
        p.sdf(INK.color(RED), |s| {
            s.circle(vec2(20.0, 20.0), 10.0, JOIN);
            s.join_box(rect(25.0, 15.0, 20.0, 10.0), 2.0, JOIN.smooth(8.0));
            s.cut_circle(vec2(20.0, 20.0), 4.0, JOIN);
        });
    });
    let q = ui.scene.quads[0];
    assert!(q.shape == Shape::Layers && q.c == 1 && q.flags == 0);
    check_entry(&ui, q.a, [0.0, 1.0, 3.0, 0.0]);
    check_entry(&ui, q.b, [0.0; 4]);
    check_entry(&ui, q.b + 1, [1.0, 0.0, 0.0, 1.0]);
    // Both swell by 2 where they melt
    assert_eq!(q.rect, rect(17.0, 17.0, 41.0, 26.0));
    check_entry(&ui, 2, [30.0, 30.0, 10.0, 0.0]);
    check_entry(&ui, 4, [1.0, 0.0, 8.0, 0.0]);
    check_entry(&ui, 5, [45.0, 30.0, 10.0, 5.0]);
    assert_eq!(entry(&ui, 6)[0], 2.0);
    check_entry(&ui, 7, [0.0, 1.0, 0.0, 0.0]);
}

#[test]
fn a_shape_that_melts_stays_inside_of_its_quad() {
    let circle = |x, y, radius, soft| SdfOp { head: [0.0, 0.0, soft, 0.0], a: [x, y, radius, 0.0], b: [0.0; 4] };
    let mut widest = 0.0f32;
    // One circle in the other, beside it and away from it, and up to 6 that all melt together
    for more in 0..6 {
        for step in 0..5 {
            for soft in [12.0, 40.0] {
                let apart = step as f32 * 11.0;
                let ui = painted(|p| {
                    p.sdf(INK.color(RED), |s| {
                        s.circle(vec2(100.0, 100.0), 34.0, JOIN);
                        for i in 0..more {
                            s.join_circle(vec2(100.0 + apart, 100.0 + i as f32), 30.0, JOIN.smooth(soft));
                        }
                        s.cut_circle(vec2(100.0, 90.0), 8.0, JOIN.smooth(4.0));
                    });
                });
                let q = ui.scene.quads[0];
                // The canvas begins at 10, 10
                let covers = rect(q.rect.x - 10.0, q.rect.y - 10.0, q.rect.w, q.rect.h);
                for y in 0..67 {
                    for x in 0..87 {
                        let at = vec2(x as f32 * 3.0, y as f32 * 3.0);
                        let mut d = sdf_join(1.0e6, circle(100.0, 100.0, 34.0, 0.0), at);
                        for i in 0..more {
                            d = sdf_join(d, circle(100.0 + apart, 100.0 + i as f32, 30.0, soft), at);
                        }
                        if d <= 0.0 {
                            assert!(at.x >= covers.x && at.x <= covers.right());
                            assert!(at.y >= covers.y && at.y <= covers.bottom());
                            widest = widest.max(at.y - 134.0);
                        }
                    }
                }
            }
        }
    }
    // They do swell by more than a quarter of the smoothness
    assert!(widest > 10.0);
}

#[test]
fn a_gradient_goes_over_the_shapes_however_much_room_melting_needs() {
    let place_with = |soft: f32| {
        let ui = painted(|p| {
            p.sdf(INK.gradient(linear(RED, BLUE, 0.25)), |s| {
                s.circle(vec2(40.0, 40.0), 20.0, JOIN);
                s.join_circle(vec2(45.0, 40.0), 10.0, JOIN.smooth(soft));
            });
        });
        entry(&ui, ui.scene.quads[0].c + 1)
    };
    let hard = place_with(0.0);
    let soft = place_with(40.0);
    assert!(same_entry(soft, hard));
    assert_ne!(soft[1], soft[3]);
}

#[test]
fn a_shader_gets_its_box_its_numbers_and_its_values_in_a_step_of_its_own() {
    let shader = ShaderId { n: 3 };
    let square = rect(0.0, 0.0, 20.0, 20.0);
    let mut ui = painted(|p| {
        p.rect(rect(0.0, 0.0, 5.0, 5.0), INK);
        p.shader(shader, square, &[1.0, 2.0, 3.0, 4.0, 5.0], &[], ShaderInk::DEFAULT);
    });
    assert_eq!(ui.scene.steps.len(), 2);
    assert_eq!(
        ui.scene.steps[1],
        Step::Custom { quad: 1, shader, data: 1, rows: 2, count: 0, behind: false, reach: 0.0 }
    );
    check_entry(&ui, 1, [1.0, 2.0, 3.0, 4.0]);
    check_entry(&ui, 2, [5.0, 0.0, 0.0, 0.0]);
    assert_eq!(ui.scene.data.len(), 3);

    let many: Vec<f32> = (0..1000).map(|i| i as f32).collect();
    paint_canvas(&mut ui, |p| {
        p.scale(2.0, vec2(0.0, 0.0), |p| {
            p.shader(shader, square, &many[0..40], &many[0..999], ShaderInk::DEFAULT.behind(true).reach(6.0));
        });
    });
    assert_eq!(
        ui.scene.steps[0],
        Step::Custom { quad: 0, shader, data: 1, rows: 10, count: 999, behind: true, reach: 12.0 }
    );
    check_entry(&ui, 10, [36.0, 37.0, 38.0, 39.0]);
    check_entry(&ui, 11, [0.0, 1.0, 2.0, 3.0]);
    check_entry(&ui, 260, [996.0, 997.0, 998.0, 0.0]);
    assert_eq!(ui.scene.data.len(), 261);
}

#[test]
fn a_drawing_thats_kept_still_has_its_shaders_numbers_and_no_layer_hides_whats_behind_it() {
    for see_behind in [false, true] {
        let mut ui = mono();
        for _ in 0..3 {
            paint_view(&mut ui, |ui| {
                ui.canvas(style().w(40.0).h(40.0).keep(7u64), |p| {
                    for k in 0..300 {
                        p.rect(rect(k as f32 * 0.1, 0.0, 5.0, 5.0), INK);
                    }
                    let ink = ShaderInk::DEFAULT.behind(see_behind);
                    p.shader(ShaderId { n: 3 }, rect(0.0, 0.0, 20.0, 20.0), &[1.0, 2.0], &[3.0, 4.0, 5.0], ink);
                });
            });
        }
        let mut layers = 0;
        let mut found = false;
        for step in &ui.scene.steps {
            match *step {
                Step::Begin { .. } => layers += 1,
                Step::Custom { data, rows, count, behind, .. } => {
                    found = rows == 1
                        && count == 3
                        && behind == see_behind
                        && same_entry(entry(&ui, data), [1.0, 2.0, 0.0, 0.0])
                        && same_entry(entry(&ui, data + 1), [3.0, 4.0, 5.0, 0.0]);
                }
                _ => {}
            }
        }
        assert!(found);
        assert_eq!(layers, if see_behind { 0 } else { 1 });
    }
}

#[test]
fn an_icon_fits_into_its_box_and_is_read_only_once() {
    let mut ui = mono();
    for _ in 0..2 {
        paint_view(&mut ui, |ui| ui.icon("M0 0H24V24H0Z", style().w(12.0).h(30.0).fg(RED)));
    }
    let q = ui.scene.quads[0];
    // 12 x 12 in the middle, and a pixel around
    assert!(q.shape == Shape::Path && q.rect == rect(-1.0, 8.0, 14.0, 14.0) && q.color == RED_PACKED);
    assert_eq!(ui.brush.icons.read.len(), 1);
}

#[test]
fn a_canvas_that_keeps_its_drawing_isnt_run_again_until_version_or_size_change() {
    let mut ui = mono();
    let mut runs = 0;
    for (version, w) in [(1u64, 100.0), (1, 100.0), (2, 100.0), (2, 100.0)] {
        paint_view(&mut ui, |ui| {
            ui.canvas(style().keep(version).w(w).h(50.0), |p| {
                runs += 1;
                p.line(vec2(0.0, 0.0), vec2(9.0, 9.0), INK.gradient(linear(RED, BLUE, 0.0)));
                p.path(INK, |d| d.svg("M0 0L9 9H0z"));
                p.text(vec2(0.0, 0.0), "hi", TextInk::DEFAULT);
                p.sdf(INK, |s| s.circle(vec2(9.0, 9.0), 3.0, JOIN));
            });
        });
        assert_eq!(ui.scene.quads.len(), 5);
    }
    assert!(runs == 2 && ui.scene.same);
}

#[test]
fn a_large_drawing_thats_kept_is_a_layer_the_renderer_can_keep_too() {
    let mut ui = mono();
    let mut keeps = vec![];
    for color in [RED, RED, BLUE] {
        paint_view(&mut ui, |ui| {
            ui.canvas(style().keep(7u64).w(100.0).h(50.0), |p| {
                for i in 0..300 {
                    p.rect(rect(i as f32 * 0.1, 0.0, 9.0, 9.0), INK.color(WHITE));
                }
            });
            ui.block(style().top(60.0).w(9.0).h(9.0).bg(color));
        });
        keeps.push(first_keep(&ui));
    }
    assert!(keeps[0] != 0 && keeps[1] == keeps[0] && keeps[2] == keeps[0] && !ui.scene.same);
}

#[test]
fn a_picture_in_a_canvas_is_cut_to_its_corners() {
    let mut ui = mono();
    let pic = ui.images.add(2, 1, vec![0; 8], Keeping::DEFAULT);
    paint_canvas(&mut ui, |p| {
        p.image(pic, rect(5.0, 5.0, 20.0, 20.0), ImageInk::DEFAULT.radius(4.0).fit(Fit::Cover));
    });
    let q = ui.scene.quads[0];
    assert!(q.shape == Shape::Image && q.b == pic.n && q.rect == rect(15.0, 15.0, 20.0, 20.0));
    check_entry(&ui, q.a, [4.0, 4.0, 4.0, 4.0]);
    check_entry(&ui, q.c, [0.25, 0.0, 0.5, 1.0]);
}

#[test]
fn a_picture_goes_where_its_told_apart_from_the_area_it_fills() {
    let mut ui = mono();
    let pic = ui.images.add(2, 1, vec![0; 8], Keeping::DEFAULT);
    paint_canvas(&mut ui, |p| {
        p.image(pic, rect(5.0, 5.0, 20.0, 20.0), ImageInk::DEFAULT.whole(rect(0.0, 0.0, 40.0, 80.0)));
        // Smaller than the area: only there, or everywhere when it goes on
        let small = ImageInk::DEFAULT.whole(rect(5.0, 0.0, 10.0, 20.0));
        p.image(pic, rect(0.0, 0.0, 20.0, 20.0), small);
        p.image(pic, rect(0.0, 0.0, 20.0, 20.0), small.beyond(Beyond::Mirror));
    });
    let q = &ui.scene.quads;
    assert_eq!(q[0].rect, rect(15.0, 15.0, 20.0, 20.0));
    check_entry(&ui, q[0].c, [0.125, 0.0625, 0.5, 0.25]);
    assert_eq!(q[1].rect, rect(15.0, 10.0, 10.0, 20.0));
    check_entry(&ui, q[1].c, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(q[2].rect, rect(10.0, 10.0, 20.0, 20.0));
    check_entry(&ui, q[2].c, [-0.5, 0.0, 2.0, 1.0]);
}
