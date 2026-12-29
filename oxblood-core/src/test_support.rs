//! Helpers that tests of more than one module share, from `core/src/*_tests.blood` of spectrin.

use std::rc::Rc;

use crate::*;

// From edit_field_tests.blood

/// A whole frame with layout and motion, what a host does. Returns how many passes it took.
pub(crate) fn live_frame(ui: &mut Ui, events: Vec<Event>, now: f64, mut view: impl FnMut(&mut Ui)) -> u32 {
    ui.theme.size = 10.0;
    ui.size = vec2(400.0, 300.0);
    let mut passes = 1;
    ui.begin(events, now);
    loop {
        view(ui);
        if matches!(ui.finish(), Outcome::Painted) {
            return passes;
        }
        ui.begin(Vec::new(), now);
        passes += 1;
        assert!(passes <= PASSES);
    }
}

/// A window whose characters are all as wide.
pub(crate) fn mono_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

/// A key without modifiers.
pub(crate) fn plain_key(key: Key) -> Event {
    Event::KeyDown { key, mods: Mods::DEFAULT, repeat: false }
}

pub(crate) fn typed(text: &str) -> Event {
    Event::Text(text.into())
}

/// Frames until nothing is left to do.
pub(crate) fn live_settle(ui: &mut Ui, start: f64, mut view: impl FnMut(&mut Ui)) {
    for i in 1..200 {
        live_frame(ui, Vec::new(), start + f64::from(i) * 0.016, &mut view);
        if !ui.awake {
            return;
        }
    }
    panic!("still moving");
}

/// Where a node's caret is in the window, if it has one.
pub(crate) fn test_caret(ui: &Ui) -> Option<Rect> {
    let n = ui.nodes.iter().find(|n| matches!(n.style.w, Len::Px(CARET_W)))?;
    Some(ui.kept[n.kept as usize].laid)
}

/// Its left edge without the half that's before the letter, -1 without a caret.
pub(crate) fn test_caret_x(ui: &Ui) -> f32 {
    test_caret(ui).map_or(-1.0, |r| r.x + CARET_W * 0.5)
}

/// The rectangles of what's selected, in the window.
pub(crate) fn test_selected(ui: &Ui) -> Vec<Rect> {
    let marks = ui.nodes.iter().filter(|n| n.style.ghost && n.style.bg.a == 0.4);
    marks.map(|n| ui.kept[n.kept as usize].shown).collect()
}

// From edit_tests.blood

pub(crate) const WITH_CTRL: Mods = Mods { ctrl: true, ..Mods::DEFAULT };

pub(crate) const WITH_SHIFT: Mods = Mods { shift: true, ..Mods::DEFAULT };

/// Numbers that look random and are the same in every run.
pub(crate) struct TestRandom(pub(crate) u64);

impl TestRandom {
    /// The next one, 0 to `end` without `end` itself.
    pub(crate) fn below(&mut self, end: usize) -> usize {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % end as u64) as usize
    }
}

// From edit_text_tests.blood

/// A family of three joined by zero-width joiners (18 bytes), one character to the user.
pub(crate) const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

// From frame_paint_tests.blood

pub(crate) const TENTH: Motion = Motion::Ease { secs: 0.1, x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0 };

/// What a host does for one frame. Returns how many passes it took.
pub(crate) fn play_frame(ui: &mut Ui, events: Vec<Event>, now: f64, mut view: impl FnMut(&mut Ui)) -> u32 {
    let mut passes = 1;
    ui.begin(events, now);
    loop {
        view(ui);
        if ui.finish() == Outcome::Painted {
            return passes;
        }
        assert!(passes < 10);
        passes += 1;
        ui.begin(Vec::new(), now);
    }
}

/// A window of 200 x 100 at 100% with text of 10 points.
pub(crate) fn play_window() -> Ui {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    ui.size = vec2(200.0, 100.0);
    ui.theme.size = 10.0;
    ui
}

// From input_tests.blood

fn input_test_len(l: Len) -> f32 {
    if let Len::Px(x) = l { x } else { 0.0 }
}

/// Layout by hand instead of [`Ui::finish`]: a node's `left`, `top`, `w` and `h` say where it is in the window before
/// scrolling.
fn input_test_layout(ui: &mut Ui) {
    for i in 0..ui.nodes.len() {
        let style = &ui.nodes[i].style;
        let s = rect(or_else(style.left, 0.0), or_else(style.top, 0.0), input_test_len(style.w), input_test_len(style.h));
        let k = ui.nodes[i].kept as usize;
        let p = ui.nodes[i].parent;
        let mut shown = s;
        let mut visible = s;
        ui.nodes[i].rect = s;
        if p != NIL {
            let outer = &ui.nodes[p as usize].style;
            let off = vec2(-or_else(outer.left, 0.0), -or_else(outer.top, 0.0));
            ui.nodes[i].rect = s.offset(off);
        }
        let mut at = p;
        while at != NIL {
            let area = &ui.nodes[at as usize];
            if area.style.scroll_x || area.style.scroll_y {
                let kept = &mut ui.kept[area.kept as usize];
                shown = shown.offset(vec2(-kept.scroll.x, -kept.scroll.y));
                visible = shown.intersect(kept.visible);
                kept.scroll_max.x = kept.scroll_max.x.max(ui.nodes[i].rect.right() - area.rect.w);
                kept.scroll_max.y = kept.scroll_max.y.max(ui.nodes[i].rect.bottom() - area.rect.h);
                break;
            }
            at = area.parent;
        }
        let kept = &mut ui.kept[k];
        kept.shown = shown;
        kept.visible = visible;
        kept.scroll_max = Vec2::DEFAULT;
    }
}

/// A whole frame, what a host does. Returns how many passes it took.
pub(crate) fn frame_of(ui: &mut Ui, events: Vec<Event>, now: f64, mut view: impl FnMut(&mut Ui)) -> u32 {
    ui.begin(events, now);
    let mut passes = 1;
    loop {
        view(ui);
        ui.open.clear();
        if !ui.again {
            input_test_layout(ui);
            arrange(ui);
            settle_input(ui);
            if !ui.again {
                return passes;
            }
        }
        ui.begin(Vec::new(), now);
        passes += 1;
        assert!(passes <= PASSES);
    }
}

pub(crate) fn press_at(x: f32, y: f32, clicks: u32) -> Event {
    Event::Down { at: vec2(x, y), button: MouseButton::Left, clicks, mods: Mods::DEFAULT }
}

pub(crate) fn release_at(x: f32, y: f32) -> Event {
    Event::Up { at: vec2(x, y), button: MouseButton::Left, mods: Mods::DEFAULT }
}

/// A button for tests: a box that says whether it was clicked.
pub(crate) fn test_button(ui: &mut Ui, key: &str, x: f32, y: f32, w: f32, h: f32) -> bool {
    ui.start(Style {
        key: key.into(),
        left: x,
        top: y,
        w: Len::Px(w),
        h: Len::Px(h),
        pressable: true,
        focusable: true,
        ..Style::DEFAULT
    });
    let hit = ui.clicked();
    ui.shut();
    hit
}

/// The id of a node with this key right in the window.
pub(crate) fn top_id(key: &str) -> u64 {
    id_of(id_of(0, b"window"), key.as_bytes())
}

pub(crate) fn type_key(key: Key, mods: Mods) -> Event {
    Event::KeyDown { key, mods, repeat: false }
}

pub(crate) fn wheel_at(x: f32, y: f32, dy: f32, precise: bool) -> Event {
    Event::Wheel { at: vec2(x, y), dx: 0.0, dy, precise, mods: Mods::DEFAULT, phase: Phase::Notch }
}

// From kit_base_tests.blood

/// Presses and lets go at a point.
pub(crate) fn kit_click(ui: &mut Ui, at: Vec2, mut view: impl FnMut(&mut Ui)) {
    kit_run(ui, vec![Event::Move(at)], &mut view);
    kit_run(ui, vec![press_at(at.x, at.y, 1)], &mut view);
    kit_run(ui, vec![release_at(at.x, at.y)], &mut view);
}

pub(crate) fn kit_key(ui: &mut Ui, key: Key, view: impl FnMut(&mut Ui)) {
    kit_run(ui, vec![type_key(key, Mods::DEFAULT)], view);
}

pub(crate) fn kit_look(ui: &Ui, s: &Sem) -> Look {
    ui.kept[ui.nodes[s.node as usize].kept as usize].look()
}

/// One frame with these events, and more until nothing moves.
pub(crate) fn kit_run(ui: &mut Ui, events: Vec<Event>, mut view: impl FnMut(&mut Ui)) {
    ui.begin(events, ui.now + 0.016);
    for _ in 0..400 {
        view(ui);
        if ui.finish() == Outcome::Again {
            ui.begin(Vec::new(), ui.now);
            continue;
        }
        if !ui.unsettled && ui.input.queue.is_empty() {
            return;
        }
        ui.begin(Vec::new(), ui.now + 0.033);
    }
    panic!("it never comes to rest");
}

/// What the widget said about it.
pub(crate) fn kit_said(ui: &Ui, role: Role, name: &str, nth: usize) -> Meaning {
    ui.said[kit_sem(ui, role, name, nth).said as usize].meaning.clone()
}

/// The `nth` one with this role and name, as people and screen readers find it.
pub(crate) fn kit_sem(ui: &Ui, role: Role, name: &str, nth: usize) -> Sem {
    let mut found = ui.semantics().into_iter().filter(|s| s.role == role && s.name == name);
    found.nth(nth).unwrap_or_else(|| panic!("no {} {name:?}", role.name()))
}

// From kit_button_tests.blood

pub(crate) const LONG_LABEL: &str =
    "A label that goes on and on and never seems to end, whatever anybody does about it";

// From kit_field_tests.blood

defaults! {
/// What a view of fields works on, and what came of it.
#[derive(Clone, Debug)]
pub(crate) struct FieldTest {
    pub(crate) text: String = String::new(),
    pub(crate) log: String = String::new(),
}
}

/// The middle of the button with this name.
pub(crate) fn button_at(ui: &Ui, name: &str) -> Vec2 {
    let all = ui.semantics();
    let found = all.iter().find(|s| s.role == Role::Button && s.name == name);
    found.map_or(vec2(-1.0, -1.0), |s| s.bounds.center())
}

pub(crate) fn click_on(p: Vec2) -> Vec<Event> {
    vec![press_at(p.x, p.y, 1), release_at(p.x, p.y)]
}

pub(crate) fn field_box(ui: &Ui, name: &str) -> Rect {
    let n = ui.find_node(id_of(top_id(name), b"field"));
    ui.kept[ui.nodes[n as usize].kept as usize].shown
}

/// Its entry for screen readers.
pub(crate) fn field_sem(ui: &Ui, name: &str) -> Sem {
    let id = id_of(top_id(name), b"field");
    ui.semantics().into_iter().find(|s| s.id == id).expect("the field is there")
}

// From kit_float_tests.blood

/// One frame, `secs` after the last.
pub(crate) fn float_after(ui: &mut Ui, secs: f64, now: &mut f64, view: impl FnMut(&mut Ui)) {
    float_step(ui, Vec::new(), secs, now, view);
}

pub(crate) fn float_box(ui: &Ui, name: &str) -> Rect {
    let n = float_node(ui, name);
    assert!(n != NIL, "nothing is called {name:?}");
    ui.kept[ui.nodes[n as usize].kept as usize].shown
}

/// A button in 100 x 30.
pub(crate) fn float_button(ui: &mut Ui, name: &str) -> bool {
    ui.start(style().label(name).w(100.0).h(30.0).role(Role::Button).pressable(true).focusable(true));
    let hit = ui.clicked();
    ui.shut();
    hit
}

pub(crate) fn float_click(at: Vec2) -> Vec<Event> {
    vec![Event::Move(at), float_press(at), float_release(at)]
}

/// The label or text of what has the focus.
pub(crate) fn float_focus(ui: &Ui) -> String {
    let n = ui.find_node(ui.focus);
    if n == NIL {
        return String::new();
    }
    let style = &ui.nodes[n as usize].style;
    if !style.label.is_empty() {
        return style.label.to_string();
    }
    if !style.key.is_empty() {
        return style.key.to_string();
    }
    ui.text_inside(n as usize)
}

/// Hands out `events` and runs frames until nothing moves, the way a host does.
pub(crate) fn float_go(ui: &mut Ui, events: Vec<Event>, now: &mut f64, mut view: impl FnMut(&mut Ui)) {
    float_step(ui, events, 0.016, now, &mut view);
    let mut frames = 1;
    while ui.awake {
        float_after(ui, 0.016, now, &mut view);
        frames += 1;
        assert!(frames < 400, "it never comes to rest");
    }
}

pub(crate) fn float_key(key: Key, mods: Mods) -> Event {
    Event::KeyDown { key, mods, repeat: false }
}

pub(crate) fn float_mid(ui: &Ui, name: &str) -> Vec2 {
    float_box(ui, name).center()
}

/// The node with this label, key or text that's declared right now, or [`NIL`].
pub(crate) fn float_node(ui: &Ui, name: &str) -> u32 {
    let found = ui.nodes.iter().enumerate().position(|(n, node)| {
        !ui.is_gone(n) && (node.style.label == name || node.style.key == name || ui.text_of(n) == name)
    });
    found.map_or(NIL, |n| n as u32)
}

pub(crate) fn float_press(at: Vec2) -> Event {
    Event::Down { at, button: MouseButton::Left, clicks: 1, mods: Mods::DEFAULT }
}

pub(crate) fn float_release(at: Vec2) -> Event {
    Event::Up { at, button: MouseButton::Left, mods: Mods::DEFAULT }
}

pub(crate) fn float_right(at: Vec2) -> Vec<Event> {
    vec![
        Event::Move(at),
        Event::Down { at, button: MouseButton::Right, clicks: 1, mods: Mods::DEFAULT },
        Event::Up { at, button: MouseButton::Right, mods: Mods::DEFAULT },
    ]
}

pub(crate) fn float_step(
    ui: &mut Ui,
    events: Vec<Event>,
    secs: f64,
    now: &mut f64,
    mut view: impl FnMut(&mut Ui),
) {
    *now += secs;
    ui.begin(events, *now);
    view(ui);
    while ui.finish() == Outcome::Again {
        ui.begin(Vec::new(), *now);
        view(ui);
    }
}

/// A key without modifiers.
pub(crate) fn float_tap(key: Key) -> Event {
    float_key(key, Mods::DEFAULT)
}

pub(crate) fn float_there(ui: &Ui, name: &str) -> bool {
    float_node(ui, name) != NIL
}

pub(crate) fn float_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

// From kit_list_tests.blood

/// 10 rows of 20 with the letters of `names`, which can be selected, dragged and opened.
#[derive(Clone, Debug)]
pub(crate) struct PickApp {
    pub(crate) names: Vec<String>,
    pub(crate) picked: Picked,
    pub(crate) one: usize,
    pub(crate) opened: usize,
    pub(crate) moves: usize,
}

pub(crate) fn kit_at(ui: &Ui, list: u64) -> Scrolled {
    ui.scroll_now(id_of(list, AREA_KEY.as_bytes()))
}

pub(crate) fn near_to(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.06
}

pub(crate) fn pick_app() -> PickApp {
    PickApp {
        names: ('a'..='j').map(String::from).collect(),
        picked: Picked::DEFAULT,
        one: 0,
        opened: 99,
        moves: 0,
    }
}

pub(crate) fn picks_of(app: &PickApp) -> String {
    app.names.iter().enumerate().filter(|(i, _)| app.picked.has(*i)).map(|(_, name)| name.as_str()).collect()
}

/// Its top left in the window, and its height, by index. Not set when it isn't declared.
pub(crate) fn row_seen(ui: &Ui, list: u64, n: i64) -> Rect {
    let inner = id_nth(id_of(list, AREA_KEY.as_bytes()), Role::None.hash(), 0);
    let at = ui.find_node(row_id_of(inner, 0, n));
    if at == NIL {
        return rect(0.0, UNSET, 0.0, 0.0);
    }
    ui.kept[ui.nodes[at as usize].kept as usize].shown
}

// From kit_scroll_tests.blood

/// What a host does for one frame.
pub(crate) fn kit_frame(ui: &mut Ui, events: Vec<Event>, now: f64, mut view: impl FnMut(&mut Ui)) -> u32 {
    ui.begin(events, now);
    let mut passes = 1;
    loop {
        view(ui);
        if ui.finish() == Outcome::Painted {
            return passes;
        }
        ui.begin(Vec::new(), now);
        passes += 1;
        assert!(passes <= PASSES + MOST_PASSES);
    }
}

pub(crate) fn kit_let_go(x: f32, y: f32, mods: Mods) -> Event {
    Event::Up { at: vec2(x, y), button: MouseButton::Left, mods }
}

pub(crate) fn kit_press(x: f32, y: f32, mods: Mods) -> Event {
    Event::Down { at: vec2(x, y), button: MouseButton::Left, clicks: 1, mods }
}

pub(crate) fn kit_ui(w: f32, h: f32) -> Ui {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    ui.size = vec2(w, h);
    ui.reduced_motion = true;
    ui
}

// From kit_tabs_tests.blood

/// Where the thing with this key and label is painted.
pub(crate) fn tab_seen(ui: &Ui, key: &str, label: &str) -> Rect {
    ui.nodes
        .iter()
        .find(|x| x.style.key == *key && x.style.label == *label)
        .map_or(rect(-1.0, -1.0, -1.0, -1.0), |x| ui.kept[x.kept as usize].shown)
}

// From kit_tree_tests.blood

pub(crate) fn named(ui: &Ui, name: &str) -> Sem {
    ui.semantics().into_iter().find(|s| s.name == name).unwrap_or_else(|| Sem::new(0, NIL, NIL, 0, Role::None))
}

// From layout_tests.blood

pub(crate) fn is_near(a: Rect, x: f32, y: f32, w: f32, h: f32) -> bool {
    let near = (a.x - x).abs() < 0.05 && (a.y - y).abs() < 0.05 && (a.w - w).abs() < 0.05 && (a.h - h).abs() < 0.05;
    if !near {
        eprintln!("{} {} {} {}", a.x, a.y, a.w, a.h);
    }
    near
}

/// Declares a window of 400 x 300 with `body` inside and lays it out.
pub(crate) fn test_layout(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ui.theme.size = 10.0;
    ui.size = vec2(400.0, 300.0);
    ui.begin(Vec::new(), 0.0);
    body(ui);
    ui.finish();
}

pub(crate) fn test_node(ui: &Ui, key: &str) -> usize {
    ui.nodes.iter().position(|n| n.style.key == *key).unwrap_or_else(|| panic!("no node {key}"))
}

pub(crate) fn test_rect(ui: &Ui, key: &str) -> Rect {
    ui.nodes[test_node(ui, key)].rect
}

/// Where the buffers of [`layout`] are and how much fits in them, which stays the same when nothing is allocated.
pub(crate) fn layout_buffers(ui: &Ui) -> Vec<(usize, usize)> {
    fn of<T>(v: &Vec<T>) -> (usize, usize) {
        (v.as_ptr().addr(), v.capacity())
    }
    let t = &ui.texts;
    let mut all = vec![
        of(&t.boxes),
        of(&t.flex),
        of(&t.roots),
        of(&t.grid.columns),
        of(&t.grid.free),
        of(&t.looks),
        of(&t.look_of),
        of(&t.scrollers),
        of(&t.paras),
        of(&t.free),
        of(&t.memo),
    ];
    all.extend(t.paras.iter().flat_map(|p| [of(&p.lines), of(&p.words), of(&p.adv), of(&p.sizes)]));
    all
}

// From motion_math_tests.blood

pub(crate) fn near(a: f32, b: f32, off: f32) -> bool {
    (a - b).abs() <= off
}

// From motion_tests.blood

pub(crate) const EASY: Motion = Motion::Ease { secs: 0.4, x1: 0.25, y1: 0.1, x2: 0.25, y2: 1.0 };

/// Starts a frame `dt` seconds after the last, however long that is.
pub(crate) fn after(ui: &mut Ui, dt: f32) {
    ui.begin(Vec::new(), ui.now + f64::from(dt));
    ui.dt = dt;
    ui.nodes[0].rect = rect(0.0, 0.0, ui.size.x, ui.size.y);
}

/// A node at `r` in the open one, with nothing in it.
pub(crate) fn box_at(ui: &mut Ui, r: Rect, style: Style) -> u32 {
    let n = ui.start(style);
    ui.nodes[n as usize].rect = r;
    ui.shut();
    n
}

pub(crate) fn kept_of(ui: &Ui, n: u32) -> Kept {
    // What the app keeps there can't be copied, and nobody asks for it
    Kept { state: None, ..ui.kept[ui.nodes[n as usize].kept as usize] }
}

/// The passes of [`Ui::finish`] that are about motion. Tests set [`Node::rect`] themselves, so layout stays out.
pub(crate) fn run_motion(ui: &mut Ui) {
    ui.open.clear();
    retire(ui);
    move_on(ui);
}

// From paint_tests.blood

pub(crate) const BLUE: Color = rgb(0x0000ff);

pub(crate) const BLUE_PACKED: u32 = 0xffff0000;

pub(crate) const RED: Color = rgb(0xff0000);

pub(crate) const RED_PACKED: u32 = 0xff0000ff;

pub(crate) fn entry(ui: &Ui, i: u32) -> [f32; 4] {
    ui.scene.data[i as usize]
}

/// The `keep` of the first step.
pub(crate) fn first_keep(ui: &Ui) -> u64 {
    match ui.scene.steps[0] {
        Step::Begin { keep, .. } => keep,
        _ => 0,
    }
}

/// A window of 200 x 100 at 100%, declared by the body and painted. Its text is 10 points high.
pub(crate) fn paint_view(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ui.size = vec2(200.0, 100.0);
    ui.theme.size = 10.0;
    ui.sent();
    ui.begin(Vec::new(), 0.0);
    body(ui);
    ui.open.clear();
    ui.motions.whole = true;
    settle_by_hand(ui);
    check_canvases(ui);
    arrange(ui);
    paint(ui);
}

/// Stands in for layout and motion: nodes are at `left`, `top` with their `w` and `h` in points, inside their parent.
fn settle_by_hand(ui: &mut Ui) {
    let px = |len: Len| if let Len::Px(px) = len { px } else { 0.0 };
    ui.texts.paras.clear();
    for n in 0..ui.nodes.len() {
        let node = &ui.nodes[n];
        let (st, parent, k) = (&node.style, node.parent, node.kept as usize);
        let look = st.look();
        let mut r = rect(or_else(st.left, 0.0), or_else(st.top, 0.0), px(st.w), px(st.h));
        ui.nodes[n].rect = r;
        if parent != NIL {
            let up = ui.kept[ui.nodes[parent as usize].kept as usize].shown;
            r = r.offset(vec2(up.x, up.y));
        }
        let mut c = [0.0; CHANNELS];
        c[NOW_SCALE] = look.scale;
        c[NOW_ROTATE] = look.rotate;
        c[NOW_OPACITY] = look.opacity;
        c[NOW_BLUR] = look.blur;
        c[NOW_BORDER] = look.border;
        c[NOW_RADIUS] = look.radius;
        put_color(&mut c, NOW_BG, look.bg);
        put_color(&mut c, NOW_FG, look.fg);
        put_color(&mut c, NOW_BORDER_COLOR, look.border_color);
        put_color(&mut c, NOW_SHADOW, look.shadow.color);
        c[NOW_SHADOW + 4] = look.shadow.x;
        c[NOW_SHADOW + 5] = look.shadow.y;
        c[NOW_SHADOW + 6] = look.shadow.blur;
        c[NOW_SHADOW + 7] = look.shadow.spread;
        let kept = &mut ui.kept[k];
        kept.shown = r;
        kept.channels.now = c;
        kept.channels.to = c;
        kept.moving = false;
        if ui.nodes[n].text_to > ui.nodes[n].text_from {
            ui.nodes[n].para = ui.texts.paras.len() as u32;
            let para = para_by_hand(ui, n);
            ui.texts.paras.push(para);
        }
    }
}

/// One line of 10 point high boxes, 6 points each.
fn para_by_hand(ui: &Ui, n: usize) -> Para {
    let node = &ui.nodes[n];
    let own = &ui.text_pool[node.text_from as usize..node.text_to as usize];
    let count = own.len() as u32;
    let mut size = ui.theme.size;
    let mut at = n as u32;
    while at != NIL {
        let around = &ui.nodes[at as usize];
        if is_set(around.style.size) {
            size = around.style.size;
            break;
        }
        at = around.parent;
    }
    let w = count as f32 * 6.0;
    let mut para = Para::DEFAULT;
    para.text = own.into();
    para.shaped.glyphs = own.bytes().zip(0..).map(|(c, i)| Glyph::new(c.into(), 6.0, i)).collect();
    para.shaped.runs = vec![TextRun::new(0, 0, count, 0, count, 8.0, 2.0, 0.0)];
    para.sizes = vec![size];
    para.spec.size = size;
    para.lines = vec![ParaLine {
        start: 0,
        end: count,
        y: 0.0,
        base: 8.0,
        h: 10.0,
        x: 0.0,
        w,
        tail: count,
        dots: false,
        rtl: false,
    }];
    para.w = w;
    para.h = 10.0;
    para
}

fn put_color(c: &mut [f32; CHANNELS], at: usize, v: Color) {
    c[at..at + 4].copy_from_slice(&[v.r, v.g, v.b, v.a]);
}

// From semantics_tests.blood

/// `depth role "name"` and what else is worth checking, one node a line.
pub(crate) fn told(ui: &Ui) -> String {
    let mut out = String::new();
    for s in ui.semantics() {
        out += &format!("{} {}", s.depth, s.role.name());
        if !s.name.is_empty() {
            out += &format!(" '{}'", s.name);
        }
        if !s.value.is_empty() {
            out += &format!(" = {}", s.value);
        }
        if s.disabled {
            out += " off";
        }
        if s.folded {
            out += " folded";
        }
        out += "\n";
    }
    out
}

// From text_tests.blood

/// Like [`MonoFonts`], but Hebrew letters run from right to left, and everything does when the first letter is one.
pub(crate) struct TestBidi;

impl Fonts for TestBidi {
    fn shape(&self, text: &str, spec: &TextSpec, out: &mut Shaped) {
        let mut chars = text.char_indices().map(|(at, c)| (at, c, test_level(text, at))).peekable();
        while let Some(&(start, _, level)) = chars.peek() {
            let first = out.glyphs.len();
            let mut end = start;
            while let Some((at, c, _)) = chars.next_if(|c| c.2 == level) {
                out.glyphs.push(Glyph::new(c.into(), spec.size * 0.6, at as u32));
                end = at + c.len_utf8();
            }
            let count = out.glyphs.len() - first;
            if level == 1 {
                out.glyphs[first..].reverse();
            }
            out.runs.push(TextRun {
                font: 0,
                first: first as u32,
                count: count as u32,
                start: start as u32,
                end: end as u32,
                ascent: spec.size * 0.8,
                descent: spec.size * 0.2,
                line_gap: spec.size * 0.2,
                level,
            });
        }
    }

    fn raster(&self, _font: u32, _glyph: u32, _px: f32, _sub: u32, _out: &mut GlyphImage) {}

    fn add(&self, _file: &[u8]) -> Vec<String> {
        Vec::new()
    }
}

/// Spaces after a Hebrew letter are like it when no other letter follows, as in the middle of a longer text.
fn test_level(text: &str, at: usize) -> u8 {
    let is_hebrew = |c: Option<char>| matches!(c, Some('\u{5d0}'..='\u{5ea}'));
    let rtl = is_hebrew(text.chars().next());
    let c = text[at..].chars().next();
    if is_hebrew(c) {
        return 1;
    }
    if c != Some(' ') {
        return if rtl { 2 } else { 0 };
    }
    if rtl {
        return 1;
    }
    let after = text[at..].trim_start_matches(' ').chars().next();
    let before = text[..at].trim_end_matches(' ').chars().next_back();
    u8::from((after.is_none() || is_hebrew(after)) && is_hebrew(before))
}

/// `text` in a box `w` wide.
pub(crate) fn test_para(fonts: impl Fonts + 'static, text: &str, w: f32, style: Style) -> Para {
    let mut ui = Ui::new(Rc::new(fonts));
    test_layout(&mut ui, |ui| ui.text(text, style.key("t").w(w)));
    ui.texts.paras[ui.nodes[test_node(&ui, "t")].para as usize].clone()
}
