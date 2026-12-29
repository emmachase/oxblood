use oxblood_core::{BAR, BAR_CLOSE, Rect, Vec2, rect, rgb, style};

use super::*;
use crate::{
    BarPart, Placement,
    bar::{BarArea, bar_part_at},
    window,
};

fn plain() -> Window {
    headless(WindowOptions::default())
}

#[test]
fn headless_has_its_size_from_the_first_frame() {
    let mut win = headless(window("", 300.0, 200.0));
    assert!(win.frame());
    assert_eq!(win.ui.size, Vec2 { x: 300.0, y: 200.0 });
    win.resize(400.0, 100.0);
    assert!(win.frame());
    assert_eq!(win.ui.size, Vec2 { x: 400.0, y: 100.0 });
}

#[test]
fn the_tree_knows_how_small_and_large_the_user_can_make_the_window() {
    let win = headless(window("", 900.0, 600.0).min_size(420.0, 0.0).max_size(0.0, 800.0));
    assert_eq!((win.ui.least_size, win.ui.most_size), (vec2(420.0, 0.0), vec2(0.0, 800.0)));
    let still = headless(window("", 300.0, 200.0).fixed(true));
    assert_eq!((still.ui.least_size, still.ui.most_size), (vec2(300.0, 200.0), vec2(300.0, 200.0)));
}

#[test]
fn time_only_moves_when_told() {
    let mut win = plain();
    for _ in 0..3 {
        assert!(win.frame() && win.ui.now == 0.0);
    }
    win.pass(0.25);
    assert!(win.frame() && win.ui.now == 0.25);
    assert!(win.frame() && win.ui.now == 0.25);
}

#[test]
fn closing_ends_the_loop_after_one_more_frame() {
    let mut win = plain();
    assert!(win.frame());
    win.send(Event::Close);
    assert!(win.frame() && win.closing);
    assert!(!win.frame() && !win.is_open() && !win.frame());
}

#[test]
fn an_app_can_refuse_to_close_but_not_its_own_close() {
    let mut win = plain();
    assert!(win.frame());
    // Nobody asked yet
    win.keep_open();
    win.send(Event::Close);
    assert!(win.frame() && win.closing);
    win.keep_open();
    assert!(win.frame() && !win.closing);
    win.close();
    win.keep_open();
    assert!(!win.frame());
}

#[test]
fn copy_and_paste_without_a_system() {
    let mut win = plain();
    assert!(win.frame());
    win.ui.requests.push(Request::Copy("text".into()));
    win.ui.requests.push(Request::Paste);
    assert!(win.frame());
    assert_eq!(win.clipboard, "text");
}

#[test]
fn a_request_is_carried_out_once_however_often_the_app_declares() {
    let mut win = plain();
    assert!(win.frame());
    win.queue.clear();
    win.ui.requests.push(Request::Paste);
    win.do_requests();
    win.ui.again = true;
    win.begin_frame();
    win.ui.requests.push(Request::Paste);
    win.do_requests();
    // The second, the first was taken in by the pass
    assert_eq!((win.queue.len(), win.ui.requests.len()), (1, 2));
    win.ui.again = false;
    win.begin_frame();
    assert_eq!(win.asked, 0);
}

#[test]
fn input_that_never_settles_doesnt_stop_the_loop() {
    let mut win = plain();
    for _ in 0..20 {
        assert!(win.frame());
        win.ui.again = true;
    }
    // It's passed on at last, although nothing was painted
    assert!(win.owed || win.passes > 0);
    win.ui.again = false;
    win.passes = 0;
    assert!(win.frame() && !win.owed);
}

#[test]
fn hidden_is_said_once_and_showing_too() {
    let mut win = headless(WindowOptions::default().hidden(true));
    assert!(win.frame() && !win.told);
    win.show();
    assert!(win.frame() && win.told);
    win.hide();
    win.hide();
    assert!(win.frame() && !win.told);
    // Covered counts as well, whatever the platform says about the rest
    win.show();
    win.covered = true;
    assert!(win.frame() && !win.told);
    win.covered = false;
    assert!(win.frame() && win.told);
}

#[test]
fn several_windows_go_on_until_the_last_is_closed() {
    let mut windows = vec![plain(), plain()];
    assert!(frames(&mut windows));
    windows[0].close();
    assert!(frames(&mut windows) && windows.len() == 1);
    windows[0].close();
    assert!(!frames(&mut windows));
}

#[test]
fn the_parts_of_an_own_title_bar() {
    let mut win = headless(window("", 300.0, 200.0));
    for _ in 0..3 {
        assert!(win.frame());
        let small = style().w(40.0).h(30.0);
        win.ui.row(style().key(BAR).w(oxblood_core::Len::Fill).h(30.0), |ui| {
            ui.block(small.clone().key("menu").pressable(true));
            // Only a picture, the window can be moved with it
            ui.block(small.clone().key("logo"));
            ui.block(small.clone().key(BAR_CLOSE).pressable(true));
        });
        win.ui.block(small.key("below").pressable(true));
    }
    let areas = bar_areas(&win.ui);
    assert_eq!(
        areas,
        [
            BarArea { part: BarPart::Bar, rect: rect(0.0, 0.0, 300.0, 30.0) },
            BarArea { part: BarPart::Inside, rect: rect(0.0, 0.0, 40.0, 30.0) },
            BarArea { part: BarPart::Close, rect: rect(80.0, 0.0, 40.0, 30.0) },
        ]
    );
}

#[test]
fn buttons_lie_on_the_bar_and_what_the_app_put_into_it_on_both() {
    let areas = [
        BarArea { part: BarPart::Bar, rect: Rect { x: 0.0, y: 0.0, w: 300.0, h: 30.0 } },
        BarArea { part: BarPart::Close, rect: Rect { x: 260.0, y: 0.0, w: 40.0, h: 30.0 } },
        BarArea { part: BarPart::Inside, rect: Rect { x: 10.0, y: 5.0, w: 50.0, h: 20.0 } },
    ];
    assert_eq!(bar_part_at(&areas, vec2(100.0, 10.0)), Some(BarPart::Bar));
    assert_eq!(bar_part_at(&areas, vec2(280.0, 10.0)), Some(BarPart::Close));
    assert_eq!(bar_part_at(&areas, vec2(20.0, 10.0)), Some(BarPart::Inside));
    assert_eq!(bar_part_at(&areas, vec2(100.0, 40.0)), None);
}

#[test]
fn a_window_doesnt_open_at_a_place_without_a_size_as_a_driven_one_has() {
    assert_eq!(usable(Some(plain().placement())), None);
    assert_eq!(usable(Some(Placement { x: 5, y: 5, w: 300, h: -1, maximized: false })), None);
    assert_eq!(usable(None), None);
    let there = Placement { x: -20, y: 5, w: 300, h: 200, maximized: true };
    assert_eq!(usable(Some(there)), Some(there));
}

#[test]
fn an_apps_own_choice_of_dark_or_light_goes_before_the_systems_until_it_gives_it_back() {
    let red = rgb(0xff0000);
    let mut win = headless(WindowOptions::default().dark(false));
    let (light, dark) = (Theme::light().bg.r, Theme::dark().bg.r);
    assert!(win.frame() && !win.ui.dark && win.ui.theme.bg.r == light);
    win.send(Event::Dark(true));
    assert!(win.frame() && !win.ui.dark && win.ui.theme.bg.r == light);
    win.set_dark(Some(true));
    assert!(win.frame() && win.ui.dark && win.ui.theme.bg.r == dark);
    // The system changes meanwhile, which counts later
    win.send(Event::Dark(false));
    assert!(win.frame() && win.ui.dark && win.ui.theme.bg.r == dark);
    win.set_dark(None);
    assert!(win.frame() && !win.ui.dark && win.ui.theme.bg.r == light);
    win.send(Event::Dark(true));
    assert!(win.frame() && win.ui.dark);
    // Every frame may say the same, and an app's own colors stay
    win.ui.theme.bg = red;
    win.set_dark(None);
    assert!(win.frame() && win.ui.theme.bg.r == red.r);
}

#[test]
fn what_other_threads_send_arrives_in_order() {
    let win = plain();
    let (outbox, inbox) = win.inbox();
    std::thread::spawn(move || outbox.send("one") && outbox.send("two")).join().expect("the thread ends");
    assert_eq!(inbox.take().collect::<Vec<_>>(), ["one", "two"]);
    let (outbox, inbox) = win.inbox();
    drop(inbox);
    assert!(!outbox.send("late"));
}
