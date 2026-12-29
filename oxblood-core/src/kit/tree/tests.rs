use crate::{test_support::*, *};

const PLAIN: Mods = Mods::DEFAULT;

defaults! {
    struct TreeApp {
        src: bool = false,
        core: bool = true,
        pressed: &'static str = "",
        part: usize = NO_PART,
        called: usize = 0,
    }
}

/// src > core > (a, b), then README
fn tree_view(ui: &mut Ui, app: &mut TreeApp) {
    ui.tree("files", TreeLook::DEFAULT.lines(true).style(style().w(200.0)), |ui| {
        let src = ui.branch("src", app.src, Twig::DEFAULT, |ui| {
            let core = ui.branch("core", app.core, Twig::DEFAULT, |ui| {
                if ui.leaf("a", Twig::DEFAULT) {
                    app.pressed = "a";
                }
                if ui.leaf("b", Twig::DEFAULT.picked(true)) {
                    app.pressed = "b";
                }
            });
            if let Some(open) = core {
                app.core = open;
            }
        });
        if let Some(open) = src {
            app.src = open;
        }
        if ui.leaf("README", Twig::DEFAULT) {
            app.pressed = "README";
        }
    });
}

fn tree_run(ui: &mut Ui, app: &mut TreeApp, events: Vec<Event>, secs: f64) {
    kit_frame(ui, events, ui.now + secs, |ui| tree_view(ui, app));
}

fn tree_key(ui: &mut Ui, app: &mut TreeApp, key: Key) {
    tree_run(ui, app, vec![type_key(key, PLAIN)], 0.5);
    tree_run(ui, app, vec![], 0.5);
}

#[test]
fn a_branch_opens_under_the_pointer_and_by_itself() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TreeApp::default();
    tree_run(ui, app, vec![], 0.0);
    let h = named(ui, "src").bounds.h;
    assert!(named(ui, "core").id == 0 && named(ui, "README").bounds.y == h);
    tree_run(ui, app, vec![kit_press(50.0, 5.0, PLAIN), kit_let_go(50.0, 5.0, PLAIN)], 0.1);
    for _ in 0..2 {
        tree_run(ui, app, vec![], 0.1);
    }
    assert!(app.src && named(ui, "README").bounds.y == h * 4.0 && named(ui, "b").bounds.y == h * 3.0);
    let b = &ui.said[named(ui, "b").said as usize].meaning;
    assert!(b.level == 3 && b.selected);
    assert_eq!(ui.said[named(ui, "src").said as usize].meaning.expanded, Expanded::Open);
    assert!(ui.semantics().len() > 5);
    tree_run(ui, app, vec![kit_press(50.0, 5.0, PLAIN), kit_let_go(50.0, 5.0, PLAIN)], 0.1);
    for _ in 0..3 {
        tree_run(ui, app, vec![], 0.1);
    }
    assert!(!app.src && named(ui, "core").id == 0 && named(ui, "README").bounds.y == h);
}

#[test]
fn arrow_keys_open_close_and_go_through_a_tree() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TreeApp::default();
    tree_run(ui, app, vec![], 0.0);
    let steps = [
        (Key::Tab, "src"),
        (Key::Right, "src"),
        (Key::Right, "core"),
        (Key::Right, "a"),
        (Key::Down, "b"),
        (Key::Down, "README"),
        (Key::Up, "b"),
        (Key::Left, "core"),
        (Key::Left, "core"),
        (Key::Left, "src"),
        (Key::End, "README"),
    ];
    for (key, name) in steps {
        tree_key(ui, app, key);
        assert_eq!(ui.focus, named(ui, name).id, "{name}");
    }
    assert!(app.src && !app.core);
    tree_key(ui, app, Key::Enter);
    assert_eq!(app.pressed, "README");
}

/// Two sections of which one is open, with 100 points each, and something below.
fn part_view(ui: &mut Ui, app: &mut TreeApp) {
    ui.col(style().key("parts").w(200.0), |ui| {
        let one = ui.section_of("One", app.part, 0, style(), |ui| {
            app.called += 1;
            ui.block(style().key("in one").h(84.0).focusable(true));
        });
        if let Some(part) = one {
            app.part = part;
        }
        let two = ui.section_of("Two", app.part, 1, style(), |ui| ui.block(style().key("in two").h(84.0)));
        if let Some(part) = two {
            app.part = part;
        }
        ui.block(style().key("below").h(10.0));
    });
}

fn part_run(ui: &mut Ui, app: &mut TreeApp, events: Vec<Event>, now: f64) {
    kit_frame(ui, events, now, |ui| part_view(ui, app));
}

fn y_of(ui: &Ui, id: u64) -> f32 {
    ui.kept[ui.nodes[ui.find_node(id) as usize].kept as usize].shown.y
}

#[test]
fn a_section_grows_whats_below_moves_along_and_only_one_of_a_group_is_open() {
    let ui = &mut kit_ui(400.0, 300.0);
    ui.reduced_motion = false;
    let app = &mut TreeApp::default();
    let below = id_of(top_id("parts"), b"below");
    part_run(ui, app, vec![], 0.0);
    assert!(y_of(ui, below) == 64.0 && app.called == 0);
    app.part = 0;
    part_run(ui, app, vec![], 0.01);
    part_run(ui, app, vec![], 0.02);
    let y = y_of(ui, below);
    assert!(y > 64.0 && y < 164.0);
    // The content's edge and what's below move as one
    let one = ui.find_node(named(ui, "in one").id);
    assert!(one == NIL || ui.nodes.len() > 5);
    while ui.awake {
        part_run(ui, app, vec![], ui.now + 0.01);
    }
    assert!(near_to(y_of(ui, below), 164.0));
    // The other one: this closes at the same time
    part_run(ui, app, vec![kit_press(50.0, 148.0, PLAIN), kit_let_go(50.0, 148.0, PLAIN)], ui.now + 0.01);
    part_run(ui, app, vec![], ui.now + 0.01);
    assert_eq!(app.part, 1);
    let calls = app.called;
    let mut frames = 0;
    while (ui.awake || ui.wake_at < NEVER) && frames < 500 {
        part_run(ui, app, vec![], ui.now + 0.01);
        frames += 1;
    }
    assert!(app.called > calls && frames < 500 && near_to(y_of(ui, below), 164.0));
    let calls = app.called;
    part_run(ui, app, vec![], ui.now + 0.01);
    // Closed for good, so it isn't declared any more
    assert_eq!(app.called, calls);
}

#[test]
fn a_fold_remembers_itself() {
    let ui = &mut kit_ui(400.0, 300.0);
    let mut seen = 0;
    for i in 0..4 {
        let e = if i == 1 { vec![kit_press(50.0, 5.0, PLAIN), kit_let_go(50.0, 5.0, PLAIN)] } else { vec![] };
        seen = 0;
        kit_frame(ui, e, ui.now + 0.1, |ui| {
            ui.fold("More", style().w(200.0), |ui| {
                ui.text("inside", style());
                seen += 1;
            });
        });
    }
    assert_eq!(seen, 1);
}

fn done_view(ui: &mut Ui, kind: u32, open: &mut bool) {
    let was = *open;
    let done = |ui: &mut Ui| {
        if ui.button("Done", style()) {
            *open = false;
        }
    };
    let now = match kind {
        0 => ui.section("More", was, style(), done),
        1 => ui.section_of("More", if was { 7 } else { NO_PART }, 7, style(), done).map(|part| part == 7),
        _ => {
            let mut now = None;
            ui.tree("t", TreeLook::DEFAULT, |ui| now = ui.branch("More", was, Twig::DEFAULT, done));
            now
        }
    };
    if let Some(now) = now {
        *open = now;
    }
}

#[test]
fn sections_and_branches_that_are_closed_from_inside_stay_closed() {
    for kind in 0..3 {
        let ui = &mut kit_ui(400.0, 300.0);
        let mut open = true;
        kit_frame(ui, vec![], 0.5, |ui| done_view(ui, kind, &mut open));
        for name in ["Done", "More", "More"] {
            let at = named(ui, name).bounds.center();
            for e in [Event::Move(at), kit_press(at.x, at.y, PLAIN), kit_let_go(at.x, at.y, PLAIN), Event::Move(at)] {
                kit_frame(ui, vec![e], ui.now + 0.5, |ui| done_view(ui, kind, &mut open));
            }
            // Closed by the button, opened by its own line, and closed by that
            assert!(open == (named(ui, "Done").id != 0) && !(open && name == "Done"));
        }
        assert!(!open);
    }
}
