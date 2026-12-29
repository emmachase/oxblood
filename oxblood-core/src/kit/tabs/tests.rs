use crate::{test_support::*, *};

const PLAIN: Mods = Mods::DEFAULT;
const MOVES: Mods = Mods { ctrl: true, shift: true, ..Mods::DEFAULT };

struct TabApp {
    tab: usize,
    names: Vec<String>,
    w: f32,
    closable: bool,
    moves: usize,
}

impl TabApp {
    fn new(tab: usize) -> Self {
        Self { tab, names: ["a", "b", "c", "d"].map(String::from).to_vec(), w: 300.0, closable: false, moves: 0 }
    }
}

/// Tabs of one letter are 8.4 wide with 12 at both sides.
fn tabs_view(ui: &mut Ui, app: &mut TabApp) {
    let how = TabsLook::DEFAULT.closable(app.closable).reorder(true).style(style().w(app.w));
    ui.tabs("t", &mut app.tab, &app.names, how);
    if let Some(i) = ui.closed("t", &mut app.tab) {
        app.names.remove(i);
    }
    if let Some(m) = ui.reordered("t") {
        m.apply(&mut app.names);
        app.tab = m.follow(app.tab);
        app.moves += 1;
    }
}

fn tabs_run(ui: &mut Ui, app: &mut TabApp, e: Vec<Event>) {
    kit_frame(ui, e, ui.now + 0.5, |ui| tabs_view(ui, app));
    kit_frame(ui, vec![], ui.now + 0.5, |ui| tabs_view(ui, app));
}

fn shown(ui: &Ui, name: &str) -> Rect {
    ui.kept[ui.nodes[named(ui, name).node as usize].kept as usize].shown
}

fn click(x: f32, y: f32) -> Vec<Event> {
    vec![kit_press(x, y, PLAIN), kit_let_go(x, y, PLAIN)]
}

const TAB_W: f32 = 32.4;

#[test]
fn pressing_a_tab_chooses_it_and_the_marker_goes_there() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TabApp::new(0);
    // The first frame has the marker already
    kit_frame(ui, vec![], 0.0, |ui| tabs_view(ui, app));
    assert!(near_to(tab_seen(ui, "marker", "").x, 8.0) && near_to(tab_seen(ui, "marker", "").w, TAB_W - 16.0));
    assert!(near_to(tab_seen(ui, "tab", "b").x, TAB_W) && near_to(tab_seen(ui, "tab", "b").w, TAB_W));
    tabs_run(ui, app, click(TAB_W * 2.5, 10.0));
    assert!(app.tab == 2 && near_to(tab_seen(ui, "marker", "").x, TAB_W * 2.0 + 8.0));
    let c = named(ui, "c");
    let meaning = &ui.said[c.said as usize].meaning;
    assert!(c.role == Role::Tab && meaning.selected && meaning.pos == 3 && ui.focus == c.id);
}

#[test]
fn arrow_keys_go_through_tabs_and_tab_only_stops_at_the_chosen_one() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TabApp::new(1);
    tabs_run(ui, app, vec![]);
    tabs_run(ui, app, vec![type_key(Key::Tab, PLAIN)]);
    assert_eq!(ui.focus, named(ui, "b").id);
    let steps = [
        (Key::Right, 2),
        (Key::Right, 3),
        (Key::Right, 3),
        (Key::Home, 0),
        (Key::Left, 0),
        (Key::End, 3),
        (Key::Left, 2),
    ];
    for (key, want) in steps {
        tabs_run(ui, app, vec![type_key(key, PLAIN)]);
        assert!(app.tab == want && ui.focus == named(ui, &app.names[want]).id);
    }
}

#[test]
fn tabs_close_by_their_cross_and_by_delete() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TabApp { closable: true, ..TabApp::new(2) };
    tabs_run(ui, app, vec![]);
    let x = tab_seen(ui, "tab", "a").right() - 16.0;
    tabs_run(ui, app, click(x, 16.0));
    // Another one closed: what's shown stays
    assert!(app.names.len() == 3 && app.names[0] == "b" && app.tab == 1);
    tabs_run(ui, app, vec![type_key(Key::Tab, PLAIN)]);
    tabs_run(ui, app, vec![type_key(Key::Delete, PLAIN)]);
    assert!(app.names.len() == 2 && app.names[app.tab] == "d" && ui.focus == named(ui, "d").id);
    tabs_run(ui, app, vec![type_key(Key::Delete, PLAIN)]);
    assert!(app.names.len() == 1 && app.tab == 0 && ui.focus == named(ui, "b").id);
}

#[test]
fn tabs_are_dragged_to_another_place_or_moved_with_keys() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TabApp::new(0);
    tabs_run(ui, app, vec![]);
    kit_frame(ui, vec![kit_press(10.0, 10.0, PLAIN)], ui.now + 0.5, |ui| tabs_view(ui, app));
    tabs_run(ui, app, vec![Event::Move(vec2(64.0, 10.0))]);
    // Its right edge at 86 is beyond the middle of c, which made room
    assert!(near_to(tab_seen(ui, "tab", "a").x, 54.0) && near_to(tab_seen(ui, "tab", "b").x, 0.0));
    assert!(near_to(tab_seen(ui, "tab", "c").x, TAB_W) && near_to(tab_seen(ui, "tab", "d").x, TAB_W * 3.0));
    assert!(near_to(tab_seen(ui, "marker", "").x, 62.0));
    tabs_run(ui, app, vec![kit_let_go(64.0, 10.0, PLAIN)]);
    assert!(app.moves == 1 && app.names[2] == "a" && app.names[0] == "b" && app.tab == 2);
    assert!(near_to(tab_seen(ui, "tab", "a").x, TAB_W * 2.0) && near_to(tab_seen(ui, "tab", "d").x, TAB_W * 3.0));
    tabs_run(ui, app, vec![type_key(Key::Left, MOVES)]);
    assert!(app.names[1] == "a" && app.tab == 1 && app.moves == 2);
}

#[test]
fn tabs_that_dont_fit_scroll_and_the_chosen_one_is_in_view() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TabApp { w: 80.0, ..TabApp::new(3) };
    kit_frame(ui, vec![], 0.0, |ui| tabs_view(ui, app));
    // 129.6 in 80
    assert!(near_to(tab_seen(ui, "tab", "d").right(), 80.0));
    tabs_run(ui, app, vec![wheel_at(40.0, 10.0, -500.0, true)]);
    assert!(near_to(tab_seen(ui, "tab", "a").x, 0.0));
    tabs_run(ui, app, vec![type_key(Key::Tab, PLAIN)]);
    tabs_run(ui, app, vec![type_key(Key::Home, PLAIN)]);
    tabs_run(ui, app, vec![type_key(Key::End, PLAIN)]);
    assert!(near_to(tab_seen(ui, "tab", "d").right(), 80.0));
    app.names.clear();
    app.tab = 0;
    tabs_run(ui, app, vec![]);
    assert_eq!(tab_seen(ui, "marker", "").w, -1.0);
    app.names = ["", "A very long label that is much wider than all of the tabs may be"].map(String::from).to_vec();
    tabs_run(ui, app, vec![]);
    assert!(tab_seen(ui, "tab", &app.names[1]).w > 500.0);
}

fn pages_view(ui: &mut Ui, page: usize, keep: bool, called: &mut Vec<usize>) {
    called.clear();
    ui.pages("p", page, 3, PagesLook::DEFAULT.keep(keep).style(style().w(200.0).h(100.0)), |ui, i| {
        called.push(i);
        ui.scroll(style().h(Len::Fill), |ui| ui.block(style().h(500.0).label(format!("page {i}"))));
    });
}

#[test]
fn pages_are_declared_while_theyre_shown_and_kept_ones_stay_as_they_were() {
    for keep in [false, true] {
        let ui = &mut kit_ui(400.0, 300.0);
        let called = &mut vec![];
        kit_frame(ui, vec![], 0.1, |ui| pages_view(ui, 0, keep, called));
        kit_frame(ui, vec![wheel_at(50.0, 50.0, 120.0, true)], 0.2, |ui| pages_view(ui, 0, keep, called));
        assert!(named(ui, "page 0").bounds.y == -120.0 && called.len() == 1);
        for _ in 0..3 {
            kit_frame(ui, vec![], ui.now + 0.1, |ui| pages_view(ui, 2, keep, called));
        }
        assert_eq!(called.len(), if keep { 2 } else { 1 });
        assert_eq!(named(ui, "page 2").bounds, rect(0.0, 0.0, 200.0, 500.0));
        assert!(!keep || (named(ui, "page 0").disabled && named(ui, "page 0").visible.w == 0.0));
        kit_frame(ui, vec![], ui.now + 0.1, |ui| pages_view(ui, 0, keep, called));
        assert_eq!(named(ui, "page 0").bounds, rect(0.0, if keep { -120.0 } else { 0.0 }, 200.0, 500.0));
    }
}

#[test]
fn tabs_without_a_chosen_one_let_the_keyboard_in() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut TabApp::new(9);
    tabs_run(ui, app, vec![]);
    tabs_run(ui, app, vec![type_key(Key::Tab, PLAIN)]);
    assert!(app.tab == 9 && ui.focus == named(ui, "a").id);
    tabs_run(ui, app, vec![type_key(Key::Right, PLAIN)]);
    assert!(app.tab == 0 && ui.focus == named(ui, "a").id);
    app.tab = 9;
    tabs_run(ui, app, vec![type_key(Key::Enter, PLAIN)]);
    assert_eq!(app.tab, 0);
}

struct CardApp {
    tab: usize,
    ids: Vec<u64>,
    closable: bool,
    on: String,
}

/// Tabs of a block 40 wide and 30 high above a letter.
fn cards_view(ui: &mut Ui, app: &mut CardApp) {
    app.on.clear();
    let how = TabsLook::DEFAULT
        .ids(app.ids.clone())
        .closable(app.closable)
        .reorder(true)
        .tab(style().flow(Flow::Column).gap(2.0));
    let chosen = ui.tabs_of("c", app.tab, app.ids.len(), how, |ui, i, is_on| {
        if is_on {
            app.on.push_str(&app.ids[i].to_string());
        }
        ui.block(style().w(40.0).h(30.0));
        ui.text(&format!("n{}", app.ids[i]), style());
    });
    if let Some(i) = chosen {
        app.tab = i;
    }
    if let Some(i) = ui.closed("c", &mut app.tab) {
        app.ids.remove(i);
    }
    if let Some(m) = ui.reordered("c") {
        m.apply(&mut app.ids);
        app.tab = m.follow(app.tab);
    }
}

fn cards_run(ui: &mut Ui, app: &mut CardApp, e: Vec<Event>) {
    kit_frame(ui, e, ui.now + 0.5, |ui| cards_view(ui, app));
    kit_frame(ui, vec![], ui.now + 0.5, |ui| cards_view(ui, app));
}

#[test]
fn tabs_with_anything_in_them_are_chosen_moved_and_closed_like_others() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut CardApp { tab: 0, ids: vec![7, 8, 9], closable: false, on: String::new() };
    cards_run(ui, app, vec![]);
    // One above the other, with 12 at the sides, and the marker below
    let first = shown(ui, "n7");
    assert!(near_to(first.w, 64.0) && first.h > 50.0);
    assert!(near_to(tab_seen(ui, "marker", "").bottom(), first.bottom()));
    assert!(app.on == "7" && ui.said[named(ui, "n9").said as usize].meaning.count == 3);

    cards_run(ui, app, click(64.0 * 1.5, 20.0));
    assert!(app.tab == 1 && app.on == "8" && ui.focus == named(ui, "n8").id);
    assert!(near_to(tab_seen(ui, "marker", "").x, 72.0));
    cards_run(ui, app, vec![type_key(Key::Right, PLAIN)]);
    assert!(app.tab == 2 && ui.focus == named(ui, "n9").id);

    // Dragged to the front, the strip stays as high as it was
    let high = tab_seen(ui, "tabs", "c").h;
    kit_frame(ui, vec![kit_press(64.0 * 2.5, 20.0, PLAIN)], ui.now + 0.5, |ui| cards_view(ui, app));
    cards_run(ui, app, vec![Event::Move(vec2(20.0, 20.0))]);
    assert!(near_to(tab_seen(ui, "tabs", "c").h, high));
    cards_run(ui, app, vec![kit_let_go(20.0, 20.0, PLAIN)]);
    assert!(app.ids == [9, 7, 8] && app.tab == 0);

    // The cross isn't a part of the name
    app.closable = true;
    cards_run(ui, app, vec![]);
    assert_eq!(named(ui, "n9").role, Role::Tab);
    cards_run(ui, app, vec![type_key(Key::Delete, PLAIN)]);
    assert_eq!(app.ids, [7, 8]);
}

struct DotsApp {
    tab: usize,
    h: f32,
    bare: bool,
    order: Vec<u64>,
}

/// Bare dots 20 high, 6 apart, 10 from the top, in room for `h`.
fn dots_view(ui: &mut Ui, app: &mut DotsApp) {
    let how = TabsLook::DEFAULT
        .ids(app.order.clone())
        .names(app.order.iter().map(|i| format!("Page {i}")).collect::<Vec<_>>())
        .bare(app.bare)
        .reorder(true)
        .marker(style().w(Len::Fill).z(-1).pad_y(0.0))
        .tab(style().min_h(20.0).pad_y(0.0))
        .style(style().flow(Flow::Column).gap(6.0).pad_t(10.0).h(app.h).w(60.0).label("Pages"));
    let chosen = ui.tabs_of("dots", app.tab, app.order.len(), how, |ui, _, on| {
        ui.block(style().w(8.0).h(8.0).scale(if on { 1.5 } else { 1.0 }));
    });
    if let Some(i) = chosen {
        app.tab = i;
    }
    if let Some(m) = ui.reordered("dots") {
        m.apply(&mut app.order);
        app.tab = m.follow(app.tab);
    }
}

fn dots_run(ui: &mut Ui, app: &mut DotsApp, e: Vec<Event>) {
    kit_frame(ui, e, ui.now + 0.5, |ui| dots_view(ui, app));
    kit_frame(ui, vec![], ui.now + 0.5, |ui| dots_view(ui, app));
}

#[test]
fn stacked_tabs_have_names_of_their_own_go_by_up_and_down_and_are_dragged_up_and_down() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut DotsApp { tab: 0, h: 200.0, bare: false, order: vec![1, 2, 3, 4] };
    dots_run(ui, app, vec![]);
    let high = shown(ui, "Page 1");
    let next = shown(ui, "Page 2");
    assert!(near_to(high.y, 10.0) && near_to(next.y, high.bottom() + 6.0) && near_to(high.w, 60.0));
    assert_eq!(named(ui, "Pages").role, Role::TabList);
    // As big as the tab and behind it
    let mark = tab_seen(ui, "marker", "");
    assert!(near_to(mark.y, high.y) && near_to(mark.h, high.h) && near_to(mark.w, high.w));

    dots_run(ui, app, vec![type_key(Key::Tab, PLAIN)]);
    for (key, want) in [(Key::Down, 1), (Key::Right, 1), (Key::Up, 0), (Key::End, 3), (Key::Home, 0)] {
        dots_run(ui, app, vec![type_key(key, PLAIN)]);
        assert!(app.tab == want && ui.focus == named(ui, &format!("Page {}", want + 1)).id);
    }

    let mid = high.center();
    let step = next.y - high.y;
    kit_frame(ui, vec![kit_press(mid.x, mid.y, PLAIN)], ui.now + 0.5, |ui| dots_view(ui, app));
    dots_run(ui, app, vec![Event::Move(vec2(mid.x, mid.y + step * 1.2))]);
    assert!(near_to(shown(ui, "Page 2").y, 10.0));
    dots_run(ui, app, vec![kit_let_go(mid.x, mid.y + step * 1.2, PLAIN)]);
    assert!(app.order == [2, 1, 3, 4] && app.tab == 1);
    dots_run(ui, app, vec![type_key(Key::Up, MOVES)]);
    assert!(app.order == [1, 2, 3, 4] && app.tab == 0);
}

#[test]
fn bare_tabs_have_no_marker_and_stacked_ones_scroll_to_the_chosen_one() {
    let ui = &mut kit_ui(400.0, 300.0);
    let app = &mut DotsApp { tab: 3, h: 60.0, bare: true, order: vec![1, 2, 3, 4] };
    dots_run(ui, app, vec![]);
    assert_eq!(tab_seen(ui, "marker", "").w, -1.0);
    let last = shown(ui, "Page 4");
    assert!(last.y >= 0.0 && last.bottom() <= 60.5);
}

#[test]
fn a_tab_thats_picked_by_something_in_one_is_the_chosen_one() {
    let ui = &mut kit_ui(400.0, 300.0);
    let mut tab = 0;
    let mut told = vec![];
    // The button in the first one, then the second tab itself
    for (x, y, now) in [(-1.0, -1.0, 0), (20.0, 10.0, 2), (130.0, 40.0, 1)] {
        let at = vec2(x, y);
        for e in [Event::Move(at), kit_press(x, y, PLAIN), kit_let_go(x, y, PLAIN), Event::Move(at)] {
            kit_frame(ui, vec![e], ui.now + 0.5, |ui| {
                let how = TabsLook::DEFAULT.tab(style().flow(Flow::Column).gap(0.01).pad_x(0.0).pad_y(0.0));
                let chosen = ui.tabs_of("t", tab, 3, how, |ui, i, _| {
                    if ui.button("Last", style().key(format!("last {i}")).w(100.0).h(20.0)) {
                        tab = 2;
                    }
                    ui.block(style().w(100.0).h(40.0).label(format!("tab {i}")));
                });
                if let Some(i) = chosen {
                    told.push(i);
                    tab = i;
                }
            });
        }
        assert_eq!(tab, now);
    }
    assert_eq!(told, [1]);
}
