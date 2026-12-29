use crate::{test_support::*, *};

const PLAIN: Mods = Mods::DEFAULT;
const WITH_ALT: Mods = Mods { alt: true, ..Mods::DEFAULT };

/// How many rows are declared.
fn rows_declared(ui: &Ui) -> usize {
    ui.nodes.iter().filter(|x| x.style.role == Role::ListItem).count()
}

fn million(ui: &mut Ui) {
    numbered(ui, 1_000_000, 0);
}

fn numbered(ui: &mut Ui, count: usize, first: i64) {
    let how = Rows::DEFAULT.first(first).style(style().w(200.0).h(100.0));
    ui.list("m", count, 20.0, how, |ui, i| ui.text(&format!("Row {i}"), style()));
}

#[test]
fn a_list_declares_what_can_be_seen_wherever_it_is() {
    let ui = &mut kit_ui(400.0, 300.0);
    let m = top_id("m");
    kit_frame(ui, vec![], 0.0, million);
    // 5 that are seen, one that touches the edge, and 2 beyond
    assert!(rows_declared(ui) <= 8);
    assert_eq!(row_seen(ui, m, 0), rect(0.0, 0.0, 200.0, 20.0));
    kit_frame(ui, vec![wheel_at(50.0, 50.0, 1010.0, true)], 0.1, million);
    assert!(near_to(row_seen(ui, m, 50).y, -10.0) && near_to(row_seen(ui, m, 51).y, 10.0));
    assert!(rows_declared(ui) <= 10);
    // By key to the end, where a point as f32 would be 2 off
    kit_frame(ui, vec![type_key(Key::End, PLAIN)], 0.2, million);
    assert!(near_to(row_seen(ui, m, 999_999).y, 80.0) && near_to(row_seen(ui, m, 999_995).y, 0.0));
    kit_frame(ui, vec![wheel_at(50.0, 50.0, -30.0, true)], 0.3, million);
    assert!(near_to(row_seen(ui, m, 999_999).y, 110.0) && near_to(row_seen(ui, m, 999_994).y, 10.0));
    kit_frame(ui, vec![type_key(Key::Home, PLAIN)], 0.4, million);
    assert_eq!(row_seen(ui, m, 0).y, 0.0);
}

#[test]
fn scrolling_far_by_hand_passes_every_row_once() {
    let ui = &mut kit_ui(400.0, 300.0);
    let m = top_id("m");
    kit_frame(ui, vec![], 0.0, million);
    for i in 1..=200 {
        kit_frame(ui, vec![wheel_at(50.0, 50.0, 4000.0, true)], f64::from(i) * 0.01, million);
        assert!(near_to(row_seen(ui, m, i64::from(i) * 200).y, 0.0));
    }
    for i in 1..=199 {
        kit_frame(ui, vec![wheel_at(50.0, 50.0, -4000.0, true)], 3.0 + f64::from(i) * 0.01, million);
        assert!(near_to(row_seen(ui, m, 40000 - i64::from(i) * 200).y, 0.0));
    }
}

#[test]
fn the_bar_of_a_list_goes_to_the_rows_it_stands_for() {
    let ui = &mut kit_ui(400.0, 300.0);
    let m = top_id("m");
    kit_frame(ui, vec![], 0.0, million);
    kit_frame(ui, vec![kit_press(195.0, 10.0, PLAIN)], 0.1, million);
    kit_frame(ui, vec![Event::Move(vec2(195.0, 48.0))], 0.2, million);
    // Half of 999995
    assert!(near_to(row_seen(ui, m, 499_997).y, -10.0));
    kit_frame(ui, vec![Event::Move(vec2(195.0, 300.0)), kit_let_go(195.0, 300.0, PLAIN)], 0.3, million);
    assert!(near_to(row_seen(ui, m, 999_999).y, 80.0));
}

#[test]
fn rows_added_before_dont_move_whats_in_view() {
    let ui = &mut kit_ui(400.0, 300.0);
    let m = top_id("m");
    kit_frame(ui, vec![], 0.0, |ui| numbered(ui, 100, 0));
    kit_frame(ui, vec![wheel_at(50.0, 50.0, 205.0, true)], 0.1, |ui| numbered(ui, 100, 0));
    assert!(near_to(row_seen(ui, m, 10).y, -5.0));
    kit_frame(ui, vec![], 0.2, |ui| numbered(ui, 150, -50));
    assert!(near_to(row_seen(ui, m, 10).y, -5.0) && kit_at(ui, m).at.y == 1205.0);
    // And dropped from the start again
    kit_frame(ui, vec![], 0.3, |ui| numbered(ui, 95, 5));
    assert!(near_to(row_seen(ui, m, 10).y, -5.0) && kit_at(ui, m).at.y == 105.0);
    // More than were above
    kit_frame(ui, vec![], 0.4, |ui| numbered(ui, 60, 40));
    assert!(near_to(row_seen(ui, m, 40).y, 0.0));
}

/// Rows of 15, 30, 45, 15, .. points, which the list thinks are about 20.
fn chat(ui: &mut Ui, count: usize, first: i64, stick: bool) {
    let how = Rows::DEFAULT.first(first).vary(true).stick_end(stick).style(style().w(200.0).h(100.0));
    ui.list("c", count, 20.0, how, |ui, i| {
        let n = (first + i as i64 + 3000) % 3;
        ui.block(style().h(15.0 * (n + 1) as f32));
    });
}

#[test]
fn rows_of_different_heights_stay_in_place_while_their_heights_are_learned() {
    let ui = &mut kit_ui(400.0, 300.0);
    let c = top_id("c");
    let view = |ui: &mut Ui| chat(ui, 3000, 0, false);
    kit_frame(ui, vec![], 0.0, view);
    assert_eq!(row_seen(ui, c, 0), rect(0.0, 0.0, 200.0, 15.0));
    assert_eq!(row_seen(ui, c, 1), rect(0.0, 15.0, 200.0, 30.0));
    assert_eq!(row_seen(ui, c, 2), rect(0.0, 45.0, 200.0, 45.0));
    assert_eq!(row_seen(ui, c, 3).y, 90.0);
    // 3 rows are 90 points
    kit_frame(ui, vec![wheel_at(50.0, 50.0, 900.0, true)], 0.1, view);
    kit_frame(ui, vec![kit_press(195.0, 50.0, WITH_SHIFT)], 0.2, view);
    kit_frame(ui, vec![kit_let_go(195.0, 50.0, PLAIN)], 0.3, view);
    // Somewhere in the middle nothing above has been seen. Up by 7 at a time, every row moves by 7
    let mut near = seen_row(ui, c, 1200, 1800);
    let mut y = row_seen(ui, c, near).y;
    for i in 1..=40 {
        kit_frame(ui, vec![wheel_at(50.0, 50.0, -7.0, true)], 0.3 + f64::from(i) * 0.01, view);
        let r = row_seen(ui, c, near);
        if is_set(r.y) {
            y += 7.0;
            assert!(near_to(r.y, y));
        } else {
            near = seen_row(ui, c, 1200, 1800);
            y = row_seen(ui, c, near).y;
        }
    }
    // The start and the end are exact
    kit_frame(ui, vec![type_key(Key::Home, PLAIN)], 2.0, view);
    assert!(row_seen(ui, c, 0).y == 0.0 && kit_at(ui, c).at.y == 0.0);
    kit_frame(ui, vec![type_key(Key::End, PLAIN)], 2.1, view);
    assert!(near_to(row_seen(ui, c, 2999).bottom(), 100.0));
    assert!(near_to(kit_at(ui, c).at.y, kit_at(ui, c).max.y));
}

/// The first row that's all in view.
fn seen_row(ui: &Ui, list: u64, from: i64, to: i64) -> i64 {
    (from..to).find(|&n| row_seen(ui, list, n).y >= 0.0).expect("one of them is in view")
}

#[test]
fn a_list_follows_its_end_until_its_scrolled_away_from_it() {
    let ui = &mut kit_ui(400.0, 300.0);
    let c = top_id("c");
    kit_frame(ui, vec![], 0.0, |ui| chat(ui, 1000, 0, true));
    kit_frame(ui, vec![], 0.1, |ui| chat(ui, 1000, 0, true));
    assert!(near_to(row_seen(ui, c, 999).bottom(), 100.0));
    kit_frame(ui, vec![], 0.2, |ui| chat(ui, 1002, 0, true));
    assert!(near_to(row_seen(ui, c, 1001).bottom(), 100.0));
    // A log that drops as many as it gets
    kit_frame(ui, vec![], 0.3, |ui| chat(ui, 1002, 5, true));
    assert!(near_to(row_seen(ui, c, 1006).bottom(), 100.0));
    kit_frame(ui, vec![wheel_at(50.0, 50.0, -200.0, true)], 0.4, |ui| chat(ui, 1002, 5, true));
    let near = seen_row(ui, c, 5, 1006);
    let y = row_seen(ui, c, near).y;
    kit_frame(ui, vec![], 0.5, |ui| chat(ui, 1010, 5, true));
    assert!(near_to(row_seen(ui, c, near).y, y));
}

fn pick_view(ui: &mut Ui, app: &mut PickApp) {
    let how = Rows::DEFAULT.reorder(true).style(style().w(200.0).h(100.0));
    ui.list("p", app.names.len(), 20.0, how, |ui, i| {
        ui.pick(&mut app.picked, i, Pick::DEFAULT.many(true));
        ui.text(&app.names[i], style());
    });
    if let Some(m) = ui.reordered("p") {
        m.apply(&mut app.names);
        app.picked.moved(m);
        app.moves += 1;
    }
    if let Some(i) = ui.activated("p") {
        app.opened = i;
    }
}

/// A frame of it, `secs` after the last.
fn pick_run(ui: &mut Ui, app: &mut PickApp, events: Vec<Event>, secs: f64) {
    kit_frame(ui, events, ui.now + secs, |ui| pick_view(ui, app));
}

#[test]
fn rows_are_selected_with_the_pointer_ctrl_and_shift() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut pick_app();
    let clicks = [
        (1, PLAIN, "b"),
        (3, WITH_CTRL, "bd"),
        (1, WITH_CTRL, "d"),
        (4, WITH_SHIFT, "bcde"),
        (0, WITH_SHIFT, "ab"),
        (2, PLAIN, "c"),
        (2, PLAIN, "c"),
    ];
    kit_frame(ui, vec![], 0.0, |ui| pick_view(ui, app));
    for (i, mods, want) in clicks {
        let y = i as f32 * 20.0 + 10.0;
        pick_run(ui, app, vec![kit_press(50.0, y, mods), kit_let_go(50.0, y, mods)], 1.0);
        // The release comes in the next one
        pick_run(ui, app, vec![], 1.0);
        assert_eq!(picks_of(app), want);
    }
    // Pressing one of several keeps them, letting go doesn't
    pick_run(ui, app, vec![kit_press(50.0, 90.0, WITH_SHIFT), kit_let_go(50.0, 90.0, PLAIN)], 1.0);
    pick_run(ui, app, vec![], 1.0);
    assert_eq!(picks_of(app), "cde");
    pick_run(ui, app, vec![kit_press(50.0, 70.0, PLAIN)], 1.0);
    assert_eq!(picks_of(app), "cde");
    pick_run(ui, app, vec![kit_let_go(50.0, 70.0, PLAIN)], 1.0);
    assert_eq!(picks_of(app), "d");
    let twice = Event::Down { at: vec2(50.0, 70.0), button: MouseButton::Left, clicks: 2, mods: PLAIN };
    pick_run(ui, app, vec![twice, kit_let_go(50.0, 70.0, PLAIN)], 0.1);
    pick_run(ui, app, vec![], 1.0);
    assert_eq!(app.opened, 3);
}

#[test]
fn the_keyboard_does_the_same() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut pick_app();
    for _ in 0..2 {
        pick_run(ui, app, vec![], 0.1);
    }
    pick_run(ui, app, vec![type_key(Key::Tab, PLAIN)], 0.1);
    assert_eq!(ui.focus, top_id("p"));
    let steps = [
        (Key::Down, PLAIN, "a"),
        (Key::Down, PLAIN, "b"),
        (Key::Down, WITH_SHIFT, "bc"),
        (Key::Down, WITH_SHIFT, "bcd"),
        (Key::Up, WITH_SHIFT, "bc"),
        (Key::Down, WITH_CTRL, "bc"),
        (Key::Down, WITH_CTRL, "bc"),
        (Key::Space, WITH_CTRL, "bce"),
        (Key::A, WITH_CTRL, "abcdefghij"),
        (Key::End, PLAIN, "j"),
        (Key::PageUp, PLAIN, "f"),
        (Key::Home, WITH_SHIFT, "abcdef"),
        (Key::Space, PLAIN, "a"),
    ];
    for (key, mods, want) in steps {
        pick_run(ui, app, vec![type_key(key, mods)], 1.0);
        assert_eq!(picks_of(app), want);
    }
    pick_run(ui, app, vec![type_key(Key::End, PLAIN), type_key(Key::Enter, PLAIN)], 1.0);
    pick_run(ui, app, vec![], 1.0);
    assert!(app.opened == 9 && near_to(row_seen(ui, top_id("p"), 9).bottom(), 100.0));
    // Screen readers hear which one it is
    let list = ui.semantics();
    let row = list.iter().position(|s| s.role == Role::ListItem && s.name == "j").unwrap_or(0);
    assert!(row > 0);
    let meaning = &ui.said[list[row].said as usize].meaning;
    assert!(meaning.selected && meaning.pos == 10);
}

#[test]
fn a_dragged_row_takes_the_others_place_and_they_make_room() {
    let ui = &mut kit_ui(400.0, 300.0);
    ui.reduced_motion = false;
    let app = &mut pick_app();
    let p = top_id("p");
    for _ in 0..2 {
        pick_run(ui, app, vec![], 0.01);
    }
    pick_run(ui, app, vec![kit_press(50.0, 10.0, PLAIN)], 0.01);
    // 35 down: past the middle of b at 30 and not of c at 50 with its lower edge at 55, so past both
    pick_run(ui, app, vec![Event::Move(vec2(50.0, 45.0))], 0.01);
    assert!(near_to(row_seen(ui, p, 0).y, 35.0));
    pick_run(ui, app, vec![], 0.01);
    let b = row_seen(ui, p, 1).y;
    assert!(b < 20.0 && b > 0.0);
    for _ in 0..100 {
        pick_run(ui, app, vec![], 0.01);
    }
    assert!(near_to(row_seen(ui, p, 1).y, 0.0));
    assert!(near_to(row_seen(ui, p, 2).y, 20.0) && near_to(row_seen(ui, p, 3).y, 60.0));
    pick_run(ui, app, vec![kit_let_go(50.0, 45.0, PLAIN)], 0.01);
    assert!(app.moves == 1 && app.names[..3] == ["b", "c", "a"]);
    assert_eq!(picks_of(app), "a");
    // Nobody sees a jump: a is where it was let go, the others where they had gone
    assert!(near_to(row_seen(ui, p, 2).y, 35.0));
    assert!(near_to(row_seen(ui, p, 0).y, 0.0) && near_to(row_seen(ui, p, 1).y, 20.0));
    // And a still looks lifted, not what's in its old place
    assert!(ghost_shade(ui, p, 2) > 0.3 && ghost_shade(ui, p, 0) == 0.0);
    for _ in 0..100 {
        pick_run(ui, app, vec![], 0.01);
    }
    assert!(near_to(row_seen(ui, p, 2).y, 40.0) && !ui.awake);
}

#[test]
fn escape_and_alt_with_arrows_work_for_moving_rows() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut pick_app();
    for _ in 0..2 {
        pick_run(ui, app, vec![], 0.01);
    }
    pick_run(ui, app, vec![kit_press(50.0, 10.0, PLAIN)], 0.01);
    pick_run(ui, app, vec![Event::Move(vec2(50.0, 45.0))], 0.01);
    pick_run(ui, app, vec![type_key(Key::Escape, PLAIN)], 0.01);
    pick_run(ui, app, vec![kit_let_go(50.0, 45.0, PLAIN)], 0.01);
    assert!(app.moves == 0 && near_to(row_seen(ui, top_id("p"), 0).y, 0.0));
    pick_run(ui, app, vec![type_key(Key::Down, WITH_ALT)], 0.01);
    assert!(app.moves == 1 && app.names[..2] == ["b", "a"] && picks_of(app) == "a");
    pick_run(ui, app, vec![type_key(Key::Up, WITH_ALT)], 0.01);
    assert!(app.moves == 2 && app.names[0] == "a");
}

#[test]
fn a_row_can_be_shown_from_outside() {
    let ui = &mut kit_ui(400.0, 300.0);
    let m = top_id("m");
    kit_frame(ui, vec![], 0.0, million);
    for i in [777_777, 777_779, 777_000, 0, 999_999] {
        let mut asked = false;
        kit_frame(ui, vec![], ui.now + 0.1, |ui| {
            if !asked {
                ui.show_row("m", i);
            }
            asked = true;
            million(ui);
        });
        kit_frame(ui, vec![], ui.now + 0.1, million);
        let r = row_seen(ui, m, i as i64);
        assert!(r.y > -0.06 && r.bottom() < 100.06);
    }
}

#[test]
fn ranges_of_selected_rows() {
    let mut p = Picked::DEFAULT;
    p.add(5, 10);
    p.add(20, 30);
    p.add(10, 12);
    assert!(p.ranges.len() == 2 && p.count() == 17 && p.has(11) && !p.has(12) && !p.has(4));
    p.cut(7, 25);
    assert_eq!(p.ranges, [RowRange { from: 5, to: 7 }, RowRange { from: 25, to: 30 }]);
    p.inserted(6, 10);
    // 5, then 16, then 35 to 39
    assert!(p.count() == 7 && p.has(5) && !p.has(6) && p.has(16) && p.has(35) && p.has(39));
    p.removed(5, 1);
    assert!(p.count() == 6 && p.has(15) && p.has(34) && !p.has(39));
    p.moved(Moved { from: 15, to: 0 });
    assert!(p.has(0) && !p.has(15) && p.has(34) && p.count() == 6);
    p.all(1_000_000);
    p.toggle(500);
    assert!(p.count() == 999_999 && p.ranges.len() == 2);
}

/// How dark the shadow of a row is as it's shown.
fn ghost_shade(ui: &Ui, list: u64, n: i64) -> f32 {
    let inner = id_nth(id_of(list, AREA_KEY.as_bytes()), Role::None.hash(), 0);
    let at = ui.find_node(row_id_of(inner, 0, n));
    if at == NIL {
        return -1.0;
    }
    ui.kept[ui.nodes[at as usize].kept as usize].channels.now[Channel::ShadowA as usize]
}

/// Every fifth row is three lines high: 18 points, and 54.
fn long_log(ui: &mut Ui, count: usize, h: f32) {
    let how = Rows::DEFAULT.vary(true).stick_end(true).style(style().w(Len::Fill).h(h));
    ui.list("log", count, 18.0, how, |ui, i| ui.block(style().h(if i % 5 == 0 { 54.0 } else { 18.0 })));
}

#[test]
fn a_list_whose_rows_are_higher_than_thought_opens_at_its_end() {
    for height in [100.0, 590.0, 600.0] {
        // Something in the window may want to declare again before there's a layout
        for early in [false, true] {
            let ui = &mut kit_ui(400.0, 600.0);
            let m = top_id("log");
            kit_frame(ui, vec![], 0.0, |ui| {
                if early && ui.frame == 1 {
                    ui.declare_again();
                }
                long_log(ui, 20000, height);
            });
            assert!(near_to(row_seen(ui, m, 19999).bottom(), height));
            // Row 19995 is a high one, and 4 of 18 come after it
            assert!(near_to(row_seen(ui, m, 19995).y, height - 4.0 * 18.0 - 54.0));
            kit_frame(ui, vec![], 0.1, |ui| long_log(ui, 20003, height));
            assert!(near_to(row_seen(ui, m, 20002).bottom(), height));
            assert!(near_to(row_seen(ui, m, 20000).y, height - 2.0 * 18.0 - 54.0));
        }
    }
}

fn laid_height(ui: &Ui, id: u64) -> f32 {
    ui.nodes[ui.find_node(id) as usize].rect.h
}

/// A list, a table and tiles without a height below each other, in a page that scrolls.
fn page_of_lists(ui: &mut Ui, count: usize) {
    ui.col(style().key("page").fill().scroll_y(true), |ui| {
        ui.list("rows", count, 20.0, Rows::DEFAULT, |ui, i| ui.text(&format!("Row {i}"), style()));
        let columns = [column("A", 100.0, ColumnHow::DEFAULT)];
        ui.table("table", &columns, count, 20.0, Rows::DEFAULT, |ui, i| ui.cell_text(&format!("Row {i}"), style()));
        ui.tiles("tiles", count, vec2(400.0, 20.0), Rows::DEFAULT, |ui, i| ui.text(&format!("Tile {i}"), style()));
    });
}

#[test]
fn a_list_without_a_height_is_as_high_as_its_rows_but_not_higher_than_the_window() {
    let ui = &mut kit_ui(400.0, 300.0);
    let mut now = 0.0;
    let page = top_id("page");
    for (count, high) in [(20000, 300.0), (5, 100.0), (15, 300.0), (16, 300.0), (20000, 300.0)] {
        now += 0.1;
        kit_frame(ui, vec![], now, |ui| page_of_lists(ui, count));
        assert_eq!(laid_height(ui, id_of(page, b"rows")), high);
        assert_eq!(laid_height(ui, id_of(page, b"tiles")), high);
        assert_eq!(laid_height(ui, id_of(id_of(page, b"table"), TABLE_ROWS.as_bytes())), high);
        // 15 that are seen, one at the edge and 2 beyond on both sides, in the list, the table and the tiles
        assert!(rows_declared(ui) <= 60 && ui.nodes.len() < 160);
        let told = ui.list_without_height(ui.find_node(id_of(page, b"rows")));
        assert_eq!(told, (count > 15).then_some(count as u32));
    }
    // A height of its own is one, whatever it is
    kit_frame(ui, vec![], 1.0, |ui| {
        ui.col(style().key("page").fill().scroll_y(true), |ui| {
            let row = |ui: &mut Ui, i: usize| ui.text(&format!("Row {i}"), style());
            ui.list("rows", 100, 20.0, Rows::DEFAULT.style(style().h(300.0)), row);
            ui.list("high", 100, 20.0, Rows::DEFAULT.style(style().h(500.0)), row);
        });
    });
    assert_eq!(ui.list_without_height(ui.find_node(id_of(page, b"rows"))), None);
    assert_eq!(laid_height(ui, id_of(page, b"high")), 500.0);
}

#[test]
fn a_dragged_row_thats_gone_isnt_dragged_any_more() {
    for left in [2, 0] {
        let ui = &mut kit_ui(400.0, 300.0);
        let app = &mut pick_app();
        for _ in 0..2 {
            pick_run(ui, app, vec![], 0.01);
        }
        pick_run(ui, app, vec![kit_press(50.0, 90.0, PLAIN)], 0.01);
        pick_run(ui, app, vec![Event::Move(vec2(50.0, 45.0))], 0.01);
        app.names.truncate(left);
        for _ in 0..3 {
            pick_run(ui, app, vec![], 0.01);
        }
        pick_run(ui, app, vec![kit_let_go(50.0, 45.0, PLAIN)], 0.01);
        assert_eq!(app.moves, 0);
    }
}

#[test]
fn shift_selects_from_the_last_row_when_the_one_it_began_at_is_gone() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut pick_app();
    for _ in 0..2 {
        pick_run(ui, app, vec![], 0.01);
    }
    for key in [Key::Tab, Key::End] {
        pick_run(ui, app, vec![type_key(key, PLAIN)], 1.0);
    }
    app.names.pop();
    app.picked.removed(9, 1);
    pick_run(ui, app, vec![type_key(Key::Up, WITH_SHIFT)], 1.0);
    assert_eq!(app.picked.ranges, [RowRange { from: 7, to: 9 }]);
}

#[test]
fn a_list_thats_disabled_while_a_row_is_dragged_leaves_it_where_it_was() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut pick_app();
    let steps = [
        (false, Event::Leave),
        (false, Event::Leave),
        (false, kit_press(50.0, 10.0, PLAIN)),
        (false, Event::Move(vec2(50.0, 45.0))),
        (true, Event::Leave),
        (true, Event::Leave),
        (false, Event::Leave),
        (false, Event::Move(vec2(50.0, 65.0))),
        (false, kit_let_go(50.0, 65.0, PLAIN)),
    ];
    for (off, e) in steps {
        kit_frame(ui, vec![e], ui.now + 0.01, |ui| ui.col(style().disabled(off), |ui| pick_view(ui, app)));
    }
    assert_eq!(app.moves, 0);
}

#[test]
fn a_list_whose_rows_have_no_height_rests_and_doesnt_declare_all_of_them() {
    let ui = &mut Ui::new(std::rc::Rc::new(MonoFonts));
    let mut calm = false;
    for i in 0..200 {
        ui.begin(vec![], f64::from(i) / 60.0);
        let how = Rows::DEFAULT.vary(true).style(style().w(200.0).h(100.0));
        ui.list("none", 100_000, 20.0, how, |_, _| {});
        let again = ui.finish() == Outcome::Again;
        calm = !again && !ui.awake;
    }
    assert!(calm);
    assert!(ui.nodes.len() < 300);
}
