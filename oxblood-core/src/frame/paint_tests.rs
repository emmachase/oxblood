//! Whole frames without a window: declared, laid out, moved, reached by the pointer and painted.

use crate::{test_support::*, *};

/// The first quad with a color, or an empty one.
fn quad_of(ui: &Ui, color: u32) -> Quad {
    ui.scene.quads.iter().find(|q| q.color == color).copied().unwrap_or(Quad::new(Rect::DEFAULT))
}

/// Where a point of a quad is in the window.
fn painted_at(ui: &Ui, q: Quad, at: Vec2) -> Vec2 {
    if q.xform == 0 {
        return at;
    }
    let m = ui.scene.xforms[q.xform as usize];
    vec2(m.a * at.x + m.c * at.y + m.tx, m.b * at.x + m.d * at.y + m.ty)
}

fn press_on(at: Vec2) -> Vec<Event> {
    vec![Event::Move(at), Event::Down { at, button: MouseButton::Left, clicks: 1, mods: Mods::DEFAULT }]
}

fn release_on(at: Vec2) -> Vec<Event> {
    vec![Event::Up { at, button: MouseButton::Left, mods: Mods::DEFAULT }]
}

fn switch_view(ui: &mut Ui, on: &mut bool) {
    ui.col(style().pad(10.0).gap(10.0), |ui| {
        ui.row(style().key("switch").w(50.0).h(20.0).bg(BLUE).pressable(true), |ui| {
            if ui.clicked() {
                *on = !*on;
            }
            ui.text("go", style().fg(WHITE));
        });
        let x = if *on { 41.0 } else { 0.0 };
        ui.block(style().key("knob").w(20.0).h(20.0).bg(RED).x(x).motion(TENTH));
    });
}

#[test]
fn a_press_found_by_its_place_in_the_scene_moves_something_and_then_all_is_still() {
    let mut ui = play_window();
    let mut on = false;
    play_frame(&mut ui, Vec::new(), 0.0, |ui| switch_view(ui, &mut on));
    let button = quad_of(&ui, BLUE_PACKED);
    assert_eq!(button.rect, rect(10.0, 10.0, 50.0, 20.0));
    assert_eq!(quad_of(&ui, RED_PACKED).rect, rect(10.0, 40.0, 20.0, 20.0));
    // The button, two letters in it, the knob
    assert_eq!(ui.scene.quads.len(), 4);
    assert!(ui.scene.quads[1].shape == Shape::Glyph && ui.scene.quads[1].rect.x == 10.0);
    ui.sent();

    let at = button.rect.center();
    play_frame(&mut ui, press_on(at), 0.02, |ui| switch_view(ui, &mut on));
    assert!(!on);
    ui.sent();
    // The click counts in the frame it happens in. That one takes the first step too.
    play_frame(&mut ui, release_on(at), 0.04, |ui| switch_view(ui, &mut on));
    assert!(on && ui.awake);
    ui.sent();
    play_frame(&mut ui, Vec::new(), 0.06, |ui| switch_view(ui, &mut on));
    let first = quad_of(&ui, RED_PACKED).rect;
    assert!(!ui.scene.same && ui.awake);
    ui.sent();
    play_frame(&mut ui, Vec::new(), 0.08, |ui| switch_view(ui, &mut on));
    let second = quad_of(&ui, RED_PACKED).rect;
    // A fifth of the way in each frame, and between pixels
    assert!((second.x - first.x - 8.2).abs() < 0.01 && first.x > 10.0 && second.x < 51.0 && second.x.fract() != 0.0);
    assert!(second.y == 40.0 && second.w == 20.0);
    assert_eq!(quad_of(&ui, BLUE_PACKED).rect, button.rect);
    ui.sent();
    for i in 0..6 {
        play_frame(&mut ui, Vec::new(), 0.1 + f64::from(i) * 0.02, |ui| switch_view(ui, &mut on));
        if i < 5 {
            ui.sent();
        }
    }
    assert_eq!(quad_of(&ui, RED_PACKED).rect, rect(51.0, 40.0, 20.0, 20.0));
    assert!(ui.scene.same && !ui.awake);
}

fn turned_view(ui: &mut Ui, clicks: &mut u32, at: &mut Vec2) {
    let inside = || style().place(Place::Absolute);
    ui.col(inside().left(50.0).top(10.0).w(100.0).h(80.0).scale(0.5).clip(true), |ui| {
        ui.block(inside().key("still").left(0.0).top(0.0).w(10.0).h(10.0).bg(BLUE));
        let turned = inside().key("turned").left(40.0).top(30.0).w(50.0).h(20.0).scale(0.8).rotate(0.25);
        ui.row(turned.bg(RED).pressable(true), |ui| {
            if ui.clicked() {
                *clicks += 1;
                *at = ui.at();
            }
        });
    });
}

#[test]
fn a_turned_and_scaled_button_in_a_scaled_parent_is_pressed_where_its_painted() {
    let mut ui = play_window();
    let mut clicks = 0;
    let mut at = Vec2::DEFAULT;
    play_frame(&mut ui, Vec::new(), 0.0, |ui| turned_view(ui, &mut clicks, &mut at));
    let q = quad_of(&ui, RED_PACKED);
    // The parent's middle is 100, 50 and the button's 115, 50, so half as far. It's 50 * 0.5 * 0.8 wide.
    let expected = rect(97.5, 46.0, 20.0, 8.0);
    assert!(q.rect == expected || q.rect == snap_rect(expected));
    assert_ne!(q.xform, 0);
    // 2 px in from its left end is above its middle now, where nothing would be without the turn
    let near_end = painted_at(&ui, q, vec2(q.rect.x + 2.0, 50.0));
    assert!((near_end.x - 107.5).abs() < 0.6 && (near_end.y - 42.0).abs() < 0.6);
    play_frame(&mut ui, press_on(near_end), 0.02, |ui| turned_view(ui, &mut clicks, &mut at));
    play_frame(&mut ui, release_on(near_end), 0.04, |ui| turned_view(ui, &mut clicks, &mut at));
    // 2 px are 5 points at 0.5 * 0.8, and it's 10 points down to the middle
    assert!(clicks == 1 && (at.x - 5.0).abs() < 1.5 && (at.y - 10.0).abs() < 1.5);
    // In the button's box if it was neither turned nor scaled
    let beside = vec2(93.0, 50.0);
    play_frame(&mut ui, press_on(beside), 1.0, |ui| turned_view(ui, &mut clicks, &mut at));
    play_frame(&mut ui, release_on(beside), 1.02, |ui| turned_view(ui, &mut clicks, &mut at));
    assert_eq!(clicks, 1);
    // What the parent cuts off can't be pressed
    assert!(node_at(&ui, vec2(74.0, 32.0)) == 0 && node_at(&ui, vec2(76.0, 31.0)) == 2);
}

#[test]
fn a_canvas_is_drawn_again_in_the_same_frame_when_layout_gave_it_another_size() {
    let mut ui = play_window();
    let mut sizes = Vec::new();
    for i in 0..2 {
        play_frame(&mut ui, Vec::new(), f64::from(i), |ui| {
            ui.canvas(style().keep(1).w(Len::Fill).h(30.0), |p| {
                sizes.push(p.size);
                p.rect(rect(0.0, 0.0, p.size.x, p.size.y), Ink::DEFAULT.color(RED));
            });
        });
    }
    // The first guess is from the style, and the second frame keeps what's there
    assert!(sizes.len() == 2 && sizes[1] == vec2(200.0, 30.0));
    assert_eq!(ui.scene.quads[0].rect, rect(0.0, 0.0, 200.0, 30.0));
}

#[test]
fn a_canvas_with_an_outline_is_still_painted_while_it_leaves() {
    let mut ui = play_window();
    for i in 0..5 {
        play_frame(&mut ui, Vec::new(), f64::from(i) * 0.04, |ui| {
            ui.canvas(style().key("new").w(20.0).h(20.0), |p| {
                p.path(Ink::DEFAULT.color(BLUE), |d| d.svg("M0 0H5V5z"));
            });
            if i == 0 {
                let o = ui.outline(|s| s.fill(3.0, SdfJoin::DEFAULT));
                let leaving = style().outline(o).bg(WHITE).w(50.0).h(50.0).motion(TENTH).exit(look().opacity(0.0));
                ui.canvas(leaving, |p| p.path(Ink::DEFAULT.color(RED), |d| d.svg("M0 0L9 9H0z")));
            }
        });
        let paths = ui.scene.quads.iter().filter(|q| q.shape == Shape::Path).count();
        assert_eq!(paths, if i < 3 { 2 } else { 1 });
        if i == 1 || i == 2 {
            assert!(ui.outlines.len() == 1 && ui.brush.pool.ops.len() == 8);
        }
    }
}

#[test]
fn whats_selected_has_the_accent_color_under_it() {
    let mut ui = play_window();
    let events = [Vec::new(), press_on(vec2(7.0, 5.0)), vec![Event::Move(vec2(19.0, 5.0))]];
    for (i, events) in events.into_iter().enumerate() {
        play_frame(&mut ui, events, i as f64, |ui| ui.text("abcdef", style().selectable(true).fg(RED)));
    }
    // From b to c
    let q = &ui.scene.quads[0];
    assert!(q.shape == Shape::Box && q.rect.x == 6.0 && q.rect.w == 12.0);
    assert_eq!(q.color, ui.theme.accent.alpha(SELECTION_ALPHA).pack());
    assert_eq!(ui.scene.quads.len(), 7);
}
