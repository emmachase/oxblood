use std::rc::Rc;

use crate::{test_support::*, *};

fn new_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

fn range(from: usize, to: usize) -> EditRange {
    EditRange { from, to }
}

#[test]
fn plain_text_is_selected_with_the_pointer_and_copied() {
    let mut ui = new_ui();
    let mut copied = String::new();
    // Padding 10, and lines of 5 characters: ab日, defg, hi. The b is at x 16 to 22.
    let batches = [
        vec![],
        vec![press_at(17.0, 15.0, 1), Event::Move(vec2(27.0, 15.0))],
        vec![release_at(27.0, 15.0), type_key(Key::C, WITH_CTRL)],
        vec![press_at(12.0, 28.0, 2), release_at(12.0, 28.0)],
        vec![press_at(90.0, 100.0, 1)],
    ];
    let mut ranges = Vec::new();
    for batch in batches {
        live_frame(&mut ui, batch, 0.0, |ui| {
            ui.text("ab日defg hi", style().key("text").selectable(true).pad(10.0).place(Place::Absolute).w(50.0));
        });
        for r in &ui.requests {
            if let Request::Copy(t) = r {
                copied += t;
            }
        }
        ranges.push(ui.selected_in(ui.find_node(top_id("text"))));
    }
    assert_eq!(ranges[1], range(1, 5));
    assert_eq!(copied, "b日");
    assert_eq!(ranges[3], range(5, 9));
    assert!(ranges[4].is_empty());
}

#[test]
fn text_from_right_to_left_is_selected_where_its_painted() {
    let mut ui = Ui::new(Rc::new(TestBidi));
    // א ב ג at bytes 3, 5 and 7 are painted from right to left at x 18 to 36
    for events in [vec![], vec![press_at(35.0, 5.0, 1), Event::Move(vec2(25.0, 5.0))]] {
        live_frame(&mut ui, events, 0.0, |ui| {
            ui.text("ab אבג cd", style().key("text").selectable(true).place(Place::Absolute).w(90.0));
        });
    }
    assert_eq!(ui.selected_text(), "אב");
}

#[test]
fn selecting_past_the_edge_scrolls_on() {
    let mut ui = new_ui();
    let mut now = 0.0;
    for batch in [vec![], vec![press_at(1.0, 5.0, 1), Event::Move(vec2(1.0, 44.0))], vec![], vec![], vec![]] {
        live_frame(&mut ui, batch, now, |ui| {
            ui.col(style().key("area").place(Place::Absolute).scroll_y(true).h(24.0), |ui| {
                ui.text("a\nb\nc\nd\ne\nf", style().selectable(true));
            });
        });
        now += 0.05;
    }
    // 20 points outside, so 200 a second for 3 frames of 0.05
    let scroll = ui.kept_at(ui.find_node(top_id("area"))).scroll;
    assert!((scroll.y - 30.0).abs() < 0.1 && ui.awake);
    assert!(["a\nb\nc\nd\ne\n", "a\nb\nc\nd\n"].contains(&ui.selected_text().as_str()));
}

#[test]
fn a_changed_text_ends_its_selection() {
    let mut ui = new_ui();
    for (i, selected) in ["", "hello", ""].into_iter().enumerate() {
        let events = if i == 1 { vec![press_at(1.0, 5.0, 2)] } else { vec![] };
        live_frame(&mut ui, events, 0.0, |ui| {
            ui.text(if i == 2 { "other" } else { "hello" }, style().key("text").selectable(true));
        });
        assert_eq!(ui.selected_text(), selected);
    }
}

#[test]
fn links_are_pressed_by_themselves_not_whats_around_them() {
    let mut ui = new_ui();
    let mut log = String::new();
    // "home" is at x 18 to 42
    let batches = [
        vec![],
        vec![press_at(25.0, 5.0, 1), release_at(25.0, 5.0)],
        vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0)],
        vec![press_at(25.0, 5.0, 1), release_at(5.0, 5.0)],
        vec![press_at(17.0, 5.0, 1), release_at(17.0, 5.0)],
        vec![press_at(43.0, 5.0, 1), release_at(43.0, 5.0)],
    ];
    for batch in batches {
        live_frame(&mut ui, batch, 0.0, |ui| {
            if ui.clicked() {
                log += "card ";
            }
            ui.rich(style().key("text").w(80.0), |p| {
                p.text("go ", span());
                p.text("home", span().link(7u32));
            });
            let link = ui.clicked_span();
            if link != 0 {
                log += &format!("{link} ");
            }
        });
        if ui.input.pointer.x == 25.0 {
            assert_eq!(ui.input.cursor, Cursor::Pointer);
        }
    }
    assert_eq!(log, "7 card card card ");
}

const NO_OP: SdfOp = SdfOp { head: [0.0; 4], a: [0.0; 4], b: [0.0; 4] };

#[test]
fn the_pointer_follows_the_outline_of_a_box() {
    let mut ui = new_ui();
    let mut clicks = 0;
    let batches = [
        vec![],
        vec![press_at(50.0, 50.0, 1), release_at(50.0, 50.0)],
        vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0)],
        vec![press_at(80.0, 20.0, 1), release_at(80.0, 20.0)],
    ];
    for batch in batches {
        frame_of(&mut ui, batch, 0.0, |ui| {
            // A circle in the middle that reaches the sides, with a bite of radius 20 out of its top right
            let circle = OutlineOp::new(NO_OP, SdfOp { a: [0.5, 0.5, 0.5, 0.0], ..NO_OP });
            let bite = OutlineOp::new(
                SdfOp { head: [0.0, 1.0, 0.0, 0.0], a: [-20.0, 20.0, 20.0, 0.0], ..NO_OP },
                SdfOp { a: [1.0, 0.0, 0.0, 0.0], ..NO_OP },
            );
            ui.outlines.push(Outline { ops: vec![circle, bite], ..Outline::DEFAULT });
            let round = style().key("round").outline(OutlineId { n: 1 });
            ui.row(round.left(0.0).top(0.0).w(100.0).h(100.0), |ui| {
                if ui.clicked() {
                    clicks += 1;
                }
            });
        });
    }
    assert_eq!(clicks, 1);
}

/// The distance to one shape.
fn shape_distance(shape: f32, a: [f32; 4], b: [f32; 4], x: f32, y: f32) -> f32 {
    let op = OutlineOp::new(SdfOp { head: [shape, 0.0, 0.0, 0.0], a, b }, NO_OP);
    let outline = Outline { ops: vec![op], ..Outline::DEFAULT };
    new_ui().outline_distance(0, &outline, rect(0.0, 0.0, 100.0, 100.0), vec2(x, y))
}

fn about(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.001
}

#[test]
fn distances_to_the_shapes_of_outlines() {
    let none = [0.0; 4];
    // A box of 40 by 20 around 50, 50 with corners of 5
    let boxed = [50.0, 50.0, 20.0, 10.0];
    let five = [5.0; 4];
    assert!(about(shape_distance(1.0, boxed, five, 80.0, 50.0), 10.0));
    assert!(about(shape_distance(1.0, boxed, five, 50.0, 50.0), -10.0));
    // The corner itself is outside: 5 √2 - 5
    assert!(about(shape_distance(1.0, boxed, five, 70.0, 60.0), 2.0711));
    assert!(about(shape_distance(2.0, [0.0, 0.0, 10.0, 0.0], [2.0, 0.0, 0.0, 0.0], 13.0, 4.0), 3.0));
    assert!(about(shape_distance(3.0, [0.0, 0.0, 20.0, 10.0], none, 20.0, 0.0), 0.0));
    assert!(shape_distance(3.0, [0.0, 0.0, 20.0, 10.0], none, 0.0, 11.0) > 0.0);
    // Either way around
    assert!(about(shape_distance(5.0, [0.0, 0.0, 10.0, 0.0], [0.0, 10.0, 0.0, 0.0], 2.0, 3.0), -2.0));
    assert!(about(shape_distance(5.0, [0.0, 0.0, 0.0, 10.0], [10.0, 0.0, 0.0, 0.0], 2.0, -3.0), 3.0));
    // Four points at 10 with notches at 2: on the diagonal it ends early
    let star = [0.0, 0.0, 10.0, 2.0];
    let four = [4.0, 0.0, 0.0, 0.0];
    assert!(shape_distance(4.0, star, four, 0.0, -9.5) < 0.0 && shape_distance(4.0, star, four, 3.0, 3.0) > 0.0);
    assert!(shape_distance(4.0, star, [4.0, 0.125, 0.0, 0.0], 3.0, 3.0) < 0.0);
    // An arc of radius 10 and 2 to each side that has its middle at the bottom and goes an eighth further to both sides
    let arc = [0.0, 0.0, 10.0, 2.0];
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let eighth = [0.0, 1.0, half, half];
    assert!(about(shape_distance(6.0, arc, eighth, 0.0, 10.0), -2.0));
    assert!(about(shape_distance(6.0, arc, eighth, 0.0, 5.0), 3.0));
    // To the right only its end is near, at 7.071, 7.071
    assert!(about(shape_distance(6.0, arc, eighth, 10.0, 0.0), 5.6537));
    assert!(about(shape_distance(6.0, arc, eighth, 7.071068, 7.071068), -2.0));
}

fn outline_has(ui: &Ui, o: OutlineId, x: f32, y: f32) -> bool {
    ui.outline_distance(0, &ui.outlines[o.n as usize - 1], rect(0.0, 0.0, 100.0, 100.0), vec2(x, y)) <= 0.0
}

#[test]
fn an_arc_is_there_from_nothing_to_a_whole_circle() {
    let mut ui = new_ui();
    for (sweep, right, left, up) in
        [(0.0, false, false, true), (0.5, true, false, true), (-0.5, false, true, true), (1.0, true, true, true)]
    {
        let id = ui.outline(|s| s.arc(vec2(50.0, 50.0), 30.0, -0.25, sweep, 6.0, SdfJoin::DEFAULT));
        assert!(outline_has(&ui, id, 80.0, 50.0) == right && outline_has(&ui, id, 20.0, 50.0) == left);
        assert!(outline_has(&ui, id, 50.0, 20.0) == up && outline_has(&ui, id, 50.0, 80.0) == (sweep != 0.0));
        assert!(!outline_has(&ui, id, 50.0, 50.0));
    }
}

#[test]
fn whats_above_a_modal_node_still_works_whats_below_doesnt() {
    let mut ui = new_ui();
    let mut log = String::new();
    let batches = [
        vec![],
        vec![press_at(5.0, 5.0, 1), release_at(5.0, 5.0)],
        vec![press_at(105.0, 5.0, 1), release_at(105.0, 5.0)],
        vec![type_key(Key::Tab, Mods::DEFAULT)],
    ];
    for batch in batches {
        frame_of(&mut ui, batch, 0.0, |ui| {
            if test_button(ui, "below", 0.0, 0.0, 40.0, 20.0) {
                log += "below ";
            }
            let floating = style().top(0.0).w(50.0).h(50.0);
            ui.col(floating.clone().key("dialog").place(Place::Center).modal(true).left(200.0), |ui| {
                test_button(ui, "ok", 200.0, 0.0, 40.0, 20.0);
            });
            ui.col(floating.key("toast").place(Place::Window).left(100.0), |ui| {
                if test_button(ui, "undo", 100.0, 0.0, 40.0, 20.0) {
                    log += "undo ";
                }
            });
        });
    }
    assert!(log == "undo " && ui.focus == id_of(top_id("dialog"), b"ok"));
}

#[test]
fn hidden_and_answers_from_the_system() {
    let mut ui = new_ui();
    ui.begin(vec![Event::Visible(false), Event::Answer { key: "save".into(), answer: Answer::Cancelled }], 0.0);
    assert!(ui.hidden && matches!(ui.answer("save"), Some(Answer::Cancelled)));
    ui.begin(vec![Event::Visible(true)], 0.0);
    assert!(!ui.hidden);
}
