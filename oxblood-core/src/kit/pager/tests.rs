use crate::{test_support::*, *};

defaults! {
    struct PagerApp {
        page: usize = 0,
        count: usize = 3,
        across: bool = false,
        keep: bool = false,
        /// It's in a page of 150 that scrolls
        inside: bool = false,
        called: Vec<usize> = Vec::new(),
        at: f32 = -1.0,
        h: f32 = 100.0,
    }
}

/// Pages of 200 x 100, of which the second one scrolls itself.
fn pager_view(ui: &mut Ui, app: &mut PagerApp) {
    ui.start(style().key("around").w(200.0).h(app.h).scroll_y(app.inside));
    app.called.clear();
    let how = PagerLook::DEFAULT.across(app.across).keep(app.keep).style(style().w(200.0).h(app.h));
    let turned = ui.pager("p", app.page, app.count, how, |ui, i| {
        app.called.push(i);
        ui.col(style().fill().scroll_y(true), |ui| {
            ui.block(style().h(if i == 1 { 150.0 } else { 40.0 }).label(format!("page {i}")));
        });
    });
    if let Some(to) = turned {
        app.page = to;
    }
    app.at = ui.pager_at("p");
    if app.inside {
        ui.block(style().h(50.0));
    }
    ui.shut();
}

fn pager_run(ui: &mut Ui, app: &mut PagerApp, e: Vec<Event>, secs: f64) {
    kit_frame(ui, e, ui.now + secs, |ui| pager_view(ui, app));
}

/// Lets everything come to rest.
fn pager_rest(ui: &mut Ui, app: &mut PagerApp) {
    for _ in 0..150 {
        pager_run(ui, app, vec![], 0.01);
    }
}

fn pager_turn(dx: f32, dy: f32, phase: Phase) -> Event {
    Event::Wheel { at: vec2(50.0, 50.0), dx, dy, precise: phase != Phase::Notch, mods: Mods::DEFAULT, phase }
}

/// Where page `i` is painted.
fn page_at(ui: &Ui, i: usize) -> Vec2 {
    let label = format!("page {i}");
    let Some(x) = ui.nodes.iter().find(|x| x.style.label == *label) else { return vec2(-1.0, -1.0) };
    let up = |n: u32| ui.nodes[n as usize].parent;
    let r = ui.kept[ui.nodes[up(up(x.parent)) as usize].kept as usize].shown;
    vec2(r.x, r.y)
}

fn pager_ui() -> Ui {
    let mut ui = kit_ui(400.0, 300.0);
    ui.reduced_motion = false;
    ui
}

#[test]
fn one_scroll_turns_one_page_however_long_it_is() {
    let ui = &mut pager_ui();
    let app = &mut PagerApp::default();
    pager_rest(ui, app);
    assert_eq!(app.called, [0]);
    // The page follows the fingers, with the next one behind it
    pager_run(ui, app, vec![pager_turn(0.0, 20.0, Phase::Moving)], 0.01);
    assert!(app.page == 0 && app.called == [0, 1] && page_at(ui, 0).y == -20.0 && page_at(ui, 1).y == 80.0);
    // Too short, so it goes back
    pager_run(ui, app, vec![pager_turn(0.0, 0.0, Phase::Ended)], 0.01);
    pager_run(ui, app, vec![], 0.02);
    // With the speed of the fingers at first
    assert!(page_at(ui, 0).y < 0.0 && page_at(ui, 0).y > -50.0);
    pager_rest(ui, app);
    assert!(app.page == 0 && app.called == [0] && page_at(ui, 0).y == 0.0);

    for _ in 0..5 {
        pager_run(ui, app, vec![pager_turn(0.0, 30.0, Phase::Moving)], 0.01);
    }
    assert!(app.page == 1 && app.called == [0, 1]);
    for _ in 0..15 {
        pager_run(ui, app, vec![pager_turn(0.0, 30.0, Phase::Moving)], 0.01);
    }
    assert_eq!(app.page, 1);
    pager_run(ui, app, vec![pager_turn(0.0, 0.0, Phase::Ended)], 0.01);
    pager_rest(ui, app);
    assert!(app.page == 1 && app.called == [1] && page_at(ui, 1).y == 0.0);
}

#[test]
fn what_scrolls_in_a_page_goes_first_and_turning_back_in_one_scroll_works() {
    let ui = &mut pager_ui();
    let app = &mut PagerApp { page: 1, ..PagerApp::DEFAULT };
    pager_rest(ui, app);
    // The page has 50 more
    for _ in 0..5 {
        pager_run(ui, app, vec![pager_turn(0.0, 40.0, Phase::Moving)], 0.01);
    }
    pager_run(ui, app, vec![pager_turn(0.0, 0.0, Phase::Ended)], 0.01);
    assert_eq!(app.page, 1);
    for _ in 0..5 {
        pager_run(ui, app, vec![pager_turn(0.0, 40.0, Phase::Moving)], 0.01);
    }
    assert_eq!(app.page, 2);
    // The fingers turn around
    for _ in 0..5 {
        pager_run(ui, app, vec![pager_turn(0.0, -40.0, Phase::Moving)], 0.01);
    }
    assert_eq!(app.page, 1);
}

#[test]
fn a_notch_turns_a_page_and_a_wheel_that_goes_on_turns_the_next_one_after_a_while() {
    for across in [false, true] {
        let ui = &mut pager_ui();
        let app = &mut PagerApp { count: 4, across, page: 2, ..PagerApp::DEFAULT };
        pager_rest(ui, app);
        pager_run(ui, app, vec![pager_turn(0.0, 48.0, Phase::Notch)], 0.05);
        assert_eq!(app.page, 3);
        pager_rest(ui, app);
        app.page = 0;
        pager_rest(ui, app);
        for _ in 0..4 {
            pager_run(ui, app, vec![pager_turn(0.0, 48.0, Phase::Notch)], 0.05);
        }
        assert_eq!(app.page, 1);
        for _ in 0..7 {
            pager_run(ui, app, vec![pager_turn(0.0, 48.0, Phase::Notch)], 0.05);
        }
        assert_eq!(app.page, 2);
    }
}

#[test]
fn the_new_page_slides_in_after_it_whatever_turned_it_and_however_often_the_frame_is_declared() {
    for (keep, notch) in [(false, false), (false, true), (true, false), (true, true)] {
        let ui = &mut pager_ui();
        let app = &mut PagerApp { keep, ..PagerApp::DEFAULT };
        pager_rest(ui, app);
        if notch {
            pager_run(ui, app, vec![pager_turn(0.0, 48.0, Phase::Notch)], 0.01);
        } else {
            app.page = 1;
            // The app declares it twice
            ui.begin(vec![], ui.now + 0.01);
            pager_view(ui, app);
            ui.declare_again();
            assert_ne!(ui.finish(), Outcome::Painted);
            ui.begin(vec![], ui.now);
            pager_view(ui, app);
            assert_eq!(ui.finish(), Outcome::Painted);
        }
        let mut before = 0.0;
        for _ in 0..5 {
            let (old, new) = (page_at(ui, 0).y, page_at(ui, 1).y);
            assert!(new > 0.0 && new <= 100.0 && (new - old - 100.0).abs() < 0.5);
            assert!(old <= before);
            before = old;
            pager_run(ui, app, vec![], 0.01);
        }
        assert!(before < -5.0);
    }
}

#[test]
fn a_page_thats_turned_while_the_last_one_still_slides_follows_right_behind_it() {
    let ui = &mut pager_ui();
    let app = &mut PagerApp::default();
    pager_rest(ui, app);
    assert_eq!(app.at, 0.0);
    let mut last = 0.0;
    for i in 0..150 {
        if i == 0 || i == 6 {
            app.page += 1;
        }
        pager_run(ui, app, vec![], 0.01);
        assert!(app.at >= last && app.at - last < 0.25);
        last = app.at;
        if i == 6 {
            assert!((page_at(ui, 2).y - page_at(ui, 1).y - 100.0).abs() < 10.0);
        }
    }
    assert_eq!(last, 2.0);
    // Over one that isn't shown it passes that number too
    app.page = 0;
    for _ in 0..150 {
        pager_run(ui, app, vec![], 0.01);
        assert!(app.at <= last && last - app.at < 0.5);
        last = app.at;
    }
    assert_eq!(last, 0.0);
    pager_run(ui, app, vec![pager_turn(0.0, 25.0, Phase::Moving)], 0.01);
    // The fingers rest there
    pager_run(ui, app, vec![], 0.01);
    assert!((app.at - 0.25).abs() < 0.001);
}

/// The pages lie one after the other without a gap, and nothing of them is missing. Gives where the first one is.
fn is_one_sheet(ui: &Ui, app: &PagerApp) -> f32 {
    let size = if app.across { 200.0 } else { app.h };
    let mut start: Option<f32> = None;
    let mut filled = 0.0;
    for &i in &app.called {
        let at = page_at(ui, i);
        let along = if app.across { at.x } else { at.y };
        // One that's kept and out of sight
        if at.x.abs() > 1000.0 || along.abs() >= size {
            continue;
        }
        let first = along - i as f32 * size;
        assert!((*start.get_or_insert(first) - first).abs() < 0.1);
        filled += size - along.abs();
    }
    assert!((filled - size).abs() < 1.1);
    start.unwrap_or(0.0)
}

#[test]
fn over_several_pages_its_one_sheet_also_back_halfway_and_when_the_size_changes() {
    for (across, keep, seen) in [(false, true, true), (true, true, false), (true, false, false)] {
        let ui = &mut pager_ui();
        let app = &mut PagerApp { across, keep, ..PagerApp::DEFAULT };
        pager_rest(ui, app);
        if seen {
            for i in [1, 2, 0] {
                app.page = i;
                pager_rest(ui, app);
            }
        }
        let mut last = 0.0;
        let mut passed = false;
        app.page = 2;
        for _ in 0..150 {
            pager_run(ui, app, vec![], 0.01);
            let at = is_one_sheet(ui, app);
            assert!(at <= last + 0.01);
            last = at;
            if app.at > 0.7 && app.at < 1.3 {
                passed = passed || app.called.contains(&1);
            }
        }
        assert!(passed && app.at == 2.0);

        // Back, and the other way before it's there
        app.page = 0;
        for _ in 0..12 {
            pager_run(ui, app, vec![], 0.01);
            is_one_sheet(ui, app);
        }
        assert!(app.at > 0.1 && app.at < 1.9);
        app.page = 2;
        for _ in 0..150 {
            pager_run(ui, app, vec![], 0.01);
            is_one_sheet(ui, app);
        }
        assert_eq!(app.at, 2.0);

        // A bigger one shows the same place
        app.page = 0;
        for _ in 0..10 {
            pager_run(ui, app, vec![], 0.01);
        }
        let before = app.at;
        app.h = 160.0;
        pager_run(ui, app, vec![], 0.001);
        is_one_sheet(ui, app);
        assert!((app.at - before).abs() < 0.05);
    }
}

#[test]
fn pages_that_come_before_it_leave_the_page_where_it_is() {
    let ui = &mut pager_ui();
    let mut ids: Vec<u64> = vec![7, 8];
    let mut page = 1;
    for i in 0..30 {
        if i == 10 {
            ids = vec![5, 6, 7, 8];
            page = 3;
        }
        kit_frame(ui, vec![], ui.now + 0.01, |ui| {
            let how = PagerLook::DEFAULT.ids(ids.clone()).style(style().w(200.0).h(100.0));
            ui.pager("p", page, ids.len(), how, |ui, i| {
                assert_eq!(i, page);
                ui.block(style().label(format!("page {i}")));
            });
            assert_eq!(ui.pager_at("p"), page as f32);
        });
    }
}

#[test]
fn a_second_swipe_takes_the_pages_where_they_are() {
    let ui = &mut pager_ui();
    let app = &mut PagerApp { page: 1, count: 4, ..PagerApp::DEFAULT };
    pager_rest(ui, app);
    app.page = 2;
    // The third one is under the pointer by then, and the second one would scroll itself
    for _ in 0..15 {
        pager_run(ui, app, vec![], 0.01);
    }
    let before = app.at;
    assert!(before > 1.5 && before < 1.95);
    pager_run(ui, app, vec![pager_turn(0.0, 5.0, Phase::Moving)], 0.01);
    assert!((app.at - before - 0.05).abs() < 0.01);
    pager_run(ui, app, vec![pager_turn(0.0, 0.0, Phase::Ended)], 0.01);
    pager_rest(ui, app);
    assert_eq!(app.at, 2.0);
}

#[test]
fn whats_inside_of_a_page_moves_as_the_theme_says_not_like_the_page() {
    let ui = &mut pager_ui();
    for far in [false, true] {
        for _ in 0..6 {
            kit_frame(ui, vec![], ui.now + 0.01, |ui| {
                let slow = Motion::Spring { response: 3.0, bounce: 0.0 };
                let how = PagerLook::DEFAULT.style(style().w(400.0).h(100.0).motion(slow));
                ui.pager("p", 0, 2, how, |ui, _| {
                    let row = style().w(Len::Fill).justify(if far { Justify::End } else { Justify::Start });
                    ui.row(row, |ui| {
                        ui.block(style().key("dot").w(20.0).h(20.0).opacity(if far { 0.0 } else { 1.0 }));
                    });
                });
            });
        }
    }
    for n in ui.nodes.iter().filter(|n| n.style.key == "dot") {
        let kept = &ui.kept[n.kept as usize];
        assert!(kept.shown.x > 20.0 && kept.shown.x < 300.0);
        let opacity = kept.channels.now[Channel::Opacity as usize];
        assert!(opacity > 0.05 && opacity < 0.7);
    }
}

#[test]
fn a_change_by_the_app_slides_from_the_side_the_page_is_on() {
    for keep in [false, true] {
        let ui = &mut pager_ui();
        let app = &mut PagerApp { across: true, keep, ..PagerApp::DEFAULT };
        pager_rest(ui, app);
        app.page = 2;
        pager_run(ui, app, vec![], 0.01);
        pager_run(ui, app, vec![], 0.03);
        // The one between them comes first
        assert!(page_at(ui, 0).x < 0.0 && page_at(ui, 1).x > 0.0 && page_at(ui, 1).x < 200.0);
        assert!((page_at(ui, 1).x - page_at(ui, 0).x - 200.0).abs() < 0.1);
        pager_rest(ui, app);
        assert_eq!(app.called, if keep { vec![0, 1, 2] } else { vec![2] });
        assert_eq!(page_at(ui, 2).x, 0.0);
        app.page = 0;
        pager_run(ui, app, vec![], 0.01);
        pager_run(ui, app, vec![], 0.03);
        assert!(page_at(ui, 1).x < 0.0 && page_at(ui, 1).x > -200.0 && page_at(ui, 2).x > 0.0);
        pager_rest(ui, app);
        assert_eq!(page_at(ui, 0).x, 0.0);
    }
}

#[test]
fn at_its_ends_and_the_other_way_the_wheel_is_for_whats_around_the_pages() {
    let ui = &mut pager_ui();
    let app = &mut PagerApp { page: 2, inside: true, ..PagerApp::DEFAULT };
    pager_rest(ui, app);
    let around = ui.nodes[ui.nodes[0].first as usize].id;
    pager_run(ui, app, vec![pager_turn(0.0, 30.0, Phase::Moving), pager_turn(0.0, 0.0, Phase::Ended)], 0.01);
    pager_rest(ui, app);
    assert!(app.page == 2 && ui.scroll_now(around).at.y == 30.0);
    // Pages beside each other leave a wheel to a page that scrolls, and take it when there's none
    let app = &mut PagerApp { across: true, inside: true, ..PagerApp::DEFAULT };
    let ui = &mut pager_ui();
    pager_rest(ui, app);
    pager_run(ui, app, vec![pager_turn(0.0, 48.0, Phase::Notch)], 0.01);
    assert_eq!(app.page, 0);
    pager_rest(ui, app);
    assert_eq!(ui.scroll_now(around).at.y, 48.0);
    pager_run(ui, app, vec![pager_turn(70.0, 0.0, Phase::Moving)], 0.01);
    assert_eq!(app.page, 1);
}

#[test]
fn a_page_thats_picked_by_something_in_a_page_is_the_one_thats_shown() {
    let ui = &mut pager_ui();
    let mut page = 0;
    let mut at = -1.0;
    let mut turned = vec![];
    let steps = [
        (vec![], 0),
        (vec![kit_press(20.0, 10.0, Mods::DEFAULT), kit_let_go(20.0, 10.0, Mods::DEFAULT)], 2),
        (vec![pager_turn(0.0, 100.0, Phase::Notch)], 3),
    ];
    for (mut events, want) in steps {
        for _ in 0..150 {
            kit_frame(ui, std::mem::take(&mut events), ui.now + 0.01, |ui| {
                let how = PagerLook::DEFAULT.style(style().w(200.0).h(100.0));
                let to = ui.pager("p", page, 4, how, |ui, i| {
                    if ui.button("Skip one", style().h(30.0)) {
                        page = i + 2;
                    }
                });
                if let Some(to) = to {
                    turned.push(to);
                    page = to;
                }
                at = ui.pager_at("p");
            });
        }
        assert!(page == want && at == page as f32);
    }
    // Only of what the user turned
    assert_eq!(turned, [3]);
}
