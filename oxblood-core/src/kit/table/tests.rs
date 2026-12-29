use crate::{test_support::*, *};

const PLAIN: Mods = Mods::DEFAULT;

defaults! {
    struct TableApp {
        sort: Sort = Sort::DEFAULT,
        sorts: usize = 0,
        picked: Picked = Picked::DEFAULT,
        grow: f32 = 0.0,
    }
}

/// 500 rows of 20 in 300 by 132: a header of 32, which leaves 100.
fn table_view(ui: &mut Ui, app: &mut TableApp) {
    let cols = [
        column("Name", 100.0, ColumnHow::DEFAULT.grow(app.grow)),
        column("Size", 80.0, ColumnHow::DEFAULT.align(Align::End)),
        column("Kind", 60.0, ColumnHow::DEFAULT),
    ];
    ui.table("t", &cols, 500, 20.0, Rows::DEFAULT.style(style().w(300.0).h(132.0)), |ui, i| {
        ui.pick(&mut app.picked, i, Pick::DEFAULT);
        ui.cell(style(), |ui| ui.text(&format!("Name {i}"), style()));
        ui.cell_text(&format!("{i}"), style());
        ui.cell_text("Folder", style());
    });
    if ui.sorted("t", &mut app.sort) {
        app.sorts += 1;
    }
}

fn table_run(ui: &mut Ui, app: &mut TableApp, events: Vec<Event>, secs: f64) {
    kit_frame(ui, events, ui.now + secs, |ui| table_view(ui, app));
}

/// The cells of row `n` as they're painted.
fn cells_of(ui: &Ui, n: i64) -> Vec<Rect> {
    let list = id_of(top_id("t"), TABLE_ROWS.as_bytes());
    let inner = id_nth(id_of(list, AREA_KEY.as_bytes()), Role::None.hash(), 0);
    let row = ui.find_node(row_id_of(inner, 0, n));
    if row == NIL {
        return vec![];
    }
    ui.nodes.iter().filter(|x| x.parent == row).map(|x| ui.kept[x.kept as usize].shown).collect()
}

fn heads_of(ui: &Ui) -> Vec<Rect> {
    ui.nodes.iter().filter(|x| x.style.key == "name").map(|x| ui.kept[x.kept as usize].shown).collect()
}

#[test]
fn cells_stand_under_their_header_which_stays_while_the_rows_scroll() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TableApp::default();
    for _ in 0..2 {
        table_run(ui, app, vec![], 0.1);
    }
    let c = cells_of(ui, 0);
    assert_eq!(c.len(), 3);
    // The text of the second is as high as its line, in the middle
    assert!(c[0] == rect(0.0, 32.0, 100.0, 20.0) && c[1].x == 100.0 && c[1].w == 80.0 && c[2].x == 180.0);
    assert!((c[1].center().y - 42.0).abs() < 0.6);
    table_run(ui, app, vec![wheel_at(50.0, 60.0, 1010.0, true)], 0.1);
    assert_eq!(cells_of(ui, 51)[0].y, 42.0);
    let h = heads_of(ui);
    assert!(h.len() == 3 && h[0] == rect(0.0, 0.0, 100.0, 32.0) && h[2].x == 180.0);
}

#[test]
fn pressing_a_header_sorts_twice_the_other_way() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TableApp::default();
    for _ in 0..2 {
        table_run(ui, app, vec![], 0.1);
    }
    for down in [false, true, false] {
        table_run(ui, app, vec![kit_press(140.0, 16.0, PLAIN), kit_let_go(140.0, 16.0, PLAIN)], 1.0);
        table_run(ui, app, vec![], 1.0);
        assert_eq!(app.sort, Sort { col: 1, down });
    }
    assert_eq!(app.sorts, 3);
    let list = ui.semantics();
    let head = list.iter().position(|s| s.role == Role::Button && s.name == "Size").unwrap_or(0);
    assert!(head > 0 && list[head].value == "ascending");
    // And with the keyboard, the next one over
    table_run(ui, app, vec![type_key(Key::Right, PLAIN)], 1.0);
    table_run(ui, app, vec![type_key(Key::Enter, PLAIN)], 1.0);
    table_run(ui, app, vec![], 1.0);
    assert_eq!(app.sort, Sort { col: 2, down: false });
}

#[test]
fn columns_are_resized_by_their_edge_and_fit_whats_in_them_when_its_pressed_twice() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TableApp::default();
    for _ in 0..2 {
        table_run(ui, app, vec![], 0.1);
    }
    table_run(ui, app, vec![kit_press(100.0, 16.0, PLAIN)], 0.1);
    table_run(ui, app, vec![Event::Move(vec2(150.0, 16.0))], 0.1);
    assert!(cells_of(ui, 0)[0].w == 150.0 && heads_of(ui)[0].w == 150.0 && cells_of(ui, 0)[1].x == 150.0);
    // Not narrower than 32
    table_run(ui, app, vec![Event::Move(vec2(-90.0, 16.0))], 0.1);
    assert_eq!(cells_of(ui, 0)[0].w, 32.0);
    table_run(ui, app, vec![kit_let_go(-90.0, 16.0, PLAIN)], 0.1);
    assert_eq!(app.sorts, 0);
    let twice = Event::Down { at: vec2(32.0, 16.0), button: MouseButton::Left, clicks: 2, mods: PLAIN };
    table_run(ui, app, vec![twice], 0.1);
    for _ in 0..2 {
        table_run(ui, app, vec![kit_let_go(32.0, 16.0, PLAIN)], 0.1);
    }
    // "Name 0" has 6 letters of 14 * 0.6, and 8 at both sides
    assert_eq!(cells_of(ui, 0)[0].w, 67.0);
    let mut widths = vec![];
    kit_frame(ui, vec![], ui.now + 0.1, |ui| {
        widths = ui.column_widths("t");
        table_view(ui, app);
    });
    assert!(widths.len() == 3 && widths[0] == 67.0 && !is_set(widths[1]));
}

#[test]
fn a_column_that_grows_takes_whats_left_and_wide_tables_scroll_sideways_with_their_header() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TableApp { grow: 1.0, ..TableApp::DEFAULT };
    for _ in 0..2 {
        table_run(ui, app, vec![], 0.1);
    }
    assert!(cells_of(ui, 0)[0].w == 160.0 && cells_of(ui, 0)[2].right() == 300.0);
    table_run(ui, app, vec![kit_press(160.0, 16.0, PLAIN)], 0.1);
    table_run(ui, app, vec![Event::Move(vec2(400.0, 16.0)), kit_let_go(400.0, 16.0, PLAIN)], 0.1);
    // The columns beside it are out of view and not declared
    for _ in 0..2 {
        table_run(ui, app, vec![], 0.1);
    }
    assert!(cells_of(ui, 0).len() == 1 && cells_of(ui, 0)[0].w == 400.0);
    let side =
        Event::Wheel { at: vec2(50.0, 60.0), dx: 500.0, dy: 0.0, precise: true, mods: PLAIN, phase: Phase::Notch };
    table_run(ui, app, vec![side], 0.1);
    // 540 wide in 300
    let c = cells_of(ui, 0);
    assert!(c.len() == 3 && c[2].right() == 300.0 && heads_of(ui)[2].right() == 300.0);
}
