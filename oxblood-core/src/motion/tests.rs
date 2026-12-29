use std::rc::Rc;

use crate::{test_support::*, *};

const DEFAULT: Motion = Motion::Default;

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// A frame with one box "a" at `r`.
fn one_box(ui: &mut Ui, dt: f32, r: Rect, motion: Motion) -> Kept {
    after(ui, dt);
    let n = box_at(ui, r, style().key("a").motion(motion));
    run_motion(ui);
    kept_of(ui, n)
}

#[test]
fn a_new_node_is_in_its_place_at_once_and_a_new_place_is_reached_by_moving() {
    let mut ui = mono();
    assert_eq!(one_box(&mut ui, 0.0, rect(10.0, 0.0, 50.0, 20.0), DEFAULT).shown, rect(10.0, 0.0, 50.0, 20.0));
    assert!(!ui.awake && !ui.unsettled);
    let k = one_box(&mut ui, 0.016, rect(110.0, 0.0, 50.0, 20.0), DEFAULT);
    assert!(k.shown.x > 10.0 && k.shown.x < 60.0 && k.moving && ui.awake && ui.unsettled);
}

#[test]
fn a_critical_spring_on_a_node_is_where_the_formula_says() {
    let mut ui = mono();
    let slow = Motion::Spring { response: std::f32::consts::TAU, bounce: 0.0 };
    one_box(&mut ui, 0.0, rect(0.0, 0.0, 1.0, 1.0), slow);
    let k = one_box(&mut ui, 1.0, rect(100.0, 0.0, 1.0, 1.0), slow);
    // 2/e of the way is left after a second, and the speed is t*e^-t
    assert!(near(k.shown.x, 26.4241, 0.001) && near(k.channels.speed[0], 36.7879, 0.001));
}

#[test]
fn a_new_target_halfway_keeps_position_and_speed() {
    let overdamped = Motion::Spring { response: 0.4, bounce: -0.4 };
    for motion in [SMOOTH, BOUNCY, overdamped, EASY] {
        let mut ui = mono();
        one_box(&mut ui, 0.0, rect(0.0, 0.0, 9.0, 9.0), motion);
        one_box(&mut ui, 0.05, rect(100.0, 0.0, 9.0, 9.0), motion);
        let before = one_box(&mut ui, 0.05, rect(100.0, 0.0, 9.0, 9.0), motion);
        assert!(before.channels.speed[0] > 50.0);
        // The other way, a tenth of a millisecond later
        let turned = one_box(&mut ui, 0.0001, rect(-300.0, 0.0, 9.0, 9.0), motion);
        assert!(near(turned.shown.x, before.shown.x + before.channels.speed[0] * 0.0001, 0.01));
        assert!(near(turned.channels.speed[0], before.channels.speed[0], 40.0));
        let mut k = turned;
        for _ in 0..200 {
            k = one_box(&mut ui, 0.02, rect(-300.0, 0.0, 9.0, 9.0), motion);
        }
        assert!(k.shown.x == -300.0 && !k.moving && !ui.awake);
    }
}

#[test]
fn one_step_of_100_ms_equals_ten_of_10_ms_for_places_and_colors() {
    for motion in [SMOOTH, BOUNCY, EASY] {
        let mut long = mono();
        let mut short = mono();
        for i in 0..11 {
            let to = if i == 0 { 0.0 } else { 200.0 };
            let bg = if i == 0 { rgb(0x102030) } else { rgb(0xf0a010) };
            if i < 2 {
                after(&mut long, if i == 0 { 0.0 } else { 0.1 });
                box_at(&mut long, rect(to, 0.0, 9.0, 9.0), style().key("a").bg(bg).motion(motion));
                run_motion(&mut long);
            }
            after(&mut short, if i == 0 { 0.0 } else { 0.01 });
            box_at(&mut short, rect(to, 0.0, 9.0, 9.0), style().key("a").bg(bg).motion(motion));
            run_motion(&mut short);
        }
        let a = kept_of(&long, 1);
        let b = kept_of(&short, 1);
        assert!(a.moving && a.shown.x > 5.0 && near(a.shown.x, b.shown.x, 0.01));
        assert!(near(a.channels.speed[0], b.channels.speed[0], 0.2));
        for c in 10..14 {
            assert!(near(a.channels.now[c], b.channels.now[c], 0.0005));
        }
    }
}

#[test]
fn whats_inside_a_moving_node_moves_with_it_not_twice() {
    let mut ui = mono();
    for i in 0..6 {
        after(&mut ui, if i == 0 { 0.0 } else { 0.03 });
        let to = if i == 0 { 0.0 } else { 100.0 };
        let outer = ui.start(style().key("outer"));
        ui.nodes[outer as usize].rect = rect(to, 0.0, 80.0, 80.0);
        let inner = box_at(&mut ui, rect(20.0, 5.0, 10.0, 10.0), style().key("inner"));
        // This one's place changes by as much the other way, so in the window it stays
        let fixed = box_at(&mut ui, rect(50.0 - to, 5.0, 10.0, 10.0), style().key("fixed"));
        ui.shut();
        run_motion(&mut ui);
        let gap = kept_of(&ui, inner).shown.x - kept_of(&ui, outer).shown.x;
        assert!(near(gap, 20.0, 0.0001) && !kept_of(&ui, inner).moving);
        assert!(near(kept_of(&ui, fixed).shown.x, 50.0, 0.001));
    }
}

/// A frame with a panel that has a row "a" with a text in it, between two others.
fn list_frame(ui: &mut Ui, dt: f32, with: bool) {
    after(ui, dt);
    let panel = ui.start(style().key("panel"));
    ui.nodes[panel as usize].rect = rect(100.0, 0.0, 200.0, 200.0);
    box_at(ui, rect(0.0, 0.0, 200.0, 20.0), style().key("first"));
    if with {
        let a = ui.start(style().key("a").pressable(true).exit(look().opacity(0.0).x(30.0)));
        ui.nodes[a as usize].rect = rect(0.0, 20.0, 200.0, 20.0);
        ui.text("Hello", style());
        ui.shut();
    }
    box_at(ui, rect(0.0, if with { 40.0 } else { 20.0 }, 200.0, 20.0), style().key("last"));
    ui.shut();
    run_motion(ui);
}

/// Where the row "a" of the panel is in [`Ui::kept`].
fn find_row(ui: &Ui) -> Option<usize> {
    let window = id_of(0, b"window");
    ui.index.get(&id_of(id_of(window, b"panel"), b"a")).map(|&k| k as usize)
}

#[test]
fn a_node_with_an_exit_stays_until_its_over_with_whats_in_it() {
    let mut ui = mono();
    list_frame(&mut ui, 0.0, true);
    list_frame(&mut ui, 0.016, false);
    let k = find_row(&ui).unwrap();
    // window, panel, first, last, then the ghost and its text
    assert!(ui.nodes.len() == 6 && ui.kept[k].leaving && ui.kept[k].node == NIL && ui.unsettled);
    let ghost = &ui.nodes[4];
    assert!(ghost.kept as usize == k && ghost.parent == 1 && ghost.style.ghost && !ghost.style.pressable);
    assert!(ghost.style.place == Place::Absolute && ghost.style.top == 20.0);
    assert!(matches!(ghost.style.w, Len::Px(200.0)));
    assert!(ui.kept[k].shown.y == 20.0 && ui.kept[k].shown.x > 100.0 && ui.kept[k].look().opacity < 1.0);
    let text = &ui.nodes[5];
    assert!(&ui.text_pool[text.text_from as usize..text.text_to as usize] == "Hello" && text.style.ghost);
    // Behind its siblings, which is above them
    arrange(&mut ui);
    assert!(ui.order == [0, 1, 2, 3, 4, 5] && ui.nodes[1].last == 4 && ui.nodes[3].next == 4);
    let mut frames = 0;
    while ui.unsettled && frames < 200 {
        list_frame(&mut ui, 0.016, false);
        frames += 1;
    }
    assert!(frames > 5 && frames < 60 && ui.nodes.len() == 4 && find_row(&ui).is_none());
    assert!(ui.motions.free.len() == 2 && ui.kept.len() == 6);
    // The free places are used again
    list_frame(&mut ui, 0.016, true);
    assert!(ui.kept.len() == 6 && ui.motions.free.is_empty());
    for n in &ui.nodes {
        assert_eq!(ui.index.get(&n.id), Some(&n.kept));
    }
}

#[test]
fn a_node_that_returns_while_it_leaves_goes_on_from_where_it_is() {
    let mut ui = mono();
    list_frame(&mut ui, 0.0, true);
    for _ in 0..4 {
        list_frame(&mut ui, 0.016, false);
    }
    let k = find_row(&ui).unwrap();
    let (gone, gone_look) = (ui.kept[k].shown, ui.kept[k].look());
    list_frame(&mut ui, 0.0001, true);
    let back = &ui.kept[k];
    assert!(!back.leaving && back.node == 3 && ui.nodes.len() == 6);
    assert!(gone_look.opacity < 0.8 && near(back.look().opacity, gone_look.opacity, 0.01));
    assert!(near(back.shown.x, gone.x, 0.1) && gone.x > 105.0);
    for _ in 0..60 {
        list_frame(&mut ui, 0.016, true);
    }
    assert!(ui.kept[k].look().opacity == 1.0 && ui.kept[k].shown.x == 100.0 && !ui.awake);
}

#[test]
fn an_exit_starts_from_what_was_on_screen_also_when_a_pass_was_thrown_away() {
    let mut ui = mono();
    list_frame(&mut ui, 0.0, true);
    // This pass has the row no more, but something asked for another
    after(&mut ui, 0.016);
    ui.start(style().key("panel"));
    ui.shut();
    ui.open.clear();
    ui.again = true;
    list_frame(&mut ui, 0.0, false);
    let k = find_row(&ui).unwrap();
    assert!(ui.kept[k].leaving && ui.nodes.len() == 6);
}

#[test]
fn a_node_in_something_thats_gone_too_doesnt_play_its_exit() {
    let mut ui = mono();
    list_frame(&mut ui, 0.0, true);
    after(&mut ui, 0.016);
    run_motion(&mut ui);
    assert!(ui.nodes.len() == 1 && ui.index.len() == 1 && !ui.unsettled && ui.motions.free.len() == 5);
}

/// Boxes without a key in `ui.each`, side by side, then one outside. Gives where each is painted.
fn each_frame(ui: &mut Ui, dt: f32, ids: &[u64]) -> Vec<f32> {
    after(ui, dt);
    let mut made = Vec::new();
    for (i, &id) in ids.iter().enumerate() {
        let r = rect(i as f32 * 100.0, 0.0, 90.0, 90.0);
        ui.each(id, |ui| made.push(box_at(ui, r, style().enter(look().opacity(0.0)))));
    }
    made.push(box_at(ui, rect(ids.len() as f32 * 100.0, 0.0, 90.0, 90.0), style()));
    run_motion(ui);
    made.iter().map(|&n| kept_of(ui, n).shown.x).collect()
}

#[test]
fn whats_in_each_keeps_its_place_in_the_lists_motion_when_something_comes_or_goes_before_it() {
    let mut ui = mono();
    assert_eq!(each_frame(&mut ui, 0.0, &[1, 2, 3]), [0.0, 100.0, 200.0, 300.0]);
    // A new one is there at once, and those after it and outside of the list are still on their way
    let x = each_frame(&mut ui, 0.016, &[1, 9, 2, 3]);
    assert!(x[0] == 0.0 && x[1] == 100.0);
    assert!(x[2] > 100.0 && x[2] < 150.0 && x[3] > 200.0 && x[3] < 250.0 && x[4] > 300.0 && x[4] < 350.0);
    for _ in 0..200 {
        each_frame(&mut ui, 0.016, &[1, 9, 2, 3]);
    }
    let y = each_frame(&mut ui, 0.016, &[1, 2, 3]);
    assert!(y[1] > 150.0 && y[1] < 200.0 && y[2] > 250.0 && y[2] < 300.0 && y[3] > 350.0 && y[3] < 400.0);
}

#[test]
fn at_most_64_exits_play_at_once() {
    let mut ui = mono();
    for frame in 0..2 {
        after(&mut ui, 0.016);
        if frame == 0 {
            for i in 0..100 {
                ui.each(i, |ui| ui.block(style().key("row").exit(look().opacity(0.0))));
            }
        }
        run_motion(&mut ui);
    }
    assert!(ui.nodes.len() == 65 && ui.index.len() == 65 && ui.motions.free.len() == 36);
}

/// A frame with a panel, and in it a box that enters.
fn enter_frame(ui: &mut Ui, dt: f32, panel: bool, inside: bool, delay: f32) -> f32 {
    after(ui, dt);
    let mut made = None;
    if panel {
        ui.start(style().key("panel"));
        if inside {
            made = Some(box_at(ui, Rect::DEFAULT, style().key("a").enter(look().opacity(0.0)).delay(delay)));
        }
        ui.shut();
    }
    run_motion(ui);
    made.map_or(-1.0, |n| kept_of(ui, n).channels.now[8])
}

#[test]
fn a_node_enters_only_into_something_that_was_there_before() {
    let mut ui = mono();
    enter_frame(&mut ui, 0.0, false, false, 0.0);
    assert_eq!(enter_frame(&mut ui, 0.016, true, true, 0.0), 1.0);
    let mut late = mono();
    enter_frame(&mut late, 0.0, true, false, 0.0);
    let first = enter_frame(&mut late, 0.016, true, true, 0.0);
    assert!(first > 0.0 && first < 0.5);
    for _ in 0..60 {
        enter_frame(&mut late, 0.016, true, true, 0.0);
    }
    assert!(enter_frame(&mut late, 0.016, true, true, 0.0) == 1.0 && !late.awake);
}

/// A frame with a page, a panel in it and a box in that, which enters `nested` or not. The box's opacity.
fn page_frame(ui: &mut Ui, page: bool, nested: bool) -> f32 {
    after(ui, 0.016);
    let mut made = None;
    if page {
        ui.start(style().key("page").enter(look().opacity(0.0)));
        ui.start(style().key("panel"));
        let inner = style().key("a").enter(look().opacity(0.0)).enter_nested(nested);
        made = Some(box_at(ui, Rect::DEFAULT, inner));
        ui.shut();
        ui.shut();
    }
    run_motion(ui);
    made.map_or(-1.0, |n| kept_of(ui, n).channels.now[8])
}

#[test]
fn a_nested_entry_plays_in_something_new_and_once() {
    for nested in [false, true] {
        let mut ui = mono();
        page_frame(&mut ui, false, nested);
        let first = page_frame(&mut ui, true, nested);
        assert!(if nested { first < 0.5 } else { first == 1.0 });
        for _ in 0..60 {
            page_frame(&mut ui, true, nested);
        }
        assert!(page_frame(&mut ui, true, nested) == 1.0 && !ui.awake);
    }
    // Also in the first frame there is
    let mut ui = mono();
    assert!(page_frame(&mut ui, true, true) < 0.5);
}

#[test]
fn a_delayed_entry_waits_and_the_step_that_ends_the_wait_counts_only_whats_left() {
    let mut a = mono();
    let mut b = mono();
    enter_frame(&mut a, 0.0, true, false, 0.0);
    enter_frame(&mut b, 0.0, true, false, 0.0);
    assert!(enter_frame(&mut a, 0.05, true, true, stagger(3)) == 0.0 && a.unsettled);
    let waited = enter_frame(&mut a, 0.09, true, true, stagger(3));
    let direct = enter_frame(&mut b, 0.05, true, true, 0.0);
    assert!(waited > 0.1 && near(waited, direct, 0.0001));
    assert_eq!(stagger(1000), 0.3);
}

#[test]
fn with_reduced_motion_places_jump_and_colors_still_fade() {
    let mut ui = mono();
    ui.reduced_motion = true;
    for to in [0.0, 100.0] {
        after(&mut ui, 0.016);
        let look = style().key("a").x(to).scale(1.0 + to).opacity(1.0 - to / 200.0);
        box_at(&mut ui, rect(to, 0.0, 9.0, 9.0), look);
        run_motion(&mut ui);
    }
    let k = kept_of(&ui, 1);
    assert!(k.shown.x == 200.0 && k.channels.now[6] == 101.0 && k.channels.now[8] > 0.5 && k.moving);
}

#[test]
fn nothing_moves_while_the_window_is_resized() {
    let mut ui = mono();
    one_box(&mut ui, 0.0, rect(0.0, 0.0, 100.0, 9.0), DEFAULT);
    ui.size = vec2(900.0, 600.0);
    let k = one_box(&mut ui, 0.016, rect(0.0, 0.0, 200.0, 9.0), DEFAULT);
    assert!(k.shown.w == 200.0 && !k.moving && !ui.awake);
}

#[test]
fn a_snap_lasts_a_frame_and_holds_for_whats_inside() {
    let mut ui = mono();
    for (i, to) in [0.0, 50.0, 50.0, 90.0].into_iter().enumerate() {
        after(&mut ui, 0.016);
        let outer = ui.start(style().key("outer"));
        if i == 1 {
            ui.snap();
        }
        let inner = box_at(&mut ui, rect(to, 0.0, 9.0, 9.0), style().key("inner"));
        ui.shut();
        run_motion(&mut ui);
        assert!(!kept_of(&ui, outer).snap);
        let inner = kept_of(&ui, inner);
        if i == 1 {
            assert_eq!(inner.shown.x, 50.0);
        }
        if i == 3 {
            assert!(inner.shown.x < 70.0 && inner.moving);
        }
    }
}

#[test]
fn a_target_that_changes_every_frame_is_followed_without_a_lag() {
    let mut ui = mono();
    for i in 0..10 {
        let x = i as f32 * 10.0;
        let k = one_box(&mut ui, 0.016, rect(x, 0.0, 9.0, 9.0), DEFAULT);
        if i > 1 {
            assert!(k.shown.x == x && !ui.unsettled);
        }
    }
}

#[test]
fn motion_holds_for_whats_inside_unless_that_says_otherwise() {
    let mut ui = mono();
    for to in [0.0, 100.0] {
        after(&mut ui, 0.016);
        let r = rect(to, 0.0, 9.0, 9.0);
        ui.start(style().key("still").motion(Motion::None));
        box_at(&mut ui, r, style().key("a").opacity(1.0 - to / 100.0));
        box_at(&mut ui, r, style().key("b").motion(SMOOTH));
        box_at(&mut ui, r, style().key("c").layout_motion(SMOOTH).opacity(1.0 - to / 100.0));
        ui.shut();
        run_motion(&mut ui);
    }
    let a = kept_of(&ui, 2);
    let b = kept_of(&ui, 3);
    let c = kept_of(&ui, 4);
    assert!(a.shown.x == 100.0 && a.channels.now[8] == 0.0 && !a.moving);
    assert!(b.shown.x < 50.0 && c.shown.x == b.shown.x && c.channels.now[8] == 0.0);
}

#[test]
fn hover_fades_a_color_in_for_the_text_inside_as_well() {
    let mut ui = mono();
    let red = rgb(0xff0000);
    for i in 0..80 {
        after(&mut ui, 0.016);
        let n = ui.start(style().key("a").bg(BLACK).fg(BLACK).hover(look().bg(WHITE).fg(red)));
        ui.text("Hi", style());
        ui.shut();
        ui.input.signals.clear();
        if i > 0 {
            let id = ui.nodes[n as usize].id;
            ui.input.signals.insert(id, Signals { hovered: true, ..Signals::DEFAULT });
        }
        run_motion(&mut ui);
        let bg = kept_of(&ui, n).look().bg;
        if i == 0 {
            assert_eq!(bg.r, 0.0);
        }
        if i == 2 {
            assert!(bg.r > 0.02 && bg.r < 0.98 && near(bg.r, bg.g, 0.001));
            assert!(near(kept_of(&ui, n + 1).look().fg.r, kept_of(&ui, n).look().fg.r, 0.00001));
        }
    }
    assert!(kept_of(&ui, 1).look().bg.r == 1.0 && kept_of(&ui, 2).look().fg.r == 1.0 && !ui.awake);
}

#[test]
fn scrolling_and_clipping_cut_off_whats_visible() {
    let mut ui = mono();
    for _ in 0..2 {
        after(&mut ui, 0.016);
        let list = ui.start(style().key("list").scroll_y(true)) as usize;
        ui.nodes[list].rect = rect(10.0, 100.0, 50.0, 100.0);
        let k = ui.nodes[list].kept as usize;
        ui.kept[k].scroll = vec2(0.0, 30.0);
        box_at(&mut ui, rect(0.0, 0.0, 80.0, 50.0), style().key("a"));
        box_at(&mut ui, rect(0.0, 0.0, 80.0, 50.0), style().key("b").place(Place::Below));
        ui.shut();
        run_motion(&mut ui);
    }
    assert_eq!(kept_of(&ui, 2).shown, rect(10.0, 70.0, 80.0, 50.0));
    assert_eq!(kept_of(&ui, 2).visible, rect(10.0, 100.0, 50.0, 20.0));
    // What floats above everything isn't cut off by the list
    assert_eq!(kept_of(&ui, 3).visible, rect(10.0, 70.0, 80.0, 50.0));
    // And scrolling isn't motion
    assert!(!ui.awake);
}

#[test]
fn a_dialog_in_the_middle_of_the_window_doesnt_move_with_where_its_declared() {
    let mut ui = mono();
    for to in [0.0, 100.0, 100.0] {
        after(&mut ui, 0.016);
        let row = ui.start(style().key("row"));
        ui.nodes[row as usize].rect = rect(to, 0.0, 9.0, 9.0);
        let dialog = box_at(&mut ui, rect(300.0 - to, 200.0, 200.0, 200.0), style().key("dialog").place(Place::Center));
        let k = ui.nodes[dialog as usize].kept as usize;
        ui.kept[k].laid = rect(300.0, 200.0, 200.0, 200.0);
        ui.shut();
        run_motion(&mut ui);
        assert_eq!(kept_of(&ui, dialog).shown, rect(300.0, 200.0, 200.0, 200.0));
    }
}

#[test]
fn whats_settled_gives_back_all_it_needed_to_move() {
    let mut ui = mono();
    one_box(&mut ui, 0.0, rect(0.0, 0.0, 9.0, 9.0), DEFAULT);
    one_box(&mut ui, 0.016, rect(100.0, 0.0, 9.0, 9.0), DEFAULT);
    assert!(ui.motions.runs.list.len() == 1 && ui.motions.runs.free.is_empty());
    let mut frames = 0;
    while ui.awake && frames < 500 {
        one_box(&mut ui, 0.016, rect(100.0, 0.0, 9.0, 9.0), DEFAULT);
        frames += 1;
    }
    let k = one_box(&mut ui, 0.016, rect(100.0, 0.0, 9.0, 9.0), DEFAULT);
    // A response of 0.35 s takes about half a second to within 1/20 point of 100
    assert!(frames > 20 && frames < 50 && k.shown.x == 100.0 && k.motion.run == NIL);
    assert_eq!(ui.motions.runs.free.len(), 1);
}

#[test]
fn a_second_pass_of_a_frame_doesnt_move_things_again() {
    let mut ui = mono();
    one_box(&mut ui, 0.0, rect(0.0, 0.0, 9.0, 9.0), DEFAULT);
    let first = one_box(&mut ui, 0.016, rect(100.0, 0.0, 9.0, 9.0), DEFAULT);
    ui.again = true;
    let second = one_box(&mut ui, 0.016, rect(100.0, 0.0, 9.0, 9.0), DEFAULT);
    assert!(first.shown.x == second.shown.x && second.moving && ui.awake);
}

/// A box that has motions of its own for coming and going.
fn door() -> Style {
    style().key("door").motion(SMOOTH).enter_motion(LINE).exit_motion(LINE)
}

fn door_frame(ui: &mut Ui, dt: f32, with: bool) {
    after(ui, dt);
    if with {
        box_at(ui, Rect::DEFAULT, door().enter(look().opacity(0.0)).exit(look().opacity(0.0)));
    }
    run_motion(ui);
}

const LINE: Motion = Motion::Ease { secs: 0.1, x1: 0.3, y1: 0.3, x2: 0.7, y2: 0.7 };

#[test]
fn entering_and_leaving_have_their_own_motion_and_hover_has_not() {
    let mut ui = mono();
    door_frame(&mut ui, 0.0, false);
    door_frame(&mut ui, 0.025, true);
    assert!(near(kept_of(&ui, 1).channels.now[8], 0.25, 0.0001));
    door_frame(&mut ui, 0.1, true);
    assert!(kept_of(&ui, 1).channels.now[8] == 1.0 && !kept_of(&ui, 1).motion.entering && !ui.awake);
    door_frame(&mut ui, 0.025, false);
    assert!(near(kept_of(&ui, 1).channels.now[8], 0.75, 0.0001));
    door_frame(&mut ui, 0.1, false);
    door_frame(&mut ui, 0.01, false);
    assert_eq!(ui.nodes.len(), 1);
    // The rest of the time it's `motion`
    let mut calm = mono();
    for opacity in [1.0, 1.0, 0.0] {
        after(&mut calm, 0.025);
        box_at(&mut calm, Rect::DEFAULT, door().opacity(opacity));
        run_motion(&mut calm);
    }
    assert!(kept_of(&calm, 1).channels.now[8] > 0.9);
}

#[test]
fn an_exit_survives_a_pass_that_layout_sent_back() {
    let mut ui = mono();
    list_frame(&mut ui, 0.0, true);
    after(&mut ui, 0.016);
    ui.start(style().key("panel"));
    ui.shut();
    ui.open.clear();
    retire(&mut ui);
    // Layout found something else than the app was told
    ui.again = true;
    list_frame(&mut ui, 0.016, false);
    let k = find_row(&ui).unwrap();
    assert!(ui.kept[k].leaving && ui.kept[k].moving && ui.nodes.len() == 6);
}

#[test]
fn a_ghost_keeps_the_parts_of_its_text_its_marks_and_its_outline() {
    let mut ui = mono();
    for i in 0..3 {
        after(&mut ui, 0.016);
        if i == 0 {
            ui.text("something before", style());
            ui.outlines.push(Outline::DEFAULT);
            let none = SdfOp { head: [0.0; 4], a: [0.0; 4], b: [0.0; 4] };
            let op = SdfOp { head: [7.0, 0.0, 0.0, 0.0], ..none };
            ui.outlines.push(Outline { ops: vec![OutlineOp::new(op, none)], ..Outline::DEFAULT });
            ui.rich(style().key("a").exit(look().opacity(0.0)).outline(OutlineId { n: 2 }), |p| {
                p.text("12:40 ", span().weight(Weight::Bold));
                p.text("hello", span());
            });
            ui.brush.pool.text = "firstsecond".into();
            ui.marks.push(Mark::Text { from: 0, to: 5, at: Vec2::DEFAULT, ink: TextInk::DEFAULT });
            ui.marks.push(Mark::Text { from: 5, to: 11, at: Vec2::DEFAULT, ink: TextInk::DEFAULT });
            ui.nodes[2].marks_from = 1;
            ui.nodes[2].marks_to = 2;
        }
        run_motion(&mut ui);
    }
    let n = &ui.nodes[1];
    assert!(ui.text_pool == "12:40 hello" && n.spans_from == 0 && n.spans_to == 2 && ui.spans.len() == 2);
    assert_eq!(&ui.text_pool[ui.spans[1].from as usize..ui.spans[1].to as usize], "hello");
    assert!(n.style.outline.n == 1 && ui.outlines.len() == 1 && ui.outlines[0].ops[0].op.head[0] == 7.0);
    assert!(ui.marks.len() == 1 && matches!(ui.marks[n.marks_from as usize], Mark::Text { from: 0, to: 6, .. }));
    assert_eq!(&*ui.brush.pool.text, "second");
}

#[test]
fn nothing_runs_in_a_hidden_window() {
    let mut ui = mono();
    list_frame(&mut ui, 0.0, true);
    one_box(&mut ui, 0.016, rect(0.0, 0.0, 9.0, 9.0), DEFAULT);
    ui.hidden = true;
    let k = one_box(&mut ui, 0.016, rect(100.0, 0.0, 9.0, 9.0), DEFAULT);
    assert!(k.shown.x == 100.0 && !ui.awake && !ui.unsettled);
    list_frame(&mut ui, 0.016, true);
    list_frame(&mut ui, 0.016, false);
    assert!(ui.nodes.len() == 4 && !ui.awake);
}
