use crate::{test_support::*, *};

defaults! {
    struct PopApp {
        open: bool = false,
        inner: bool = false,
        place: Place = Place::Below,
        log: String = String::new(),
        top: f32 = 100.0,
    }
}

fn pop_view(app: &mut PopApp, ui: &mut Ui) {
    ui.col(style().pad_t(app.top).pad_l(100.0).align(Align::Start).w(Len::Fill).h(Len::Fill), |ui| {
        if float_button(ui, "before") {
            app.log.push_str("before ")
        }
        if float_button(ui, "opener") {
            app.open = !app.open
        }
        let closed = ui.popover(app.open, Popover::DEFAULT.anchor(ui.last_id()).place(app.place), |ui| {
            if float_button(ui, "one") {
                app.log.push_str("one ")
            }
            if float_button(ui, "two") {
                app.inner = true
            }
            let closed = ui.popover(
                app.inner,
                Popover::DEFAULT.anchor(ui.last_id()).place(Place::RightOf).style(style().label("inner")),
                |ui| {
                    if float_button(ui, "deep") {
                        ui.close()
                    }
                },
            );
            if closed.is_some() {
                app.inner = false
            }
        });
        if closed.is_some() {
            app.open = false
        }
        if float_button(ui, "after") {
            app.log.push_str("after ")
        }
    });
}

#[test]
fn a_popover_opens_below_its_anchor_closes_by_pressing_anyspot_else_and_that_press_does_nothing_else() {
    let mut ui = float_ui();
    let mut app = PopApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| pop_view(&mut app, ui));
    assert!(!float_there(&ui, "popover"));
    float_go(&mut ui, float_click(vec2(110.0, 140.0)), &mut now, |ui| pop_view(&mut app, ui));
    assert!(app.open);
    // The opener is at 100, 130 and 30 high, the offset is 4
    let r = float_box(&ui, "popover");
    assert!(r.x == 100.0 && r.y == 164.0);
    // Two buttons of 30, a gap of 8 and 12 around
    assert!(r.w == 124.0 && r.h == 92.0);
    assert!(float_focus(&ui) == "one");
    assert!(!ui.focus_shown);
    float_go(&mut ui, float_click(vec2(110.0, 110.0)), &mut now, |ui| pop_view(&mut app, ui));
    assert!(!app.open && app.log == "");
    assert!(!float_there(&ui, "popover"));
    assert!(float_focus(&ui) == "opener");
    // On the opener too: it doesn't open again
    float_go(&mut ui, float_click(vec2(110.0, 140.0)), &mut now, |ui| pop_view(&mut app, ui));
    assert!(app.open);
    float_go(&mut ui, float_click(vec2(110.0, 140.0)), &mut now, |ui| pop_view(&mut app, ui));
    assert!(!app.open);
}

#[test]
fn popovers_in_popovers_close_from_the_top_and_the_focus_goes_back_step_by_step() {
    let mut ui = float_ui();
    let mut app = PopApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| pop_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::Tab), float_tap(Key::Enter)], &mut now, |ui| {
        pop_view(&mut app, ui)
    });
    assert!(app.open && float_focus(&ui) == "one" && ui.focus_shown);
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::Enter)], &mut now, |ui| pop_view(&mut app, ui));
    assert!(app.inner && float_focus(&ui) == "deep");
    let two = float_box(&ui, "two");
    let deep = float_box(&ui, "inner");
    assert!(deep.x == two.right() + 4.0 && deep.y == two.y);
    // Pressing in the outer one closes only the inner one
    let events = float_click(float_mid(&ui, "one"));
    float_go(&mut ui, events, &mut now, |ui| pop_view(&mut app, ui));
    assert!(app.open && !app.inner && app.log == "");
    float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| pop_view(&mut app, ui));
    assert!(float_focus(&ui) == "after");
    app.inner = true;
    float_go(&mut ui, vec![], &mut now, |ui| pop_view(&mut app, ui));
    assert!(float_focus(&ui) == "deep");
    // Closed from inside
    float_go(&mut ui, vec![float_tap(Key::Space)], &mut now, |ui| pop_view(&mut app, ui));
    assert!(app.open && !app.inner);
    app.inner = true;
    float_go(&mut ui, vec![], &mut now, |ui| pop_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| pop_view(&mut app, ui));
    assert!(app.open && !app.inner);
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| pop_view(&mut app, ui));
    assert!(!app.open);
}

#[test]
fn a_popover_flips_spot_theres_no_room_and_grows_out_of_the_side_its_on() {
    let mut ui = float_ui();
    let mut app = PopApp { top: 500.0, open: true, ..PopApp::DEFAULT };
    let mut now = 0.0;
    app.open = false;
    float_go(&mut ui, vec![], &mut now, |ui| pop_view(&mut app, ui));
    app.open = true;
    float_after(&mut ui, 0.016, &mut now, |ui| pop_view(&mut app, ui));
    // The opener is at 530 of 600, so it goes above, ending 4 points over it
    let k = ui.nodes[float_node(&ui, "popover") as usize].kept;
    let to = ui.kept[k as usize].laid;
    assert!(to.y == 530.0 - 4.0 - 92.0);
    // While it grows, its lower edge stays spot it is
    let scale = ui.kept[k as usize].channels.now[6];
    assert!(scale >= 0.95 && scale < 1.0);
    let shown = ui.kept[k as usize].shown;
    let bottom = shown.center().y + shown.h * 0.5 * scale;
    assert!((bottom - to.bottom()).abs() < 0.05);
}

#[test]
fn a_popover_hides_when_its_anchor_scrolls_away_and_comes_back_with_it() {
    let mut ui = float_ui();
    let mut now = 0.0;
    for step in 0..3 {
        let events = if step == 0 {
            vec![]
        } else {
            let dy: f32 = if step == 1 { 200.0 } else { -200.0 };
            vec![Event::Wheel {
                at: vec2(10.0, 90.0),
                dx: 0.0,
                dy,
                precise: true,
                mods: Mods::DEFAULT,
                phase: Phase::Notch,
            }]
        };
        float_go(&mut ui, events, &mut now, |ui| {
            ui.col(style().key("area").w(300.0).h(100.0).scroll_y(true), |ui| {
                float_button(ui, "anchor");
                let closed = ui.popover(true, Popover::DEFAULT.anchor(ui.last_id()), |ui| {
                    float_button(ui, "inside");
                });
                assert!(closed.is_none());
                ui.block(style().h(600.0));
            });
        });
        let n = float_node(&ui, "popover");
        assert!(ui.nodes[n as usize].style.opacity == (if step == 1 { 0.0 } else { 1.0 }));
        // Hidden, it isn't in the way either
        let hit = node_at(&ui, vec2(20.0, 60.0));
        assert!(is_inside(&ui, hit, n) == (step != 1));
    }
}

#[test]
fn something_next_to_a_node_in_a_popover_thats_declared_later_finds_it() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut anchor = 0;
    for _ in 0..2 {
        float_go(&mut ui, vec![], &mut now, |ui| {
            ui.block(style().key("hint").place(Place::RightOf).anchor(anchor).w(20.0).h(10.0));
            ui.col(style().key("panel").place(Place::Window).left(200.0).top(100.0).pad(10.0), |ui| {
                ui.block(style().key("there").w(50.0).h(30.0));
                anchor = ui.last_id()
            });
        })
    }
    assert!(float_box(&ui, "hint") == rect(260.0, 110.0, 20.0, 10.0));
}

#[test]
fn typing_finds_names() {
    let names: &[&str] = &["Apple", "Banana", "Blueberry", "blackberry", "Cherry"];
    assert!(find_typed(&names, 5, "b") == 1);
    // The next one with each press, around the end
    assert!(find_typed(&names, 1, "b") == 2);
    assert!(find_typed(&names, 3, "b") == 1);
    assert!(find_typed(&names, 1, "bb") == 2);
    // More letters stay where they fit
    assert!(find_typed(&names, 2, "bl") == 2);
    assert!(find_typed(&names, 2, "BLA") == 3);
    assert!(find_typed(&names, 0, "x") == 5);
    assert!(find_typed(&&[""; 0][..], 0, "x") == 0);
}

#[test]
fn an_arrow_points_at_the_middle_of_the_anchor_from_any_side() {
    for side in [Place::Below, Place::Above, Place::LeftOf, Place::RightOf] {
        let mut ui = float_ui();
        let mut now = 0.0;
        float_go(&mut ui, vec![], &mut now, |ui| {
            ui.block(style().key("anchor").place(Place::Absolute).left(300.0).top(300.0).w(40.0).h(40.0));
            ui.popover(true, Popover::DEFAULT.anchor(ui.last_id()).place(side).arrow(true), |ui| {
                ui.block(style().w(100.0).h(60.0))
            });
        });
        let n = float_node(&ui, "popover");
        let r = float_box(&ui, "popover");
        // Between the two are the offset of 4 and the arrow of 7
        let tip = match side {
            Place::Below => vec2(320.0, r.y - 5.0),
            Place::Above => vec2(320.0, r.bottom() + 5.0),
            Place::LeftOf => vec2(r.right() + 5.0, 320.0),
            _ => vec2(r.x - 5.0, 320.0),
        };
        assert!(ui.inside_outline(n, tip) && ui.inside_outline(n, r.center()));
        assert!(!ui.inside_outline(n, tip.add(vec2(6.0, 6.0))) || !ui.inside_outline(n, tip.sub(vec2(6.0, 6.0))));
        let gap = if side == Place::Below {
            r.y - 340.0
        } else if side == Place::Above {
            300.0 - r.bottom()
        } else if side == Place::LeftOf {
            300.0 - r.right()
        } else {
            r.x - 340.0
        };
        assert!(gap == 11.0);
    }
}

// A pill whose right edge stays at `right` and that's getting wider, with a popover next to it. `inside` the pill, or
// after it, or declared before all of it.
defaults! {
    #[derive(Clone, Copy)]
    struct PillView {
        w: f32 = 100.0,
        right: f32 = 500.0,
        place: Place = Place::Below,
        align: Align = Align::End,
        spot: u32 = 0,
        open: bool = true,
        anchor: u64 = 0,
    }
}

fn pill_view(v: &mut PillView, ui: &mut Ui) {
    if v.spot == 2 {
        pill_popover(*v, ui, v.anchor)
    }
    ui.row(style().w(v.right).h(Len::Fill).pad_t(200.0), |ui| {
        ui.block(style().w(Len::Fill));
        ui.row(style().key("pill").w(v.w).h(v.w * 0.5), |ui| {
            if v.spot == 0 {
                pill_popover(*v, ui, 0)
            }
        });
        v.anchor = ui.last_id();
        if v.spot == 1 {
            pill_popover(*v, ui, v.anchor)
        }
    });
}

fn pill_popover(v: PillView, ui: &mut Ui, anchor: u64) {
    ui.popover(
        v.open,
        Popover::DEFAULT.anchor(anchor).place(v.place).align(v.align).style(style().w(60.0).h(40.0)),
        |ui| {
            ui.block(style().key("in it").w(10.0).h(10.0));
        },
    );
}

/// How far the popover is from spot it belongs next to the pill as it's seen right now.
fn pill_miss(v: PillView, ui: &Ui) -> f32 {
    let p = float_box(ui, "pill");
    let b = float_box(ui, "popover");
    let beside = matches!(v.place, Place::LeftOf | Place::RightOf);
    let along = match v.align {
        Align::End => {
            if beside {
                b.bottom() - p.bottom()
            } else {
                b.right() - p.right()
            }
        }
        Align::Center => {
            if beside {
                b.center().y - p.center().y
            } else {
                b.center().x - p.center().x
            }
        }
        _ => {
            if beside {
                b.y - p.y
            } else {
                b.x - p.x
            }
        }
    };
    let away = match v.place {
        Place::Below => b.y - p.bottom(),
        Place::Above => p.y - b.bottom(),
        Place::RightOf => b.x - p.right(),
        _ => p.x - b.right(),
    };
    let inner = float_box(ui, "in it");
    along.abs().max((away - 4.0).abs()).max((inner.x - b.x - 12.0).abs())
}

#[test]
fn a_popover_stays_at_the_edge_its_lined_up_with_while_its_anchor_moves() {
    for place in [Place::Below, Place::Above, Place::LeftOf, Place::RightOf] {
        for align in [Align::Start, Align::Center, Align::End] {
            for spot in 0..3 {
                let mut ui = float_ui();
                let mut v = PillView { place, align, spot, ..PillView::DEFAULT };
                let mut now = 0.0;
                // One that comes before its anchor only knows it from the second frame on
                for _ in 0..2 {
                    float_go(&mut ui, vec![], &mut now, |ui| pill_view(&mut v, ui))
                }
                assert!(pill_miss(v, &ui) < 0.02);
                v.w = 160.0;
                let mut moved = false;
                for _ in 0..60 {
                    float_after(&mut ui, 0.016, &mut now, |ui| pill_view(&mut v, ui));
                    let w = float_box(&ui, "pill").w;
                    moved = moved || (w > 110.0 && w < 150.0);
                    assert!(pill_miss(v, &ui) < 0.02);
                }
                assert!(moved && !ui.awake && float_box(&ui, "pill").w == 160.0);
            }
        }
    }
}

#[test]
fn a_popover_at_an_edge_that_doesnt_move_doesnt_move_either_also_while_it_closes() {
    for spot in 0..3 {
        let mut ui = float_ui();
        let mut v = PillView { spot, ..PillView::DEFAULT };
        let mut now = 0.0;
        for _ in 0..2 {
            float_go(&mut ui, vec![], &mut now, |ui| pill_view(&mut v, ui))
        }
        v.w = 160.0;
        let mut closing: u32 = 0;
        for i in 0..12 {
            if i == 4 {
                v.open = false
            }
            float_after(&mut ui, 0.016, &mut now, |ui| pill_view(&mut v, ui));
            for n in 0..ui.nodes.len() {
                if ui.nodes[n as usize].style.key != "popover" {
                    continue;
                }
                let k = ui.nodes[n as usize].kept;
                if ui.kept[k as usize].leaving {
                    closing += 1
                }
                // Closing it shrinks a little toward the middle of the pill, so its left edge is what stays
                let shown = ui.kept[k as usize].shown;
                assert!((shown.center().x - shown.w * 0.5 * ui.kept[k as usize].channels.now[6] - 440.0).abs() < 0.05);
            }
        }
        assert!(closing > 3);
    }
}

#[test]
fn a_popover_that_has_no_room_at_the_windows_edge_stays_in_the_window_while_its_anchor_moves() {
    let mut ui = float_ui();
    let mut v = PillView { w: 20.0, right: 40.0, align: Align::End, ..PillView::DEFAULT };
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| pill_view(&mut v, ui));
    assert!(float_box(&ui, "popover").x == WINDOW_MARGIN);
    v.right = 100.0;
    let mut last = WINDOW_MARGIN;
    for _ in 0..60 {
        float_after(&mut ui, 0.016, &mut now, |ui| pill_view(&mut v, ui));
        let b = float_box(&ui, "popover");
        assert!((b.x - (float_box(&ui, "pill").right() - 60.0).max(WINDOW_MARGIN)).abs() < 0.02);
        assert!(b.x >= last - 0.02);
        last = b.x
    }
    assert!(last == 40.0);
}
