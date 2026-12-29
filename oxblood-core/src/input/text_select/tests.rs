use std::{fmt::Write, rc::Rc};

use super::row_is_declared;
use crate::{test_support::*, *};

// Letters are 6 wide and lines 12 high

fn new_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

fn copied_text(ui: &Ui) -> &str {
    let copied = ui.requests.iter().rev().find_map(|r| if let Request::Copy(t) = r { Some(t.as_str()) } else { None });
    copied.unwrap_or("nothing")
}

/// Texts at y 0, 16 (two beside each other, at x 0 and 36), on a button at 32, and two lines at 48.
fn report_view(ui: &mut Ui, last: &str) {
    ui.col(style().key("report").selectable(true).gap(4.0).w(300.0), |ui| {
        ui.text("abcd", style().key("one"));
        ui.row(style().key("line").gap(6.0), |ui| {
            ui.text("12:40", style().key("time"));
            ui.text("hello you", style().key("said"));
        });
        ui.row(style().key("go").pressable(true), |ui| ui.text("Go", style()));
        ui.text(last, style().key("last"));
    });
    ui.text("outside", style().key("outside"));
}

const LAST: &str = "end one\nend two";

fn report_id(key: &str) -> u64 {
    id_of(top_id("report"), key.as_bytes())
}

/// One frame, and what's selected then.
fn report_after(ui: &mut Ui, mut events: Vec<Event>) -> String {
    loop {
        let now = ui.now + 0.01;
        live_frame(ui, std::mem::take(&mut events), now, |ui| report_view(ui, LAST));
        // One press or release for each frame
        if ui.input.queue.is_empty() {
            return ui.selected_text();
        }
    }
}

fn chosen(ui: &Ui, id: u64) -> (usize, usize) {
    let r = ui.selected_in(ui.find_node(id));
    (r.from, r.to)
}

#[test]
fn a_selection_goes_through_all_texts_of_a_container() {
    let mut ui = new_ui();
    let ui = &mut ui;
    assert_eq!(report_after(ui, vec![]), "");
    // From after the a to after the en of the last line
    let events = vec![press_at(7.0, 5.0, 1), Event::Move(vec2(13.0, 65.0))];
    assert_eq!(report_after(ui, events), "bcd\n12:40 hello you\nend one\nen");
    // A line break is selected after abcd and after the row, but not between what's beside each other
    assert_eq!(chosen(ui, report_id("one")), (1, 5));
    assert_eq!(chosen(ui, id_of(report_id("line"), b"time")), (0, 5));
    assert_eq!(chosen(ui, id_of(report_id("line"), b"said")), (0, 10));
    assert_eq!(chosen(ui, report_id("last")), (0, 10));
    assert!(ui.selected_in(ui.find_node(top_id("outside"))).is_empty());
    report_after(ui, vec![release_at(13.0, 65.0)]);
    let now = ui.now;
    live_frame(ui, vec![type_key(Key::C, WITH_CTRL)], now, |ui| report_view(ui, LAST));
    assert_eq!(copied_text(ui), "bcd\n12:40 hello you\nend one\nen");
    // The other way around, and over a place without text: the nearest
    let events = vec![press_at(13.0, 65.0, 1), Event::Move(vec2(7.0, 5.0))];
    assert_eq!(report_after(ui, events), "bcd\n12:40 hello you\nend one\nen");
    assert_eq!(report_after(ui, vec![Event::Move(vec2(200.0, 5.0))]), "\n12:40 hello you\nend one\nen");
    report_after(ui, vec![release_at(200.0, 5.0)]);
    // It begins beside a text too
    let events = vec![press_at(200.0, 5.0, 1), Event::Move(vec2(17.0, 20.0)), release_at(17.0, 20.0)];
    assert_eq!(report_after(ui, events), "\n12:");
    // What's pressed there isn't for selecting
    let events = vec![press_at(5.0, 37.0, 1), Event::Move(vec2(5.0, 5.0)), release_at(5.0, 5.0)];
    assert_eq!(report_after(ui, events), "");
}

/// Shift and a press.
fn shift_click(x: f32, y: f32) -> Vec<Event> {
    vec![kit_press(x, y, WITH_SHIFT), kit_let_go(x, y, WITH_SHIFT)]
}

#[test]
fn words_lines_shift_and_everything_over_several_texts() {
    let mut ui = new_ui();
    let ui = &mut ui;
    report_after(ui, vec![]);
    // The e of hello, then up into abcd and down into the last text
    assert_eq!(report_after(ui, vec![press_at(45.0, 20.0, 2)]), "hello");
    assert_eq!(report_after(ui, vec![Event::Move(vec2(13.0, 5.0))]), "abcd\n12:40 hello");
    assert_eq!(report_after(ui, vec![Event::Move(vec2(27.0, 53.0))]), "hello you\nend one");
    report_after(ui, vec![release_at(27.0, 53.0)]);
    assert_eq!(report_after(ui, vec![press_at(45.0, 20.0, 3)]), "hello you");
    let events = vec![Event::Move(vec2(1.0, 53.0)), release_at(1.0, 53.0)];
    assert!(report_after(ui, events).starts_with("hello you\nend one"));
    // Shift moves the end that the pointer had, by letters
    assert_eq!(report_after(ui, vec![press_at(7.0, 20.0, 1), release_at(7.0, 20.0)]), "");
    assert_eq!(report_after(ui, shift_click(13.0, 53.0)), "2:40 hello you\nen");
    assert_eq!(report_after(ui, shift_click(13.0, 5.0)), "cd\n1");
    assert_eq!(report_after(ui, vec![type_key(Key::A, WITH_CTRL)]), "abcd\n12:40 hello you\nend one\nend two");
    assert_eq!(report_after(ui, vec![press_at(5.0, 80.0, 1), release_at(5.0, 80.0)]), "");
    // Then nothing is there to select all of
    assert_eq!(report_after(ui, vec![type_key(Key::A, WITH_CTRL)]), "");
}

#[test]
fn a_selection_stays_when_the_text_at_its_end_gets_longer_and_ends_when_its_another_one() {
    let mut ui = new_ui();
    let selected = "bcd\n12:40 hello you\nen";
    let steps = [("end", ""), ("end", selected), ("end of it", selected), ("End of it", "")];
    for (i, (said, seen)) in steps.into_iter().enumerate() {
        let mut events = if i == 1 {
            vec![press_at(7.0, 5.0, 1), Event::Move(vec2(13.0, 53.0)), release_at(13.0, 53.0)]
        } else {
            vec![]
        };
        loop {
            live_frame(&mut ui, std::mem::take(&mut events), i as f64, |ui| report_view(ui, said));
            if ui.input.queue.is_empty() {
                break;
            }
        }
        assert_eq!(ui.selected_text(), seen);
    }
}

#[test]
fn a_button_copies_whats_selected_without_losing_it() {
    let mut ui = new_ui();
    let batches = [
        vec![],
        vec![press_at(1.0, 5.0, 2), release_at(1.0, 5.0)],
        vec![],
        vec![press_at(1.0, 105.0, 1), release_at(1.0, 105.0)],
        vec![],
    ];
    let mut copied = String::new();
    let mut could = String::new();
    for (i, batch) in batches.into_iter().enumerate() {
        live_frame(&mut ui, batch, i as f64, |ui| {
            // Before the text is declared
            let copy = style().key("copy").place(Place::Absolute).top(100.0).left(0.0).w(50.0).h(20.0);
            ui.row(copy.pressable(true).keep_focus(true), |ui| {
                if ui.clicked() {
                    could += &format!("{} ", ui.copy_selected());
                }
            });
            ui.text("some words", style().selectable(true).place(Place::Absolute).left(0.0).top(0.0));
        });
        for r in &ui.requests {
            if let Request::Copy(t) = r {
                copied += t;
            }
        }
    }
    assert!(could == "true " && copied == "some" && ui.has_selected_text());
}

/// Rows of 12, every fifth has two lines, from number `first` on.
struct LogApp {
    lines: Vec<String>,
    first: i64,
    gives: bool,
}

fn log_app(count: usize) -> LogApp {
    LogApp { lines: (0..count).map(log_line).collect(), first: 0, gives: true }
}

fn log_line(i: usize) -> String {
    if i.is_multiple_of(5) { format!("line {i}\nmore") } else { format!("line {i}") }
}

/// 100 points high at the top left, so 8 lines and a bit can be seen.
fn log_shown(ui: &mut Ui, app: &LogApp) {
    let how = Rows { vary: true, first: app.first, style: style().w(200.0).h(100.0).selectable(true), ..Rows::DEFAULT };
    ui.list("log", app.lines.len(), 12.0, how, |ui, i| ui.text(&app.lines[i], style().key("text")));
    if app.gives {
        ui.copy_rows("log", |i| app.lines[i].clone());
    }
}

fn log_after(ui: &mut Ui, app: &LogApp, mut events: Vec<Event>, dt: f64) {
    loop {
        let now = ui.now + dt;
        live_frame(ui, std::mem::take(&mut events), now, |ui| log_shown(ui, app));
        if ui.input.queue.is_empty() {
            return;
        }
    }
}

fn log_copied(ui: &mut Ui, app: &LogApp) -> String {
    let now = ui.now + 0.01;
    live_frame(ui, vec![type_key(Key::C, WITH_CTRL)], now, |ui| log_shown(ui, app));
    copied_text(ui).into()
}

/// Lines `from` to `to` as the app has them.
fn log_lines(from: usize, to: usize) -> String {
    (from..=to).fold(String::new(), |mut out, i| {
        writeln!(out, "{}", log_line(i)).unwrap();
        out
    })
}

fn plain(key: Key) -> Vec<Event> {
    vec![type_key(key, Mods::DEFAULT)]
}

#[test]
fn a_selection_in_a_list_goes_past_whats_in_view_and_outlives_rows() {
    let mut ui = new_ui();
    let ui = &mut ui;
    ui.reduced_motion = true;
    let mut app = log_app(1000);
    log_after(ui, &app, vec![], 0.01);
    // Rows 0 and 5 have two lines, so row 2 is at 36 to 48. After "li".
    log_after(ui, &app, vec![press_at(13.0, 40.0, 1), Event::Move(vec2(25.0, 65.0))], 0.01);
    // Row 4 is at 60, up to "line"
    assert_eq!(log_copied(ui, &app), "ne 2\nline 3\nline");
    // Below the list it scrolls on: 100 points outside are 1000 a second
    log_after(ui, &app, vec![Event::Move(vec2(25.0, 200.0))], 0.01);
    for _ in 0..40 {
        log_after(ui, &app, vec![], 0.05);
    }
    let area = id_of(top_id("log"), AREA_KEY.as_bytes());
    let y = ui.scroll_now(area).at.y;
    assert!(y > 1900.0 && y < 2100.0);
    log_after(ui, &app, vec![release_at(25.0, 200.0)], 0.01);
    assert!(!row_is_declared(ui, ui.find_node(top_id("log")), 2));
    let text = log_copied(ui, &app);
    // 14.4 points for a row: 2000 and the 100 in view are about 145
    let last = ui.input.pick.caret.row as usize;
    assert!(last > 138 && last < 152);
    assert!(text.starts_with(&format!("ne 2\n{}line", log_lines(3, last - 1))));
    assert!(text.len() < format!("ne 2\n{}", log_lines(3, last)).len());
    // Both ends out of view, and more rows
    log_after(ui, &app, plain(Key::End), 0.01);
    app.lines.extend((1000..1100).map(log_line));
    log_after(ui, &app, vec![], 0.01);
    assert!(ui.selected_text().is_empty() && ui.has_selected_text());
    assert_eq!(log_copied(ui, &app), text);
    // Rows dropped from the start, at first some that aren't selected
    app.lines.drain(..2);
    app.first = 2;
    log_after(ui, &app, vec![], 0.01);
    assert_eq!(log_copied(ui, &app), text);
    app.lines.drain(..98);
    app.first = 100;
    log_after(ui, &app, vec![], 0.01);
    let rest = log_copied(ui, &app);
    assert!(rest.starts_with("line 100\nmore\nline 101\n") && text.ends_with(&rest));
    // And seen again when it comes back into view
    log_after(ui, &app, plain(Key::Home), 0.01);
    assert!(ui.selected_text().starts_with("line 100\nmore\nline 101\n"));
    app.lines.drain(..100);
    app.first = 200;
    log_after(ui, &app, vec![], 0.01);
    assert!(!ui.has_selected_text() && log_copied(ui, &app) == "nothing");
}

#[test]
fn in_a_list_shift_reaches_over_rows_that_arent_declared_and_ctrl_a_over_all() {
    let mut ui = new_ui();
    let ui = &mut ui;
    ui.reduced_motion = true;
    let mut app = log_app(1000);
    log_after(ui, &app, vec![], 0.01);
    // Row 1 is at 24
    log_after(ui, &app, vec![press_at(13.0, 30.0, 1), release_at(13.0, 30.0)], 0.01);
    log_after(ui, &app, plain(Key::End), 0.01);
    // The last row ends at 100
    log_after(ui, &app, shift_click(25.0, 95.0), 0.01);
    assert_eq!(log_copied(ui, &app), format!("ne 1\n{}line", log_lines(2, 998)));
    log_after(ui, &app, vec![type_key(Key::A, WITH_CTRL)], 0.01);
    assert_eq!(log_copied(ui, &app) + "\n", log_lines(0, 999));
    // Rows that come later aren't in it
    app.lines.push("late".into());
    log_after(ui, &app, vec![], 0.01);
    assert_eq!(log_copied(ui, &app) + "\n", log_lines(0, 999));
    // From a word far below to the start: the whole word stays selected
    log_after(ui, &app, plain(Key::End), 0.01);
    log_after(ui, &app, vec![press_at(3.0, 80.0, 2)], 0.01);
    assert_eq!(ui.selected_text(), "line");
    log_after(ui, &app, plain(Key::Home), 0.01);
    log_after(ui, &app, vec![Event::Move(vec2(13.0, 30.0)), release_at(13.0, 30.0)], 0.01);
    assert_eq!(log_copied(ui, &app), format!("line 1\n{}line", log_lines(2, 998)));
}

#[test]
fn without_copy_rows_only_declared_rows_are_copied_and_the_lint_hears_of_it() {
    let mut ui = new_ui();
    let mut app = log_app(1000);
    for gives in [true, false] {
        app.gives = gives;
        log_after(&mut ui, &app, vec![], 0.01);
        let events = vec![press_at(1.0, 5.0, 1), release_at(1.0, 5.0), type_key(Key::A, WITH_CTRL)];
        log_after(&mut ui, &app, events, 0.01);
        let missing = ui.list_without_text(ui.find_node(top_id("log")));
        assert_eq!(missing, if gives { None } else { Some(1000) });
    }
    let text = log_copied(&mut ui, &app);
    assert!(text.starts_with("line 0\nmore\nline 1\n") && text.len() < 120);
}

#[test]
fn cells_are_copied_with_tabs_between_them_and_a_list_in_a_container_is_by_itself() {
    let mut ui = new_ui();
    let mut frame = |events: Vec<Event>| {
        let now = ui.now + 0.1;
        live_frame(&mut ui, events, now, |ui| {
            ui.col(style().key("all").selectable(true).w(300.0), |ui| {
                ui.text("Before", style());
                let columns = [column("A", 100.0, ColumnHow::DEFAULT), column("B", 100.0, ColumnHow::DEFAULT)];
                ui.table("t", &columns, 2, 20.0, Rows::DEFAULT, |ui, i| {
                    ui.cell_text(&format!("a{i}"), style());
                    ui.cell(style(), |ui| ui.text(&format!("b{i}"), style()));
                });
                ui.text("After", style());
            });
        });
        let rows = id_of(id_of(top_id("all"), b"t"), TABLE_ROWS.as_bytes());
        (ui.selected_text(), ui.kept[ui.index[&rows] as usize].shown.y)
    };
    frame(vec![]);
    frame(vec![press_at(3.0, 5.0, 1), Event::Move(vec2(150.0, 200.0))]);
    frame(vec![release_at(150.0, 200.0)]);
    let (selected, top) = frame(vec![type_key(Key::A, WITH_CTRL)]);
    // With the names of the columns, but not what's in the rows
    assert_eq!(selected, "Before\nA\tB\nAfter");
    let y = top + 10.0;
    frame(vec![press_at(10.0, y, 1), Event::Move(vec2(290.0, y + 20.0)), release_at(290.0, y + 20.0)]);
    frame(vec![]);
    assert_eq!(frame(vec![]).0, "a0\tb0\na1\tb1");
}

#[test]
fn a_selected_line_break_is_seen_after_a_text_as_within_one() {
    // The same two lines as one text and as two
    let boxes = [false, true].map(|split| {
        let mut ui = new_ui();
        let batches = [vec![], vec![press_at(7.0, 5.0, 1), Event::Move(vec2(13.0, 17.0))], vec![]];
        for (i, batch) in batches.into_iter().enumerate() {
            live_frame(&mut ui, batch, i as f64, |ui| {
                ui.col(style().key("all").selectable(true).w(100.0), |ui| {
                    if split {
                        ui.text("abc", style());
                        ui.text("def", style());
                    } else {
                        ui.text("abc\ndef", style());
                    }
                });
            });
        }
        let color = ui.theme.accent.alpha(SELECTION_ALPHA).pack();
        let quads = ui.scene.quads.iter().filter(|q| q.shape == Shape::Box && q.color == color);
        quads.map(|q| q.rect).collect::<Vec<Rect>>()
    });
    // bc and a quarter of the line's height, then de
    let one = &boxes[0];
    assert!(one.len() == 2 && one[0].x == 6.0 && one[0].w == 15.0 && one[1].w == 12.0);
    assert_eq!(boxes[0], boxes[1]);
}
