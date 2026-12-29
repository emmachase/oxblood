use crate::{test_support::*, *};

const PLAIN: Mods = Mods::DEFAULT;

/// Tiles of at least 90 by 50 with 10 between them in 310 by 120: 3 in a row.
fn tiles_view(ui: &mut Ui, app: &mut PickApp, w: f32) {
    let how = Rows::DEFAULT.reorder(true).style(style().w(w).h(120.0).gap(10.0));
    ui.tiles("g", app.names.len(), vec2(90.0, 50.0), how, |ui, i| {
        ui.pick(&mut app.picked, i, Pick::DEFAULT.many(true));
        ui.text(&app.names[i], style());
    });
    if let Some(m) = ui.reordered("g") {
        m.apply(&mut app.names);
        app.picked.moved(m);
        app.moves += 1;
    }
}

fn tiles_run(ui: &mut Ui, app: &mut PickApp, events: Vec<Event>, secs: f64) {
    kit_frame(ui, events, ui.now + secs, |ui| tiles_view(ui, app, 310.0));
}

fn tile_seen(ui: &Ui, n: i64) -> Rect {
    row_seen(ui, top_id("g"), n)
}

#[test]
fn tiles_fill_rows_and_go_to_their_new_place_when_theres_less_room() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut pick_app();
    for _ in 0..2 {
        tiles_run(ui, app, vec![], 0.1);
    }
    // (310 - 20) / 3
    assert!(near_to(tile_seen(ui, 0).w, 96.67) && near_to(tile_seen(ui, 2).right(), 310.0));
    assert!(near_to(tile_seen(ui, 4).x, 106.67) && tile_seen(ui, 4).y == 60.0);
    for _ in 0..2 {
        kit_frame(ui, vec![], ui.now + 0.1, |ui| tiles_view(ui, app, 200.0));
    }
    assert_eq!(tile_seen(ui, 2), rect(0.0, 60.0, 95.0, 50.0));
    // 5 rows of 60 without the last gap, in 120
    assert_eq!(kit_at(ui, top_id("g")).max.y, 170.0);
}

#[test]
fn arrows_go_through_tiles_in_both_directions() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut pick_app();
    for _ in 0..2 {
        tiles_run(ui, app, vec![], 0.1);
    }
    tiles_run(ui, app, vec![kit_press(10.0, 10.0, PLAIN), kit_let_go(10.0, 10.0, PLAIN)], 0.1);
    tiles_run(ui, app, vec![], 0.1);
    let steps = [
        (Key::Right, "b"),
        (Key::Down, "e"),
        (Key::Down, "h"),
        (Key::Down, "h"),
        (Key::Left, "g"),
        (Key::Up, "d"),
        (Key::End, "j"),
    ];
    for (key, want) in steps {
        tiles_run(ui, app, vec![type_key(key, PLAIN)], 1.0);
        assert_eq!(picks_of(app), want);
    }
}

#[test]
fn dragging_a_tile_moves_the_ones_between() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut pick_app();
    for _ in 0..2 {
        tiles_run(ui, app, vec![], 0.1);
    }
    tiles_run(ui, app, vec![kit_press(10.0, 10.0, PLAIN)], 0.1);
    // Over e
    tiles_run(ui, app, vec![Event::Move(vec2(120.0, 65.0))], 0.1);
    assert!(near_to(tile_seen(ui, 0).x, 110.0) && near_to(tile_seen(ui, 0).y, 55.0));
    assert_eq!(tile_seen(ui, 1), rect(0.0, 0.0, tile_seen(ui, 1).w, 50.0));
    assert!(near_to(tile_seen(ui, 3).x, 213.33) && tile_seen(ui, 3).y == 0.0);
    assert!(near_to(tile_seen(ui, 5).x, 213.33) && tile_seen(ui, 5).y == 60.0);
    tiles_run(ui, app, vec![kit_let_go(120.0, 65.0, PLAIN)], 0.1);
    tiles_run(ui, app, vec![], 0.1);
    assert!(app.moves == 1 && app.names[4] == "a" && app.names[3] == "e" && app.names[0] == "b");
    assert_eq!(picks_of(app), "a");
    assert!(near_to(tile_seen(ui, 4).x, 106.67) && tile_seen(ui, 4).y == 60.0);
}

#[test]
fn a_dragged_tile_thats_gone_isnt_dragged_any_more() {
    let ui = &mut kit_ui(400.0, 300.0);
    let mut names = vec!["a", "b", "c", "d"];
    let events = [
        Event::Move(vec2(50.0, 10.0)),
        kit_press(50.0, 10.0, PLAIN),
        Event::Move(vec2(20.0, 20.0)),
        Event::Move(vec2(20.0, 21.0)),
        kit_let_go(20.0, 21.0, PLAIN),
    ];
    for e in events {
        // The second one is dragged when only one is left
        if matches!(e, Event::Move(at) if at.y == 21.0) {
            names.truncate(1);
        }
        kit_frame(ui, vec![e], ui.now + 0.01, |ui| {
            let how = Rows::DEFAULT.reorder(true).style(style().w(170.0).h(100.0));
            ui.tiles("t", names.len(), vec2(40.0, 40.0), how, |ui, i| ui.text(names[i], style()));
            assert!(ui.reordered("t").is_none());
        });
    }
}
