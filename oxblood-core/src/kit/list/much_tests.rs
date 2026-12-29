//! What all widgets for much content have to stand: being disabled, no room, and names without end.

use crate::{test_support::*, *};

struct MuchApp {
    tab: usize,
    side: f32,
    open: bool,
    branch: bool,
    leaf: bool,
    picked: Picked,
    sort: Sort,
    color: Color,
    due: Day,
    tiles: Picked,
}

impl MuchApp {
    fn new() -> Self {
        Self {
            tab: 0,
            side: 60.0,
            open: false,
            branch: false,
            leaf: false,
            picked: Picked::DEFAULT,
            sort: Sort::DEFAULT,
            color: rgb(0xff0000),
            due: day(2026, 12, 9),
            tiles: Picked::DEFAULT,
        }
    }
}

/// One of everything, below each other and each as wide as `w`.
fn much_view(ui: &mut Ui, app: &mut MuchApp, name: &str, w: f32, off: bool) {
    ui.start(style().key("all").w(w).disabled(off));
    ui.tabs("tabs", &mut app.tab, &[name, "Two"], TabsLook::DEFAULT.closable(true).reorder(true));
    if let Some(open) = ui.section(name, app.open, style(), |ui| ui.text(name, style())) {
        app.open = open;
    }
    ui.tree("tree", TreeLook::DEFAULT, |ui| {
        if let Some(open) = ui.branch(name, app.branch, Twig::DEFAULT, |ui| ui.text(name, style())) {
            app.branch = open;
        }
        if ui.leaf("leaf", Twig::DEFAULT.detail(name)) {
            app.leaf = true;
        }
    });
    ui.list("list", 100, 20.0, Rows::DEFAULT.reorder(true).style(style().h(50.0)), |ui, i| {
        ui.pick(&mut app.picked, i, Pick::DEFAULT);
        ui.text(name, style());
    });
    let columns = [column(name, 40.0, ColumnHow::DEFAULT), column("Two", 40.0, ColumnHow::DEFAULT)];
    ui.table("table", &columns, 100, 20.0, Rows::DEFAULT.style(style().h(80.0)), |ui, _| {
        ui.cell_text(name, style());
        ui.cell(style(), |ui| ui.text(name, style()));
    });
    ui.sorted("table", &mut app.sort);
    ui.tiles("tiles", 100, vec2(40.0, 20.0), Rows::DEFAULT.style(style().h(50.0)), |ui, i| {
        ui.pick(&mut app.tiles, i, Pick::DEFAULT);
        ui.text(name, style());
    });
    ui.row(style().h(20.0), |ui| {
        ui.block(style().w(app.side));
        ui.splitter("side", &mut app.side, range(10.0, 100.0, Steps::DEFAULT), Splitting::DEFAULT);
    });
    ui.color_picker("color", &mut app.color, Coloring::DEFAULT.alpha(true).style(style().w(Len::Fill)));
    ui.calendar("due", &mut app.due, Calendar::DEFAULT);
    ui.shut();
}

/// Presses every point of a grid, and keys between.
fn much_presses(ui: &mut Ui, app: &mut MuchApp, off: bool) {
    for y in 0..100 {
        for x in 0..4 {
            let (a, b) = (x as f32 * 60.0 + 14.0, y as f32 * 12.0 + 6.0);
            let press = vec![kit_press(a, b, Mods::DEFAULT)];
            kit_frame(ui, press, ui.now + 1.0, |ui| much_view(ui, app, "One", 260.0, off));
            let after = vec![
                kit_let_go(a, b, Mods::DEFAULT),
                type_key(Key::Right, Mods::DEFAULT),
                type_key(Key::Enter, Mods::DEFAULT),
            ];
            kit_frame(ui, after, ui.now + 1.0, |ui| much_view(ui, app, "One", 260.0, off));
        }
    }
}

#[test]
fn nothing_happens_to_whats_disabled() {
    for off in [true, false] {
        let ui = &mut kit_ui(300.0, 1200.0);
        let app = &mut MuchApp::new();
        much_presses(ui, app, off);
        if off {
            assert!(app.tab == 0 && app.side == 60.0 && !app.leaf);
            assert!(app.picked.is_empty() && app.tiles.is_empty() && app.sort.col == NIL);
            assert!(color_hex(app.color, true) == "#ff0000" && app.due == day(2026, 12, 9));
            assert!(!app.open && !app.branch && ui.focus == 0);
        } else {
            // And all of it does when it isn't
            assert!(app.leaf && !app.picked.is_empty() && !app.tiles.is_empty() && app.sort.col != NIL);
            assert!(color_hex(app.color, true) != "#ff0000" && app.due != day(2026, 12, 9));
        }
    }
}

#[test]
fn no_room_and_endless_names_dont_break_anything() {
    let long = "A name ".repeat(64);
    for w in [0.0, 1.0, 30.0, 260.0] {
        for name in ["", long.as_str()] {
            let ui = &mut kit_ui(300.0, 1000.0);
            let app = &mut MuchApp { open: true, branch: true, ..MuchApp::new() };
            for _ in 0..3 {
                kit_frame(ui, vec![], ui.now + 0.1, |ui| much_view(ui, app, name, w, false));
            }
            for x in &ui.nodes {
                let r = ui.kept[x.kept as usize].shown;
                assert!(!r.x.is_nan() && !r.y.is_nan() && r.w >= 0.0 && r.h >= 0.0);
            }
            assert_eq!(tab_seen(ui, "all", "").w, w);
            // Rows cut their text off instead of growing
            assert_eq!(kit_at(ui, id_of(top_id("all"), b"list")).max.x, 0.0);
        }
    }
}
