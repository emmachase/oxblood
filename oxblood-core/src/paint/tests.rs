use std::rc::Rc;

use crate::test_support::*;
use crate::*;

use super::fade_now;

fn new_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// A block of this size in points.
fn sized(w: f32, h: f32) -> Style {
    style().w(w).h(h)
}

/// The number of a gray that `rgb` made, from its blue.
fn blue_of(q: &Quad) -> u32 {
    (q.color >> 16) & 255
}

fn join() -> SdfJoin {
    SdfJoin::DEFAULT
}

fn bounds_of(step: &Step) -> Rect {
    match *step {
        Step::Begin { bounds, .. } => bounds,
        _ => panic!("{step:?} begins no layer"),
    }
}

fn clip_of(step: &Step) -> u32 {
    match *step {
        Step::Begin { clip, .. } => clip,
        _ => panic!("{step:?} begins no layer"),
    }
}

fn blur_of(step: &Step) -> f32 {
    match *step {
        Step::Begin { blur, .. } => blur,
        _ => panic!("{step:?} begins no layer"),
    }
}

/// Which quad a backdrop is, and how it grows.
fn backdrop_of(step: &Step) -> (u32, u32) {
    match *step {
        Step::Backdrop { quad, by, .. } => (quad, by),
        _ => panic!("{step:?} is no backdrop"),
    }
}

#[test]
fn a_plain_box_is_one_quad_without_an_ext() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| ui.block(sized(30.0, 40.0).left(10.0).top(20.0).bg(RED)));
    assert_eq!(ui.scene.quads.len(), 1);
    let q = ui.scene.quads[0];
    assert_eq!(q.rect, rect(10.0, 20.0, 30.0, 40.0));
    assert_eq!((q.color, q.shape), (RED_PACKED, Shape::Box));
    assert_eq!((q.a, q.b, q.c, q.clip, q.xform), (0, 0, 0, 0, 0));
    assert_eq!(ui.scene.steps, [Step::Quads { first: 0, count: 1 }]);
    assert_eq!((ui.scene.w, ui.scene.h), (200, 100));
    // Entry 0 of each list isn't used
    assert_eq!((ui.scene.data.len(), ui.scene.clips.len(), ui.scene.xforms.len()), (1, 1, 1));
}

#[test]
fn a_box_with_a_border_and_corners_has_them_in_its_ext() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.block(sized(50.0, 20.0).radius(30.0).border(1.0).border_color(BLUE).opacity(0.5).smooth(0.6));
    });
    let q = ui.scene.quads[0];
    assert_eq!((q.color, q.a), (0, 1));
    // The radius is cut down to half the height
    assert_eq!(entry(&ui, 1), [10.0, 10.0, 10.0, 10.0]);
    assert_eq!(entry(&ui, 2), [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(entry(&ui, 3), [0.0, 0.0, 1.0, 0.5]);
    assert_eq!(entry(&ui, 4), [0.6, 0.0, 0.0, 0.0]);
}

#[test]
fn neighbors_with_the_same_look_share_an_ext() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.block(sized(50.0, 20.0).radius(4.0).bg(RED));
        ui.block(sized(50.0, 20.0).left(60.0).radius(4.0).bg(BLUE));
    });
    assert_eq!((ui.scene.quads[0].a, ui.scene.quads[1].a, ui.scene.data.len()), (1, 1, 5));
}

#[test]
fn edges_snap_to_whole_pixels_at_rest_and_dont_while_moving() {
    let mut ui = new_ui();
    ui.scale = 1.25;
    paint_view(&mut ui, |ui| ui.block(sized(10.0, 0.1).left(1.0).top(1.0).bg(RED)));
    // 1.25 to 13.75 becomes 1 to 14, and a thin line keeps a pixel
    assert_eq!(ui.scene.quads[0].rect, rect(1.0, 1.0, 13.0, 1.0));
    let k = ui.nodes[1].kept as usize;
    ui.kept[k].moving = true;
    ui.kept[k].channels.to[0] = 5.0;
    paint(&mut ui);
    assert_eq!(ui.scene.quads[0].rect, rect(1.25, 1.25, 12.5, 0.125));
}

#[test]
fn a_shadow_comes_first_and_leaves_out_its_box() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        let below = shadow().color(BLACK.alpha(0.5)).y(2.0).blur(8.0).spread(1.0);
        ui.block(sized(40.0, 20.0).left(50.0).top(30.0).bg(RED).radius(4.0).shadow(below));
    });
    let q = ui.scene.quads[0];
    assert_eq!(ui.scene.quads.len(), 2);
    assert_eq!((q.shape, ui.scene.quads[1].shape), (Shape::Shadow, Shape::Box));
    // Sigma is 4, so it reaches 3 * 4 + 1 around the box that casts it
    assert_eq!(q.rect, rect(36.0, 18.0, 68.0, 48.0));
    assert_eq!((q.color, q.a), (0x80000000, 1));
    assert_eq!(entry(&ui, 1), [49.0, 31.0, 42.0, 22.0]);
    assert_eq!(entry(&ui, 2), [5.0, 5.0, 5.0, 5.0]);
    assert_eq!(entry(&ui, 3), [4.0, 0.0, 0.0, 0.0]);
    assert_eq!(entry(&ui, 4), [50.0, 30.0, 40.0, 20.0]);
    assert_eq!(entry(&ui, 5), [4.0, 4.0, 4.0, 4.0]);
}

#[test]
fn a_gradient_lies_over_the_background_in_one_quad() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.block(sized(100.0, 50.0).left(10.0).bg(BLUE).gradient(linear(RED, RED.alpha(0.5), 0.0)));
    });
    let q = ui.scene.quads[0];
    assert_eq!((ui.scene.quads.len(), q.color, q.a, q.b), (1, 0xffffffff, 0, 1));
    assert_eq!(entry(&ui, 1), [1.0, 2.0, 0.0, 0.0]);
    let line = entry(&ui, 2);
    assert!((line[0] - 10.0).abs() < 0.01 && (line[2] - 110.0).abs() < 0.01 && (line[1] - 25.0).abs() < 0.01);
    assert_eq!(entry(&ui, 3), [1.0, 0.0, 0.0, 1.0]);
    // Half red over blue
    assert_eq!(entry(&ui, 4), [0.5, 0.0, 0.5, 1.0]);
    assert_eq!(entry(&ui, 5), [0.0, 1.0, 0.0, 0.0]);
}

#[test]
fn a_radial_gradient_has_its_radii_as_parts_of_the_box_or_reaches_the_farthest_corner() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.block(sized(100.0, 50.0).gradient(radial(RED, BLUE).radius(vec2(0.5, 0.5))));
        ui.block(sized(100.0, 50.0).gradient(radial(RED, BLUE)));
    });
    assert_eq!(entry(&ui, 2), [50.0, 25.0, 50.0, 25.0]);
    let far = entry(&ui, ui.scene.quads[1].b + 1);
    assert!((far[2] - 70.71).abs() < 0.01 && (far[3] - 35.355).abs() < 0.01);
}

#[test]
fn text_becomes_glyphs_on_the_baseline() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| ui.text("a b", style().left(10.3).top(5.0).pad(2.0).fg(RED)));
    // The space isn't drawn
    assert_eq!((ui.scene.quads.len(), ui.scene.atlas.len()), (2, 2));
    let q = ui.scene.quads[0];
    // The pen is at 12.3, the nearest quarter is 12.25. Mono is 5 x 7 at 10 px and sits on the baseline at 5 + 2 + 8.
    assert_eq!((q.shape, q.rect), (Shape::Glyph, rect(12.0, 8.0, 5.0, 7.0)));
    assert_eq!((q.color, q.a, q.b, q.c), (RED_PACKED, 1 | (1 << 16), 0, 5 | (7 << 16)));
    // 12 further
    assert_eq!(ui.scene.quads[1].rect, rect(24.0, 8.0, 5.0, 7.0));
}

#[test]
fn text_takes_color_and_size_from_around_it() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(style().fg(BLUE).size(20.0), |ui| {
            ui.text("a", style());
            ui.text("b", style().place(Place::Below));
        });
    });
    for q in &ui.scene.quads[..2] {
        assert_eq!((q.color, q.rect.w), (BLUE_PACKED, 10.0));
    }
}

#[test]
fn parts_of_a_rich_text_have_their_own_looks() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.text("x", style().top(50.0));
        ui.rich(style().fg(RED), |p| {
            p.text("ab", span());
            p.text("cd", span().fg(BLUE).bg(WHITE).underline(true));
            p.text("e", span().strike(true));
        });
    });
    // x, the background, a b c d, the line under them, e and the line through it
    let q = &ui.scene.quads;
    assert_eq!(q.len(), 9);
    assert_eq!((q[1].shape, q[1].rect, q[1].color), (Shape::Box, rect(12.0, 0.0, 12.0, 10.0), 0xffffffff));
    assert_eq!((q[2].color, q[3].rect.x, q[3].color), (RED_PACKED, 6.0, RED_PACKED));
    assert_eq!((q[4].color, q[4].rect.x, q[5].rect.x), (BLUE_PACKED, 12.0, 18.0));
    assert_eq!((q[6].rect, q[6].color), (rect(12.0, 9.0, 12.0, 1.0), BLUE_PACKED));
    assert_eq!((q[7].rect.x, q[8].rect, q[8].color), (24.0, rect(24.0, 5.0, 6.0, 1.0), RED_PACKED));
}

#[test]
fn floats_come_after_everything_else_and_siblings_go_by_z() {
    let mut ui = new_ui();
    let dot = |n: u32| sized(1.0, 1.0).bg(rgb(n));
    paint_view(&mut ui, |ui| {
        ui.col(dot(1), |ui| {
            ui.col(dot(6).place(Place::Below), |ui| {
                ui.block(dot(8).place(Place::Below));
                ui.block(dot(7));
            });
            ui.block(dot(3).z(1));
            ui.block(dot(2));
        });
        ui.block(dot(4).place(Place::Absolute));
        ui.block(dot(5));
    });
    let order: Vec<u32> = ui.scene.quads.iter().map(blue_of).collect();
    assert_eq!(order, [1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn plain_clips_trim_floating_nodes_arent_cut_and_absolute_ones_are() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(50.0, 50.0).left(10.0).top(10.0).clip(true), |ui| {
            ui.block(sized(20.0, 20.0).left(-5.0).top(40.0).bg(rgb(1)));
            ui.block(sized(20.0, 20.0).left(60.0).bg(rgb(2)));
            ui.block(sized(20.0, 20.0).left(60.0).bg(rgb(3)).place(Place::Below));
            ui.block(sized(20.0, 20.0).left(40.0).bg(rgb(4)).place(Place::Absolute));
        });
    });
    assert_eq!((ui.scene.quads.len(), ui.scene.clips.len()), (3, 1));
    assert_eq!(ui.scene.quads[0].rect, rect(10.0, 50.0, 15.0, 10.0));
    assert_eq!(ui.scene.quads[1].rect, rect(50.0, 10.0, 10.0, 20.0));
    assert_eq!(ui.scene.quads[2].rect, rect(70.0, 10.0, 20.0, 20.0));
}

#[test]
fn trimming_straight_through_a_rounded_box_only_loses_the_corners_outside() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(50.0, 50.0).clip(true), |ui| {
            ui.block(sized(50.0, 40.0).top(30.0).radius(8.0).border(1.0).border_color(RED));
            ui.block(sized(50.0, 8.0).top(45.0).radius(4.0).bg(RED));
        });
    });
    let q = &ui.scene.quads;
    assert_eq!((q[0].rect, q[0].clip), (rect(0.0, 30.0, 50.0, 20.0), 0));
    assert_eq!(entry(&ui, 1), [8.0, 8.0, 0.0, 0.0]);
    assert_eq!(entry(&ui, 2), [1.0, 1.0, 1.0, 0.0]);
    // The cut goes through the corners of the second one, so the GPU has to do it
    assert_eq!((q[1].rect, q[1].clip), (rect(0.0, 45.0, 50.0, 8.0), 1));
    assert_eq!(ui.scene.clips[1].rect, rect(0.0, 0.0, 50.0, 50.0));
    assert_eq!(ui.scene.clips[1].radii, Corners::DEFAULT);
}

#[test]
fn a_circle_thats_nearly_scrolled_away_keeps_its_shape() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(50.0, 50.0).clip(true), |ui| {
            ui.block(sized(40.0, 40.0).top(45.0).radius(20.0).bg(RED));
            ui.block(sized(40.0, 40.0).top(-35.0).radius(20.0).bg(BLUE));
            ui.block(sized(50.0, 12.0).left(30.0).top(20.0).radius(3.0).smooth(1.0).bg(RED));
        });
    });
    // With what's left of the rect, the corners would shrink to it
    for q in &ui.scene.quads[..2] {
        assert_eq!((q.rect.h, q.clip), (40.0, 1));
    }
    // These corners have room, so nothing but the rect is needed
    let q = ui.scene.quads[2];
    assert_eq!((q.rect, q.clip), (rect(30.0, 20.0, 20.0, 12.0), 0));
}

#[test]
fn rounded_clips_only_stay_on_what_touches_their_corners() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        let area = sized(60.0, 60.0).left(10.0).radius(10.0).border(2.0).border_color(BLUE).clip(true);
        ui.col(area, |ui| {
            ui.block(sized(10.0, 10.0).left(20.0).top(20.0).bg(RED));
            ui.block(sized(60.0, 10.0).left(0.0).top(0.0).bg(RED));
        });
    });
    // Inside the border, so 2 smaller all around
    let (q, c) = (&ui.scene.quads, &ui.scene.clips);
    assert_eq!(c.len(), 2);
    assert_eq!((c[1].rect, c[1].radii), (rect(12.0, 2.0, 56.0, 56.0), corners(8.0)));
    assert_eq!(q[1].clip, 0);
    assert_eq!((q[2].clip, q[2].rect), (1, rect(12.0, 2.0, 56.0, 8.0)));
}

#[test]
fn a_fade_is_a_clip_on_whats_near_its_edges_without_a_layer() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(50.0, 50.0).fade(Edges { t: 10.0, b: 5.0, ..Edges::DEFAULT }), |ui| {
            ui.block(sized(50.0, 10.0).top(4.0).bg(RED));
            ui.block(sized(50.0, 10.0).top(20.0).bg(RED));
        });
    });
    let c = ui.scene.clips[1];
    assert_eq!((c.kind, c.rect), (ClipKind::Fade, rect(0.0, 0.0, 50.0, 50.0)));
    assert_eq!(c.radii, Corners { tl: 0.0, tr: 10.0, br: 0.0, bl: 5.0 });
    assert_eq!((ui.scene.quads[0].clip, ui.scene.quads[1].clip, ui.scene.steps.len()), (1, 0, 1));
}

/// How far the sides of an area fade that is scrolled to `at` of `max`.
fn ends_faded(x: bool, y: bool, at: Vec2, max: Vec2, fade: Edges) -> Edges {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(50.0, 50.0).key("area").scroll_x(x).scroll_y(y).fade_ends(10.0).fade(fade), |ui| {
            ui.block(sized(50.0, 50.0).bg(RED));
        });
    });
    let k = ui.nodes[1].kept as usize;
    ui.kept[k].scroll = at;
    ui.kept[k].scroll_max = max;
    fade_now(&ui.nodes[1].style, &ui.kept[k])
}

#[test]
fn the_ends_of_what_scrolls_fade_as_far_as_theres_more_to_see() {
    let none = vec2(0.0, 0.0);
    let plain = Edges::DEFAULT;
    assert_eq!(ends_faded(false, true, none, none, plain), plain);
    assert_eq!(ends_faded(false, true, none, vec2(0.0, 80.0), plain), Edges { b: 10.0, ..plain });
    assert_eq!(ends_faded(false, true, vec2(0.0, 4.0), vec2(0.0, 80.0), plain), Edges { t: 4.0, b: 10.0, ..plain });
    assert_eq!(ends_faded(false, true, vec2(0.0, 80.0), vec2(0.0, 80.0), plain), Edges { t: 10.0, ..plain });
    assert_eq!(ends_faded(true, false, vec2(77.0, 0.0), vec2(80.0, 80.0), plain), Edges { l: 10.0, r: 3.0, ..plain });
    assert_eq!(
        ends_faded(true, true, none, vec2(80.0, 80.0), Edges { t: 5.0, b: 20.0, ..plain }),
        Edges { t: 5.0, r: 10.0, b: 20.0, ..plain }
    );
}

/// How many steps the drawing of these blocks takes in a box 100 high.
fn fade_steps(fade: Edges, mask: Gradient, blocks: &[(f32, f32)], backdrop: f32) -> usize {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(50.0, 100.0).fade(fade).mask(mask), |ui| {
            for (i, &(top, h)) in blocks.iter().enumerate() {
                let block = sized(50.0, h).key(i.to_string()).place(Place::Absolute).left(0.0).top(top);
                ui.block(block.bg(RED).backdrop(backdrop));
            }
        });
    });
    ui.scene.steps.len()
}

#[test]
fn what_overlaps_where_a_node_fades_out_is_painted_into_a_layer_so_nothing_shines_through() {
    let top = Edges { t: 40.0, ..Edges::DEFAULT };
    let none = Gradient::DEFAULT;
    // One, two beside each other, and two on top of each other where it fades and where it doesn't
    assert_eq!(fade_steps(top, none, &[(0.0, 100.0)], 0.0), 1);
    assert_eq!(fade_steps(top, none, &[(0.0, 20.0), (20.0, 80.0)], 0.0), 1);
    assert_eq!(fade_steps(top, none, &[(0.0, 100.0), (20.0, 80.0)], 0.0), 3);
    assert_eq!(fade_steps(top, none, &[(0.0, 100.0), (50.0, 50.0)], 0.0), 1);
    assert_eq!(fade_steps(Edges::DEFAULT, linear(WHITE, CLEAR, 0.25), &[(0.0, 100.0), (50.0, 50.0)], 0.0), 3);
    // Outside of the box nothing is left of them
    assert_eq!(fade_steps(top, none, &[(-30.0, 25.0), (-20.0, 10.0), (0.0, 100.0)], 0.0), 1);
}

#[test]
fn what_blurs_whats_behind_it_isnt_put_into_a_layer_by_a_fade() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        let glass = sized(50.0, 100.0).fade(Edges { b: 40.0, ..Edges::DEFAULT }).backdrop(8.0).bg(RED.alpha(0.5));
        ui.col(glass, |ui| ui.block(sized(50.0, 100.0).bg(BLUE)));
    });
    assert!(!ui.scene.steps.iter().any(|step| matches!(step, Step::Begin { .. })));
}

#[test]
fn a_mask_is_a_clip_with_a_gradient_for_the_node_and_all_inside() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(50.0, 50.0).mask(linear(WHITE, CLEAR, 0.0)), |ui| {
            ui.block(sized(50.0, 10.0).bg(BLUE));
            ui.block(sized(50.0, 10.0).top(20.0).bg(RED));
        });
    });
    let c = ui.scene.clips[1];
    assert_eq!((c.kind, c.data, entry(&ui, 1)[0]), (ClipKind::Mask, 1, 1.0));
    assert_eq!((ui.scene.quads[0].clip, ui.scene.quads[1].clip), (1, 1));
}

#[test]
fn glyphs_are_trimmed_by_whole_texels() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(10.0, 5.0).clip(true), |ui| ui.text("abc", style().left(0.0).top(-4.0)));
    });
    // Mono's glyphs are 5 x 7 at 0, 6 and 12, from -3 to 4
    assert_eq!(ui.scene.quads.len(), 2);
    let q = ui.scene.quads[1];
    assert_eq!((q.rect, q.c, q.clip), (rect(6.0, 0.0, 4.0, 4.0), 4 | (4 << 16), 0));
    // Behind a and its frame, and 3 further down
    assert_eq!(q.a, 8 | (4 << 16));
}

#[test]
fn opacity_goes_into_the_colors_unless_something_overlaps() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.row(style().opacity(0.5), |ui| {
            ui.block(sized(10.0, 10.0).bg(RED));
            ui.block(sized(10.0, 10.0).left(10.0).bg(RED));
        });
    });
    assert_eq!((ui.scene.steps.len(), ui.scene.quads[0].color), (1, 0x800000ff));
    paint_view(&mut ui, |ui| {
        ui.block(sized(5.0, 5.0).bg(RED));
        ui.row(sized(30.0, 30.0).opacity(0.5).left(20.0).top(20.0).bg(BLUE), |ui| {
            ui.block(sized(10.0, 10.0).left(25.0).bg(RED));
        });
        ui.block(sized(5.0, 5.0).bg(RED));
    });
    let steps = &ui.scene.steps;
    assert_eq!(steps.len(), 5);
    assert_eq!(steps[0], Step::Quads { first: 0, count: 1 });
    let Step::Begin { bounds, opacity, blur, clip, .. } = steps[1] else { panic!("{:?}", steps[1]) };
    assert_eq!((bounds, opacity, blur, clip), (rect(20.0, 20.0, 35.0, 30.0), 0.5, 0.0, 0));
    assert_eq!(steps[2], Step::Quads { first: 1, count: 2 });
    assert_eq!(steps[3], Step::End);
    assert_eq!(steps[4], Step::Quads { first: 3, count: 1 });
    assert_eq!(ui.scene.quads[1].color, BLUE_PACKED);
}

fn keep_test_view(ui: &mut Ui, inside: Color, opacity: f32) {
    paint_view(ui, |ui| {
        ui.row(sized(30.0, 30.0).opacity(opacity).bg(BLUE), |ui| ui.block(sized(10.0, 10.0).bg(inside)));
    });
}

#[test]
fn a_layer_is_kept_while_only_its_opacity_changes() {
    let mut ui = new_ui();
    keep_test_view(&mut ui, RED, 0.5);
    let first = first_keep(&ui);
    assert_ne!(first, 0);
    keep_test_view(&mut ui, RED, 0.6);
    assert_eq!(first_keep(&ui), first);
    assert!(!ui.scene.same);
    keep_test_view(&mut ui, WHITE, 0.6);
    let second = first_keep(&ui);
    assert_ne!(second, first);
    keep_test_view(&mut ui, WHITE, 0.6);
    assert_eq!(first_keep(&ui), second);
    assert!(ui.scene.same);
}

#[test]
fn a_blurred_subtree_is_a_layer_with_room_for_the_blur_and_clips_cut_the_layer() {
    let mut ui = new_ui();
    ui.scale = 2.0;
    paint_view(&mut ui, |ui| ui.block(sized(10.0, 10.0).left(50.0).top(20.0).bg(RED).blur(2.0)));
    let begin = &ui.scene.steps[0];
    assert_eq!((bounds_of(begin), blur_of(begin), clip_of(begin)), (rect(88.0, 28.0, 44.0, 44.0), 4.0, 0));
    ui.scale = 1.0;
    paint_view(&mut ui, |ui| {
        ui.col(sized(60.0, 25.0).clip(true), |ui| {
            ui.block(sized(30.0, 10.0).left(50.0).top(20.0).bg(RED).blur(2.0));
        });
    });
    assert_eq!((ui.scene.quads[0].rect, ui.scene.quads[0].clip), (rect(50.0, 20.0, 30.0, 10.0), 0));
    let begin = &ui.scene.steps[0];
    assert_eq!((bounds_of(begin), clip_of(begin)), (rect(44.0, 14.0, 22.0, 17.0), 1));
    assert_eq!(ui.scene.clips[1].rect, rect(0.0, 0.0, 60.0, 25.0));
}

#[test]
fn a_backdrop_names_a_quad_that_no_other_step_draws() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.block(sized(50.0, 50.0).bg(RED));
        ui.block(sized(20.0, 20.0).bg(BLUE.alpha(0.5)).backdrop(6.0).radius(4.0));
    });
    let steps = [
        Step::Quads { first: 0, count: 1 },
        Step::Backdrop { quad: 1, blur: 6.0, by: 0 },
        Step::Quads { first: 2, count: 1 },
    ];
    assert_eq!(ui.scene.steps, steps);
    let q = &ui.scene.quads;
    assert_eq!((q[1].rect, q[1].a), (q[2].rect, q[2].a));
}

#[test]
fn scale_makes_real_boxes_around_the_middle_for_children_too() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(40.0, 40.0).left(20.0).top(20.0).scale(0.5).radius(8.0).bg(RED), |ui| {
            ui.block(sized(20.0, 20.0).left(0.0).top(0.0).bg(BLUE));
        });
    });
    assert_eq!((ui.scene.quads[0].rect, ui.scene.quads[0].xform), (rect(30.0, 30.0, 20.0, 20.0), 0));
    assert_eq!(entry(&ui, 1), [4.0, 4.0, 4.0, 4.0]);
    assert_eq!(ui.scene.quads[1].rect, rect(30.0, 30.0, 10.0, 10.0));
}

#[test]
fn rotation_turns_clockwise_around_the_middle_and_its_inverse_undoes_it() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(60.0, 60.0).left(0.0).top(0.0).clip(true), |ui| {
            ui.block(sized(40.0, 20.0).left(20.0).top(10.0).rotate(0.25).bg(RED));
        });
    });
    let q = ui.scene.quads[0];
    assert_eq!((q.rect, q.xform), (rect(20.0, 10.0, 40.0, 20.0), 1));
    let m = ui.scene.xforms[1];
    // The top left goes to the top right: 50, 0
    assert!((m.a * 20.0 + m.c * 10.0 + m.tx - 50.0).abs() < 0.001);
    assert!((m.b * 20.0 + m.d * 10.0 + m.ty - 0.0).abs() < 0.001);
    assert!((m.ia * m.a + m.ic * m.b - 1.0).abs() < 0.001 && (m.ia * m.c + m.ic * m.d).abs() < 0.001);
    assert!((m.ib * m.a + m.id * m.b).abs() < 0.001 && (m.ib * m.c + m.id * m.d - 1.0).abs() < 0.001);
    // The clip around it is in the window's space
    let c = ui.scene.clips[1];
    assert_eq!((q.clip, c.rect, c.xform), (1, rect(0.0, 0.0, 60.0, 60.0), 0));
}

#[test]
fn whats_off_screen_isnt_written_turned_or_not() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.block(sized(40.0, 20.0).left(300.0).bg(RED).radius(3.0));
        ui.block(sized(40.0, 20.0).left(300.0).bg(RED).rotate(0.1));
        ui.text("abc", style().top(150.0));
        ui.col(sized(40.0, 20.0).bg(RED).opacity(0.0), |ui| {
            ui.block(sized(40.0, 20.0).bg(RED));
            ui.block(sized(40.0, 20.0).bg(RED).place(Place::Below));
        });
    });
    assert!(ui.scene.quads.is_empty() && ui.scene.steps.is_empty());
}

#[test]
fn a_popover_shows_when_what_it_belongs_to_is_scrolled_away() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        ui.col(sized(50.0, 50.0).clip(true), |ui| {
            ui.col(sized(50.0, 20.0).top(80.0).clip(true), |ui| {
                ui.block(sized(20.0, 5.0).bg(BLUE));
                ui.block(sized(20.0, 5.0).bg(RED).place(Place::Below));
            });
        });
    });
    assert_eq!(ui.scene.quads.len(), 1);
    assert_eq!(ui.scene.quads[0].rect, rect(0.0, 80.0, 20.0, 5.0));
}

fn same_test_view(ui: &mut Ui, text: &str, shade: Color) {
    paint_view(ui, |ui| {
        ui.col(sized(90.0, 50.0).bg(shade).radius(5.0).opacity(0.5), |ui| ui.text(text, style()));
    });
}

#[test]
fn a_scene_says_when_its_the_same_as_the_last_one() {
    let mut ui = new_ui();
    same_test_view(&mut ui, "abc", RED);
    assert!(!ui.scene.same && ui.scene.atlas.len() == 3);
    same_test_view(&mut ui, "abc", RED);
    assert!(ui.scene.same && ui.scene.atlas.is_empty());
    same_test_view(&mut ui, "ab", RED);
    assert!(!ui.scene.same && ui.scene.quads.len() == 3);
    same_test_view(&mut ui, "ab", RED);
    assert!(ui.scene.same);
    same_test_view(&mut ui, "ab", BLUE);
    assert!(!ui.scene.same);
    ui.resend();
    same_test_view(&mut ui, "ab", BLUE);
    assert!(!ui.scene.same && ui.scene.atlas.len() == 2);
}

#[test]
fn a_layer_with_nothing_in_it_doesnt_make_scenes_differ() {
    let mut ui = new_ui();
    for i in 0..2 {
        paint_view(&mut ui, |ui| {
            ui.block(sized(10.0, 10.0).bg(RED));
            ui.row(sized(30.0, 30.0).blur(4.0), |ui| ui.block(sized(10.0, 10.0)));
        });
        assert_eq!((ui.scene.steps.len(), ui.scene.same), (1, i == 1));
    }
}

#[test]
fn glyphs_that_werent_sent_wait_for_the_next_render() {
    let mut ui = new_ui();
    same_test_view(&mut ui, "ab", RED);
    paint(&mut ui);
    assert!(ui.scene.atlas.len() == 2 && !ui.scene.same);
    ui.sent();
    paint(&mut ui);
    assert!(ui.scene.atlas.is_empty() && ui.scene.same);
}

#[test]
fn a_change_that_was_never_drawn_isnt_forgotten_by_painting_again() {
    let mut ui = new_ui();
    same_test_view(&mut ui, "", RED);
    assert!(!ui.scene.same);
    paint(&mut ui);
    assert!(!ui.scene.same);
    ui.sent();
    paint(&mut ui);
    assert!(ui.scene.same);
}

#[test]
fn a_fourth_rounded_clip_inside_three_others_cuts_straight() {
    let mut ui = new_ui();
    let round = |size: f32| sized(size, size).radius(5.0).clip(true);
    paint_view(&mut ui, |ui| {
        ui.col(round(50.0), |ui| {
            ui.col(round(48.0), |ui| {
                ui.col(round(46.0), |ui| {
                    ui.col(round(44.0), |ui| ui.block(sized(60.0, 60.0).bg(RED)));
                });
            });
        });
    });
    let q = ui.scene.quads[0];
    assert_eq!((ui.scene.quads.len(), q.rect), (1, rect(0.0, 0.0, 44.0, 44.0)));
    let mut c = q.clip;
    let mut depth = 0;
    while c != 0 {
        c = ui.scene.clips[c as usize].parent;
        depth += 1;
    }
    assert_eq!(depth, 3);
}

#[test]
fn a_blurred_picture_in_an_outline_is_cut_to_the_outline() {
    let mut ui = new_ui();
    let pic = ui.images.add(1, 1, vec![0; 4], Keeping::DEFAULT);
    paint_view(&mut ui, |ui| {
        let o = ui.outline(|s| s.oval(Edges::DEFAULT, join()));
        ui.block(sized(20.0, 20.0).outline(o).image(pic).left(50.0).top(30.0).blur(2.0));
    });
    assert_eq!(ui.scene.quads.len(), 1);
    assert_eq!(ui.scene.quads[0].rect, rect(43.0, 23.0, 34.0, 34.0));
    assert_eq!(clip_of(&ui.scene.steps[0]), 1);
    let c = ui.scene.clips[1];
    assert_eq!((c.kind, c.radii.tl, c.rect), (ClipKind::Sdf, 1.0, rect(50.0, 30.0, 20.0, 20.0)));
    assert_eq!(entry(&ui, c.data + 1), [60.0, 40.0, 10.0, 10.0]);
    assert_eq!(entry(&ui, c.data)[0], 3.0);
}

#[test]
fn glyphs_come_in_steps_while_the_scale_animates() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| ui.text("a", style().scale(0.9)));
    let k = ui.nodes[1].kept as usize;
    ui.kept[k].moving = true;
    ui.kept[k].channels.to[NOW_SCALE] = 1.0;
    ui.kept[k].channels.now[NOW_SCALE] = 0.95;
    ui.sent();
    paint(&mut ui);
    // 9.5 px is nearest to 2^(13/4) = 9.51
    assert_eq!(ui.scene.atlas.len(), 1);
    ui.kept[k].channels.now[NOW_SCALE] = 0.98;
    ui.sent();
    paint(&mut ui);
    assert!(ui.scene.atlas.is_empty());
    let q = ui.scene.quads[0];
    // Mono makes 4 x 6 of 9.5, drawn 9.8 / 9.5 larger
    assert_eq!(q.c, 4 | (6 << 16));
    assert!((q.rect.w - 4.0 * 9.8 / 9.5).abs() < 0.001);
}

#[test]
fn huge_glyphs_are_made_smaller_than_they_are_shown() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| ui.text("a", style().size(1000.0)));
    assert_eq!((ui.scene.atlas.len(), ui.scene.atlas[0].w), (1, 162));
    assert!((ui.scene.quads[0].rect.w - 500.0).abs() < 0.01);
}

#[test]
fn pictures_are_cut_fitted_and_go_on_outside_their_edges() {
    let mut ui = new_ui();
    let pic = ui.images.add(2, 1, vec![0; 8], Keeping::DEFAULT);
    paint_view(&mut ui, |ui| {
        let shown = || sized(40.0, 40.0).image(pic);
        ui.block(shown().radius(4.0).bg(BLUE));
        ui.block(shown().radius(4.0).fit(Fit::Contain));
        ui.block(shown().fit(Fit::Contain).beyond(Beyond::Repeat).silhouette(true).fg(RED));
        ui.image(pic, style().h(10.0));
    });
    assert!(ui.scene.images.len() == 1 && ui.images.changes.is_empty());
    let q = &ui.scene.quads;
    // 80 x 40 to cover it, so the middle half is shown
    assert_eq!((q[0].shape, q[1].shape), (Shape::Box, Shape::Image));
    assert_eq!((q[1].b, q[1].color, q[1].flags), (pic.n, 0xffffffff, 0));
    assert_eq!(entry(&ui, q[1].c), [0.25, 0.0, 0.5, 1.0]);
    assert!(q[1].a == q[0].a && q[1].a != 0);
    assert_eq!((q[2].rect, q[2].a), (rect(0.0, 10.0, 40.0, 20.0), 0));
    assert_eq!(entry(&ui, q[2].c), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(q[3].rect, rect(0.0, 0.0, 40.0, 40.0));
    assert_eq!(entry(&ui, q[3].c), [0.0, -0.5, 1.0, 2.0]);
    assert_eq!((q[3].flags, q[3].color), (4 | 8, RED_PACKED));
    assert_eq!(ui.nodes[4].style.aspect, 2.0);
}

#[test]
fn a_picture_keeps_its_round_corners_at_every_size_on_the_way_to_another() {
    let mut ui = new_ui();
    let pic = ui.images.add(320, 200, vec![0; 320 * 200 * 4], Keeping::DEFAULT);
    for i in 0..400 {
        let grow = 1.0 + i as f32 * 0.35 / 400.0;
        paint_view(&mut ui, |ui| {
            let shown = || sized(128.0 * grow, 80.0 * grow).image(pic).left(31.3).top(11.7).radius(16.0);
            ui.block(shown());
            ui.block(shown().blur(2.0));
        });
        let q = ui.scene.quads[0];
        assert!(q.shape == Shape::Image && q.a != 0);
        assert_eq!(entry(&ui, q.a)[0], 16.0);
        assert_eq!(ui.scene.clips[1].radii, corners(16.0));
    }
}

#[test]
fn a_picture_that_leaves_thin_bars_is_cut_by_the_corners_of_its_box() {
    let mut ui = new_ui();
    let pic = ui.images.add(2, 1, vec![0; 8], Keeping::DEFAULT);
    // 2 free above and below, where the corners are 8
    paint_view(&mut ui, |ui| ui.block(sized(40.0, 24.0).image(pic).radius(8.0).fit(Fit::Contain)));
    let q = ui.scene.quads[0];
    assert_eq!((q.rect, q.flags), (rect(0.0, 0.0, 40.0, 24.0), 0));
    assert_ne!(q.a, 0);
    assert_eq!(entry(&ui, q.c), [0.0, -0.1, 1.0, 1.2]);
}

#[test]
fn a_blurred_picture_goes_on_outside_and_the_layer_is_cut_to_the_box() {
    let mut ui = new_ui();
    let pic = ui.images.add(1, 1, vec![0; 4], Keeping::DEFAULT);
    paint_view(&mut ui, |ui| ui.block(sized(20.0, 20.0).image(pic).left(50.0).top(30.0).radius(5.0).blur(2.0)));
    let q = ui.scene.quads[0];
    // 3 * 2 + 1 further on every side, clamped
    assert_eq!((q.rect, q.flags, q.a), (rect(43.0, 23.0, 34.0, 34.0), 2, 0));
    assert_eq!(clip_of(&ui.scene.steps[0]), 1);
    let c = ui.scene.clips[1];
    assert_eq!((c.rect, c.radii), (rect(50.0, 30.0, 20.0, 20.0), corners(5.0)));
}

#[test]
fn a_blur_that_stays_inside_gets_nothing_from_outside_of_the_box_and_is_cut_to_its_shape() {
    let mut ui = new_ui();
    let blurred = || sized(20.0, 20.0).left(50.0).top(30.0).bg(RED).blur(2.0).blur_inside(true);
    paint_view(&mut ui, |ui| ui.block(blurred().radius(5.0)));
    // The box has its corners in the layer, as the layer is cut to the round ones
    let area = rect(50.0, 30.0, 20.0, 20.0);
    assert_eq!((ui.scene.quads[0].rect, ui.scene.quads[0].a), (area, 0));
    let begin = &ui.scene.steps[0];
    assert_eq!((bounds_of(begin), clip_of(begin)), (area, 1));
    assert_eq!((ui.scene.clips[1].rect, ui.scene.clips[1].radii), (area, corners(5.0)));
    // Turned, its edges aren't those of a layer
    paint_view(&mut ui, |ui| ui.block(blurred().rotate(0.1)));
    assert!(bounds_of(&ui.scene.steps[0]).w > 24.0);
}

#[test]
fn an_outline_gives_fill_border_shadow_and_clip_its_shape() {
    let mut ui = new_ui();
    paint_view(&mut ui, |ui| {
        let ticket = ui.outline(|s| {
            s.fill(8.0, join());
            s.from(From::Right, |s| s.cut_circle(vec2(-2.0, 1.0), 6.0, SdfJoin { smooth: 1.0, ..join() }));
        });
        let look = sized(60.0, 40.0).outline(ticket).left(10.0).top(20.0).bg(RED).border(1.0).border_color(BLUE);
        ui.col(look.clip(true).shadow(shadow().color(BLACK).y(3.0).blur(4.0)), |ui| {
            ui.block(sized(10.0, 10.0).left(5.0).bg(BLUE));
        });
    });
    let q = &ui.scene.quads;
    assert_eq!(q.len(), 2);
    assert_eq!((q[0].shape, q[1].shape), (Shape::Layers, Shape::Box));
    // The box: middle 40, 40 and half size 30 x 20. The notch: 2 left of and 1 below the middle of the right side.
    assert_eq!((q[0].a, q[0].b, q[0].c), (7, 10, 3));
    assert_eq!(entry(&ui, 7), [0.0, 1.0, 2.0, 0.0]);
    assert_eq!(entry(&ui, 1), [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(entry(&ui, 2), [40.0, 40.0, 30.0, 20.0]);
    assert_eq!(entry(&ui, 3)[0], 8.0);
    assert_eq!(entry(&ui, 4), [0.0, 1.0, 1.0, 0.0]);
    assert_eq!(entry(&ui, 5), [68.0, 41.0, 6.0, 0.0]);
    // The shadow, the fill and the border
    assert_eq!(entry(&ui, 10)[0], 1.0);
    assert_eq!(entry(&ui, 12), [0.0, 3.0, 2.0, 0.0]);
    assert_eq!(entry(&ui, 14)[0], 0.0);
    assert_eq!(entry(&ui, 15), [1.0, 0.0, 0.0, 1.0]);
    // 3 further down, 3 * 2 + 1 more around
    assert_eq!(q[0].rect, rect(3.0, 16.0, 74.0, 54.0));
    assert_eq!(entry(&ui, 18)[0], 3.0);
    assert_eq!(entry(&ui, 19), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(entry(&ui, 21), [1.0, 1.0, 1.0, 1.0]);
    let c = ui.scene.clips[q[1].clip as usize];
    assert_eq!((c.kind, c.data, c.radii.tl, c.radii.tr), (ClipKind::Sdf, 1, 2.0, 1.0));
}

#[test]
fn an_outline_has_corners_of_its_own_and_room_for_a_node_inside() {
    let mut ui = new_ui();
    for there in [true, false] {
        paint_view(&mut ui, |ui| {
            let cut = ui.outline(|s| {
                let own = Corners { tl: 4.0, br: 30.0, ..Corners::DEFAULT };
                s.fill(0.0, SdfJoin { corners: Some(own), ..join() });
                s.child("dot", |s| {
                    s.cut_oval(edges(-3.0), join());
                    s.from(From::Right, |s| s.cut_line(vec2(0.0, 0.0), vec2(5.0, 0.0), 2.0, join()));
                });
            });
            ui.stack(sized(60.0, 40.0).key("face").outline(cut).left(10.0).top(20.0).bg(RED), |ui| {
                // Also with another id
                ui.each(7, |ui| {
                    if there {
                        let dot = sized(8.0, 10.0).key("dot").place(Place::Absolute);
                        ui.block(dot.left(50.0).top(30.0).bg(BLUE));
                    }
                });
            });
        });
        let q = ui.scene.quads[0];
        // With one box left it's a rounded box and no operations
        assert_eq!(q.shape, Shape::Layers);
        assert_eq!(entry(&ui, q.a)[2], if there { 3.0 } else { 0.0 });
        // Radii that don't fit get smaller together: 30 of 40 do
        assert_eq!(entry(&ui, 3), [4.0, 0.0, 30.0, 0.0]);
        if there {
            // The dot is from 60, 50 to 68, 60, its middle at 64, 55
            assert_eq!(entry(&ui, 4), [3.0, 1.0, 0.0, 0.0]);
            assert_eq!(entry(&ui, 5), [64.0, 55.0, 7.0, 8.0]);
            assert_eq!(entry(&ui, 8), [68.0, 55.0, 73.0, 55.0]);
            let n = ui.find_node(id_of(ui.nodes[0].id, b"face"));
            assert!(ui.inside_outline(n, vec2(30.0, 40.0)));
            assert!(!ui.inside_outline(n, vec2(64.0, 55.0)));
            assert!(!ui.inside_outline(n, vec2(66.0, 58.0)));
            assert!(ui.inside_outline(n, vec2(69.0, 21.0)));
            assert!(!ui.inside_outline(n, vec2(10.5, 20.5)));
        }
    }
}

#[test]
fn a_blur_grows_with_the_distance_from_a_neighbor_a_side_or_the_box_itself() {
    let mut ui = new_ui();
    ui.scale = 2.0;
    paint_view(&mut ui, |ui| {
        let near = ui.outline(|s| s.beside("picture", |s| s.fill(4.0, join())));
        ui.block(sized(100.0, 80.0).bg(RED).blur(6.0).blur_by(BlurBy { from: near, reach: 50.0 }));
        ui.block(sized(20.0, 10.0).key("picture").left(30.0).top(20.0).bg(BLUE));
    });
    let Step::Begin { blur, by, .. } = ui.scene.steps[0] else { panic!("{:?}", ui.scene.steps[0]) };
    assert!(blur == 12.0 && by > 0);
    let e = entry(&ui, by);
    // One operation, not turned, at its strongest 100 pixels away
    assert_eq!(e[1..], [1.0, 0.0, 100.0]);
    let op = e[0] as u32;
    assert_eq!(entry(&ui, op)[0], 1.0);
    assert_eq!(entry(&ui, op + 1), [80.0, 50.0, 20.0, 10.0]);
    assert_eq!(entry(&ui, op + 2), [8.0, 8.0, 8.0, 8.0]);

    ui.scale = 1.0;
    paint_view(&mut ui, |ui| {
        let below = ui.outline(|s| s.beyond(Edge::Bottom, 0.0, join()));
        ui.block(sized(100.0, 40.0).backdrop(9.0).blur_by(BlurBy { from: below, reach: 40.0 }));
        let own = BlurBy { reach: -10.0, ..BlurBy::DEFAULT };
        ui.block(sized(60.0, 40.0).backdrop(9.0).radius(7.0).blur_by(own));
    });
    let (_, by) = backdrop_of(&ui.scene.steps[0]);
    let half = entry(&ui, entry(&ui, by)[0] as u32 + 1);
    // Its upper edge is the lower one of the box, and it goes on far to all other sides
    assert_eq!((half[1] - half[3], half[0]), (40.0, 50.0));
    assert!(half[2] > 10000.0 && half[3] > 10000.0);
    let (quad, by) = backdrop_of(&ui.scene.steps[1]);
    let own = entry(&ui, by);
    assert_eq!((own[1], own[3]), (1.0, -10.0));
    let r = ui.scene.quads[quad as usize].rect;
    assert_eq!((r.w, r.h), (60.0, 40.0));
    assert_eq!(entry(&ui, own[0] as u32 + 1), [r.x + 30.0, r.y + 20.0, 30.0, 20.0]);
    assert_eq!(entry(&ui, own[0] as u32 + 2), [7.0, 7.0, 7.0, 7.0]);
}

#[test]
fn a_layer_is_kept_while_only_the_shape_its_blur_grows_from_moves() {
    let mut ui = new_ui();
    let keeps = [10.0, 10.0, 25.0, 40.0].map(|x: f32| {
        paint_view(&mut ui, |ui| {
            let near = ui.outline(|s| s.beside("picture", |s| s.fill(0.0, join())));
            ui.block(sized(100.0, 80.0).bg(RED).blur(6.0).blur_by(BlurBy { from: near, reach: 50.0 }));
            let picture = sized(20.0, 10.0).key("picture").left(x).top(20.0).bg(BLUE);
            ui.block(picture.layout_motion(Motion::None));
        });
        first_keep(&ui)
    });
    assert_ne!(keeps[0], 0);
    assert_eq!(keeps, [keeps[0]; 4]);
    assert!(!ui.scene.same);
}
