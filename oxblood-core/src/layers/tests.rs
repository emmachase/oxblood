use std::rc::Rc;

use crate::{test_support::*, *};

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// The kinds of the layers of quad `i`, from the bottom.
fn kinds_of(ui: &Ui, i: usize) -> Vec<u32> {
    let q = &ui.scene.quads[i];
    (0..q.c).map(|k| entry(ui, q.b + 4 * k)[0] as u32).collect()
}

#[test]
fn layers_of_a_box_are_one_quad_with_what_the_style_has_below_and_its_border_on_top() {
    let mut ui = mono();
    ui.scale = 2.0;
    paint_view(&mut ui, |ui| {
        let some = ui.paints(&[
            Paint::InnerShadow(shadow().color(WHITE).x(1.0).y(2.0).blur(4.0).spread(0.5)),
            Paint::Gradient(linear(RED, BLUE, 0.25)),
            Paint::Shadow(shadow().color(BLACK).blur(10.0)),
            Paint::Shadow(shadow().color(RED).y(3.0)),
            Paint::Fill(NO_COLOR),
            Paint::Border { width: 2.0, color: RED },
        ]);
        ui.block(
            style()
                .left(10.0)
                .top(20.0)
                .w(60.0)
                .h(40.0)
                .radius(8.0)
                .bg(RED)
                .fg(BLUE)
                .paints(some)
                .borders(Edges { l: 1.0, t: 2.0, r: 3.0, b: 0.0 })
                .border_color(BLUE)
                .shadow(shadow().color(BLACK).blur(2.0)),
        );
    });
    let q = &ui.scene.quads;
    assert!(q.len() == 1 && q[0].shape == Shape::Layers && q[0].color == 0xffffffff);
    // Its own shadow, the two others, its fill, then the rest in order and its border
    assert_eq!(kinds_of(&ui, 0), [1, 1, 1, 0, 2, 0, 0, 3, 3]);
    assert_eq!(entry(&ui, q[0].a), [0.0; 4]);
    assert_eq!(entry(&ui, q[0].a + 1), [20.0, 40.0, 120.0, 80.0]);
    assert_eq!(entry(&ui, q[0].a + 2), [16.0; 4]);
    // 10 of blur are a sigma of 5 points: 3 * 10 pixels and one more around
    assert_eq!(q[0].rect, rect(-11.0, 9.0, 182.0, 142.0));
    let inner = q[0].b + 4 * 4;
    assert_eq!(entry(&ui, inner + 2), [2.0, 4.0, 4.0, 1.0]);
    assert_eq!(entry(&ui, inner + 3), [2.0, 4.0, 6.0, 0.0]);
    assert!(entry(&ui, inner + 4)[1] > 0.0);
    assert_eq!(entry(&ui, inner + 9), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(entry(&ui, inner + 15), [4.0; 4]);
    assert_eq!(entry(&ui, inner + 19), [2.0, 4.0, 6.0, 0.0]);
}

#[test]
fn layers_lie_on_a_picture_and_shadows_stay_outside_when_its_blurred() {
    let mut ui = mono();
    let pic = ui.images.add(1, 1, vec![0; 4], Keeping::DEFAULT);
    for blur in [0.0, 2.0] {
        paint_view(&mut ui, |ui| {
            let dark = shadow().color(BLACK).blur(4.0);
            let some = ui.paints(&[Paint::Shadow(dark), Paint::InnerShadow(dark)]);
            ui.block(style().left(30.0).top(30.0).w(20.0).h(20.0).image(pic).bg(RED).paints(some).blur(blur));
        });
        let q = &ui.scene.quads;
        if blur == 0.0 {
            assert!(q.len() == 3 && q[1].shape == Shape::Image);
            assert!(kinds_of(&ui, 0) == [1, 0] && kinds_of(&ui, 2) == [2]);
        } else {
            assert!(q.len() == 4 && q[2].shape == Shape::Image);
            assert!(kinds_of(&ui, 0) == [1] && kinds_of(&ui, 1) == [0] && kinds_of(&ui, 3) == [2]);
            assert_eq!(ui.scene.steps[0], Step::Quads { first: 0, count: 1 });
            assert!(matches!(ui.scene.steps[1], Step::Begin { .. }));
        }
    }
}

#[test]
fn a_shape_in_layers_fades_as_one_without_a_layer_for_the_gpu() {
    let mut ui = mono();
    paint_view(&mut ui, |ui| {
        let some = ui.paints(&[
            Paint::Fill(BLUE),
            Paint::Gradient(linear(RED, RED.alpha(0.0), 0.25)),
            Paint::Shadow(shadow().color(BLACK).blur(4.0)),
        ]);
        ui.block(style().w(20.0).h(20.0).bg(RED).paints(some).opacity(0.5));
    });
    assert!(ui.scene.quads.len() == 1 && ui.scene.quads[0].color == 0x80ffffff);
    assert!(ui.scene.steps.len() == 1 && matches!(ui.scene.steps[0], Step::Quads { .. }));
    // The colors are as they are without it
    assert_eq!(entry(&ui, ui.scene.quads[0].b + 5)[3], 1.0);
}

#[test]
fn layers_are_only_painted_where_they_can_be_seen() {
    let mut ui = mono();
    for (x, shaded, seen) in [(-40.0, false, 0), (-40.0, true, 1), (-400.0, true, 0)] {
        paint_view(&mut ui, |ui| {
            let list = [Paint::Fill(RED), Paint::Shadow(shadow().color(BLACK).blur(20.0))];
            let some = ui.paints(if shaded { &list } else { &list[..1] });
            ui.block(style().left(x).w(20.0).h(20.0).paints(some));
            let none = ui.paints(&[]);
            ui.block(style().left(5.0).w(20.0).h(20.0).paints(none));
            let clear = ui.paints(&[Paint::Shadow(shadow().blur(5.0)), Paint::Fill(CLEAR)]);
            ui.block(style().left(5.0).w(20.0).h(20.0).paints(clear));
        });
        assert!(ui.scene.quads.len() == seen && ui.brush.stack.is_empty());
    }
}

#[test]
fn an_outline_has_its_layers_too_and_a_circle_has_the_shadow_of_a_box_with_round_corners() {
    let mut ui = mono();
    paint_view(&mut ui, |ui| {
        let some = ui.paints(&[Paint::Shadow(shadow().color(BLACK).blur(4.0)), Paint::Fill(RED)]);
        let part = ui.outline(|s| {
            s.from(From::Center, |s| s.arc(Vec2::DEFAULT, 10.0, -0.25, 0.5, 4.0, SdfJoin::DEFAULT));
        });
        ui.block(style().left(20.0).top(30.0).w(40.0).h(40.0).outline(part).paints(some));
        let round = ui.outline(|s| s.oval(edges(2.0), SdfJoin::DEFAULT));
        ui.block(style().left(100.0).top(30.0).w(40.0).h(40.0).outline(round).paints(some));
    });
    let q = &ui.scene.quads;
    assert!(q.len() == 2 && kinds_of(&ui, 0) == [1, 0] && kinds_of(&ui, 1) == [1, 0]);
    let form = entry(&ui, q[0].a);
    let op = form[1] as u32;
    assert!(form[2] == 1.0 && entry(&ui, op)[0] == 6.0);
    // From the top to the bottom over the right, its middle is to the right and a quarter to either side
    assert_eq!(entry(&ui, op + 1), [40.0, 50.0, 10.0, 2.0]);
    let turned = entry(&ui, op + 2);
    for (a, b) in turned.into_iter().zip([1.0, 0.0, 0.0, 1.0]) {
        assert!((a - b).abs() < 0.00001);
    }
    assert_eq!(entry(&ui, q[1].a)[2], 0.0);
    assert_eq!(entry(&ui, q[1].a + 1), [102.0, 32.0, 36.0, 36.0]);
    assert_eq!(entry(&ui, q[1].a + 2), [18.0; 4]);
}

#[test]
fn layers_stay_while_a_node_leaves() {
    let mut ui = play_window();
    for i in 0..5 {
        play_frame(&mut ui, Vec::new(), f64::from(i) * 0.04, |ui| {
            ui.paints(&[Paint::Fill(BLUE)]);
            if i == 0 {
                let some = ui.paints(&[Paint::Fill(RED), Paint::Border { width: 1.0, color: BLUE }]);
                ui.block(style().paints(some).w(50.0).h(50.0).motion(TENTH).exit(look().opacity(0.0)));
            }
        });
        assert_eq!(ui.scene.quads.len(), if i < 3 { 1 } else { 0 });
        if i < 3 {
            assert!(ui.paint_list.len() == 3 && kinds_of(&ui, 0) == [0, 3]);
            assert_eq!(entry(&ui, ui.scene.quads[0].b + 1), [1.0, 0.0, 0.0, 1.0]);
        }
    }
}

#[test]
fn a_drawing_has_layers_too_and_keeps_them() {
    let mut ui = mono();
    let mut drawn = 0;
    for _ in 0..3 {
        paint_view(&mut ui, |ui| {
            ui.canvas(style().left(10.0).top(10.0).w(100.0).h(50.0).keep(1), |p| {
                drawn += 1;
                let some = [
                    Paint::Shadow(shadow().color(BLACK).y(2.0)),
                    Paint::Gradient(linear(RED, BLUE, 0.25)),
                    Paint::InnerShadow(shadow().color(WHITE).blur(2.0)),
                ];
                p.paint(&some, |s| s.arc(vec2(30.0, 25.0), 15.0, 0.0, 0.3, 6.0, SdfJoin::DEFAULT));
            });
        });
    }
    assert!(drawn < 3 && ui.scene.quads.len() == 1 && kinds_of(&ui, 0) == [1, 0, 2]);
    // All of the circle counts: 15 + 3 around 40, 35, and the shadow 2 lower
    assert_eq!(ui.scene.quads[0].rect, rect(21.0, 16.0, 38.0, 40.0));
    // A gradient over it, from the top to the bottom
    let g = entry(&ui, ui.scene.quads[0].b + 4)[1] as u32;
    let along = entry(&ui, g + 1);
    assert!((along[1] - 17.0).abs() < 0.001 && (along[3] - 53.0).abs() < 0.001);
}
