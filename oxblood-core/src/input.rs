//! Turns events into [`Signals`] of nodes: hit testing, capture, focus, scrolling.
//!
//! [`route`] gives events to nodes of the last tree before the app declares, [`settle_input`] looks again after layout.
//! What a widget reads while it's declared (`ui.clicked()`, `ui.drag()`) also says that its node wants this, so the next
//! event of the kind finds it. The rest is in `hit` (what's where), `signals` (what apps call), `focus`, `shortcuts`,
//! `carry` (drag and drop), `text` (links and selecting plain text) and `scroll`.

mod carry;
mod hit;
mod outline;
mod shortcuts;
mod signals;
mod text;
mod text_select;

use std::{collections::HashMap, hash::BuildHasherDefault};

use crate::*;

pub use carry::*;
pub use hit::*;
pub(crate) use outline::*;
pub use shortcuts::*;
pub(crate) use text::*;
pub(crate) use text_select::*;

/// Passes per frame. Events are only delivered in all but the last, so what's painted never misses what they changed.
pub(crate) const PASSES: u32 = 3;
/// How far the pointer has to go while down to count as dragging
pub(crate) const DRAG_START: f32 = 4.0;

defaults! {
    #[derive(Clone, Debug)]
    pub struct Input {
        pub pointer: Vec2 = Vec2 { x: -1.0, y: -1.0 },
        pub mods: Mods = Mods::DEFAULT,
        /// The node under the pointer and the one holding it, 0 for none
        pub hot: u64 = 0,
        pub held: u64 = 0,
        /// What happened this frame, by node id
        pub signals: IdMap<Signals> = HashMap::with_hasher(BuildHasherDefault::new()),
        /// Keys and text for the node with the focus, which takes them out as it uses them
        pub keys: Vec<Event> = Vec::new(),
        /// The user wants to close the window, see [`Ui::close_requested`]
        pub closing: bool = false,
        /// The pass it was told in, as only that one hears of it
        pub(crate) close_pass: u32 = 0,

        /// Events nobody got yet, in order
        pub queue: Vec<Event> = Vec::new(),
        /// Which pass of the frame this is, from 1
        pub(crate) pass: u32 = 0,
        /// The last pass got as far as [`settle_input`], so rectangles belong to the tree
        pub(crate) settled: bool = false,

        // The button that's down
        pub(crate) press_at: Vec2 = Vec2::DEFAULT,
        pub(crate) press_clicks: u32 = 0,
        /// Where the pointer was when `drag` was last told
        pub(crate) drag_at: Vec2 = Vec2::DEFAULT,
        pub(crate) dragging: bool = false,
        pub(crate) held_right: u64 = 0,

        // What the app looked at, and declares again for when it changes after layout
        pub(crate) read_hover: bool = false,
        pub(crate) read_focus: bool = false,
        /// Says which nodes are hovered, to notice a change
        pub(crate) hover_mark: u64 = 0,

        // See `focus`
        pub(crate) want_focus: Option<u64> = None,
        pub(crate) by_keyboard: bool = false,
        pub(crate) layers: Vec<InputLayer> = Vec::new(),
        /// The layer the focus was in, 0 for the window
        pub(crate) focus_layer: u64 = 0,
        pub(crate) focus_order: Vec<FocusStop> = Vec::new(),
        /// The node with the focus and all around it
        pub(crate) focus_path: Vec<u64> = Vec::new(),

        /// Alt is down and nothing else happened since, and it was let go like that
        pub(crate) alt_alone: bool = false,
        pub(crate) alt_tapped: bool = false,
        pub(crate) shortcuts: Vec<InputShortcut> = Vec::new(),
        pub(crate) fired: Option<InputShortcut> = None,

        // See `carry`
        pub(crate) carry: Option<Payload> = None,
        pub(crate) carry_from: u64 = 0,
        /// The drop target under what's carried
        pub(crate) over: u64 = 0,
        pub(crate) landed: Option<Payload> = None,
        pub(crate) landed_on: u64 = 0,
        pub(crate) targets: Vec<DropTarget> = Vec::new(),
        pub(crate) files: Vec<String> = Vec::new(),
        pub(crate) files_on: u64 = 0,

        // See `scroll`
        /// The node the gesture belongs to, 0 between gestures, and whether it reads the wheel instead of scrolling
        pub(crate) wheel_area: u64 = 0,
        pub(crate) wheel_reads: bool = false,
        pub(crate) wheel_time: f64 = 0.0,
        pub(crate) wheel_at: Vec2 = Vec2::DEFAULT,
        pub(crate) wheel_phase: Phase = Phase::Notch,
        /// The system says when gestures end
        pub(crate) wheel_phases: bool = false,
        /// Who got [`Signals::wheel`] in this pass, and that it was the end
        pub(crate) wheel_told: u64 = 0,
        pub(crate) wheel_done: bool = false,
        pub(crate) reveal: Vec<u64> = Vec::new(),

        // See `text`
        /// The plain text that's selected
        pub(crate) pick: TextPick = TextPick::DEFAULT,
        /// The button is down and changes the selection
        pub(crate) select_held: bool = false,
        pub(crate) link_node: u64 = 0,
        pub(crate) link_held: u32 = 0,
        pub(crate) link_clicked: u32 = 0,
        pub(crate) link_path: Vec<u64> = Vec::new(),

        // See `edit::field`
        pub(crate) fields: Vec<EditField> = Vec::new(),
        pub(crate) pins: Vec<EditPin> = Vec::new(),
        /// Where Enter was pressed in a field: the pass, the field and all around it
        pub(crate) submitted_in: u64 = 0,
        pub(crate) submitted_path: Vec<u64> = Vec::new(),

        // What the platform was told
        pub(crate) cursor: Cursor = Cursor::Default,
        pub(crate) ime: Option<Rect> = None,
        pub(crate) want_ime: Option<Rect> = None,
        pub(crate) ime_node: u64 = 0,
    }
}

impl Input {
    pub fn new() -> Input {
        Input::DEFAULT
    }

    pub(crate) fn signal(&mut self, id: u64, change: impl FnOnce(&mut Signals)) {
        change(self.signals.entry(id).or_default());
    }
}

impl Ui {
    /// Has the app declare again before anything is painted, or in another frame if it already did that often enough.
    pub fn declare_again(&mut self) {
        if self.input.pass < PASSES {
            self.again = true;
        } else {
            self.awake = true;
        }
    }
}

/// The person did something, and it isn't just news about the window.
fn is_use(e: &Event) -> bool {
    !matches!(e, Event::Resize { .. } | Event::Dark(_) | Event::Visible(_) | Event::Answer { .. } | Event::Focus(false))
}

/// Gives each event to one node of the last tree. At most one press, release or key, the rest waits for the next pass.
pub(crate) fn route(ui: &mut Ui, events: Vec<Event>) {
    let laid_out = ui.input.settled;
    if ui.again {
        ui.input.pass += 1;
        // Motion already got the time since the last frame
        if laid_out {
            ui.dt = 0.0;
        }
    } else {
        ui.input.pass = 1;
        ui.input.closing = false;
    }
    ui.awake = false;
    forget_pass(&mut ui.input);
    if ui.frame == 0 {
        ui.used_at = ui.now;
    }
    for e in events {
        if is_use(&e) {
            ui.used_at = ui.now;
        }
        match e {
            // About the window, not about a place in it, so there's nothing to wait for
            Event::Resize { w, h, scale } => {
                ui.size = vec2(w, h);
                ui.scale = scale;
            }
            Event::Dark(on) => ui.dark = on,
            Event::ReducedMotion(on) => ui.reduced_motion = on,
            Event::Close => {
                ui.input.closing = true;
                ui.input.close_pass = ui.input.pass;
            }
            Event::Visible(on) => ui.hidden = !on,
            Event::Answer { key, answer } => ui.answers.push(Answered { key, answer }),
            other => ui.input.queue.push(other),
        }
    }
    // Nobody goes on changing what was disabled while they held it
    let held = ui.find_node(ui.input.held);
    if held != NIL && is_disabled(ui, held) {
        end_drag(&mut ui.input);
    }
    // Without a layout, nobody knows what's where, or who has the focus once a dialog opened
    if laid_out && ui.input.pass < PASSES {
        rest_wheel(ui);
        deliver(ui);
    }
    if ui.input.pass == 1 {
        scroll_on(ui);
        if laid_out {
            scroll_selecting(ui);
        }
    }
    // Of a tree without a layout nobody knows what's where, so what was under the pointer still is
    if laid_out {
        ui.input.over = drop_target_at(ui);
    }
    let hot = if laid_out { node_at(ui, ui.input.pointer) } else { ui.find_node(ui.input.hot) };
    mark_states(ui, hot);
    // Those were of the last tree
    ui.input.shortcuts.clear();
    ui.input.targets.clear();
    ui.rolls.forget_texts();
}

/// What's only true for one pass.
fn forget_pass(input: &mut Input) {
    input.settled = false;
    input.signals.clear();
    input.keys.clear();
    input.fired = None;
    input.alt_tapped = false;
    input.landed = None;
    input.files.clear();
    input.files_on = 0;
    input.wheel_told = 0;
    input.wheel_done = false;
    input.link_clicked = 0;
    input.link_path.clear();
    input.want_ime = None;
    input.read_hover = false;
    input.read_focus = false;
}

/// Lets go of what's held without a click.
fn end_drag(input: &mut Input) {
    if input.dragging {
        input.signal(input.held, |s| s.drag_ended = true);
    }
    input.held = 0;
    input.dragging = false;
}

/// Hands out what's in the queue as far as this pass goes.
pub(crate) fn deliver(ui: &mut Ui) {
    let mut done = 0;
    // A press, release, key or drop was given out, and what comes next might depend on what the app makes of it
    let mut full = false;
    let mut typing = false;
    let was_dragging = ui.input.dragging;
    while let Some(next) = ui.input.queue.get_mut(done) {
        let goes = match next {
            Event::KeyUp { .. } => true,
            // The letter of the key before
            Event::Text(_) | Event::Compose { .. } => !full || typing,
            // A drag that starts and ends at once: the app has to see it start
            Event::Up { .. } => !full && ui.input.dragging == was_dragging,
            // One gesture ended, and the next one isn't mixed with it
            Event::Wheel { .. } => !full && !ui.input.wheel_done,
            _ => !full,
        };
        if !goes {
            break;
        }
        let e = std::mem::replace(next, Event::Leave);
        done += 1;
        match e {
            Event::Down { .. } | Event::Up { .. } | Event::Drop { .. } => full = true,
            Event::KeyDown { key, mods, .. } => {
                full = true;
                typing = key_types(key) && !mods.super_key;
            }
            _ => {}
        }
        give_event(ui, e);
    }
    ui.input.queue.drain(..done);
}

pub(crate) fn give_event(ui: &mut Ui, event: Event) {
    match event {
        Event::Move(to) => pointer_moved(ui, to),
        Event::Leave => {
            // While something is held, the system keeps telling where the pointer is
            if ui.input.held == 0 {
                ui.input.pointer = vec2(-1.0, -1.0);
            }
        }
        Event::Down { at, button, clicks, mods } => {
            ui.input.mods = mods;
            ui.input.alt_alone = false;
            ui.input.by_keyboard = false;
            pointer_moved(ui, at);
            pointer_down(ui, at, button, clicks, mods);
        }
        Event::Up { at, button, mods } => {
            ui.input.mods = mods;
            pointer_moved(ui, at);
            pointer_up(ui, at, button);
        }
        Event::Wheel { at, dx, dy, precise, mods, phase } => {
            ui.input.mods = mods;
            pointer_moved(ui, at);
            wheel_turned(ui, at, vec2(dx, dy), precise, mods, phase);
        }
        Event::Pinch { at, scale, .. } => {
            pointer_moved(ui, at);
            let n = target_of(ui, node_at(ui, at), ASK_PINCH);
            if n != NIL {
                ui.input.signal(ui.nodes[n as usize].id, |s| s.pinch *= scale);
            }
        }
        Event::KeyDown { key, mods, repeat } => {
            ui.input.mods = mods;
            // Alt itself is no key of [`Key`]
            ui.input.alt_alone =
                key == Key::Unknown && mods == Mods { alt: true, ..Mods::DEFAULT } && (!repeat || ui.input.alt_alone);
            ui.input.by_keyboard = true;
            key_down(ui, key, mods, repeat);
        }
        Event::KeyUp { key, mods } => {
            ui.input.mods = mods;
            if ui.input.alt_alone && key == Key::Unknown && !mods.alt {
                ui.input.alt_tapped = true;
                ui.input.by_keyboard = true;
            }
            ui.input.alt_alone = false;
        }
        Event::Text(text) => {
            // Enter, Backspace and the like come as keys
            if text.bytes().next().is_some_and(|b| b >= 0x20 && b != 0x7f) {
                keep_key(ui, Event::Text(text));
            }
        }
        Event::Compose { .. } | Event::Paste(_) => keep_key(ui, event),
        Event::Focus(on) => {
            ui.active = on;
            if !on {
                let_go(ui);
            }
        }
        Event::Drop { at, paths } => {
            pointer_moved(ui, at);
            let n = target_of(ui, node_at(ui, at), ASK_FILES);
            if n != NIL {
                ui.input.files_on = ui.nodes[n as usize].id;
                ui.input.files = paths;
            }
        }
        // `route` took care of them
        Event::Resize { .. }
        | Event::Dark(_)
        | Event::ReducedMotion(_)
        | Event::Close
        | Event::Visible(_)
        | Event::Answer { .. } => {}
    }
}

pub(crate) fn keep_key(ui: &mut Ui, event: Event) {
    if ui.find_node(ui.focus) != NIL {
        ui.input.keys.push(event);
    }
}

/// The window lost the keyboard: nothing is held any longer, and nothing was clicked.
pub(crate) fn let_go(ui: &mut Ui) {
    let input = &mut ui.input;
    end_drag(input);
    input.held_right = 0;
    input.select_held = false;
    input.link_held = 0;
    input.carry = None;
    input.alt_alone = false;
    input.mods = Mods::DEFAULT;
}

pub(crate) fn pointer_moved(ui: &mut Ui, to: Vec2) {
    ui.input.pointer = to;
    if drag_selection(ui, to) || ui.input.held == 0 {
        return;
    }
    let total = to.sub(ui.input.press_at);
    if !ui.input.dragging {
        if total.length() < DRAG_START {
            return;
        }
        // The held one if it wants to be dragged, or what it's in: a card can be dragged by a button on it
        let n = target_of(ui, ui.find_node(ui.input.held), ASK_DRAG);
        if n == NIL {
            return;
        }
        ui.input.held = ui.nodes[n as usize].id;
        ui.input.dragging = true;
        ui.input.drag_at = ui.input.press_at;
        ui.input.signal(ui.input.held, |s| s.drag_started = true);
    }
    let step = to.sub(ui.input.drag_at);
    ui.input.drag_at = to;
    ui.input.signal(ui.input.held, |s| {
        s.drag = s.drag.add(step);
        s.drag_total = total;
    });
}

pub(crate) fn pointer_down(ui: &mut Ui, at: Vec2, button: MouseButton, clicks: u32, mods: Mods) {
    let hit = node_at(ui, at);
    let popover = top_popover(ui, ASK_OUTSIDE);
    if popover != NIL && !is_inside(ui, hit, popover) && !is_above(ui, hit, popover) {
        // Only closes it. Otherwise pressing the button that opened a menu would close it and open it again.
        ui.input.signal(ui.nodes[popover as usize].id, |s| s.outside = true);
        return;
    }
    if hit == NIL || !matches!(button, MouseButton::Left | MouseButton::Right) {
        return;
    }
    let pressed = target_of(ui, hit, ASK_PRESS);
    focus_by_pointer(ui, hit, pressed != NIL);
    if button == MouseButton::Right {
        let n = target_of(ui, hit, ASK_RIGHT);
        ui.input.held_right = if n == NIL { 0 } else { ui.nodes[n as usize].id };
        return;
    }
    ui.input.held = 0;
    ui.input.dragging = false;
    if press_text(ui, hit, at, clicks, mods) || pressed == NIL {
        return;
    }
    let id = ui.nodes[pressed as usize].id;
    ui.input.held = id;
    ui.input.press_at = at;
    ui.input.press_clicks = clicks;
    ui.input.signal(id, |s| {
        s.press_started = true;
        s.clicks = clicks;
    });
}

pub(crate) fn pointer_up(ui: &mut Ui, at: Vec2, button: MouseButton) {
    let hit = node_at(ui, at);
    if button == MouseButton::Right {
        let n = ui.find_node(ui.input.held_right);
        ui.input.held_right = 0;
        if n != NIL && is_inside(ui, hit, n) {
            ui.input.signal(ui.nodes[n as usize].id, |s| s.right_clicked = true);
        }
        return;
    }
    if button != MouseButton::Left {
        return;
    }
    let selected = release_text(ui, hit, at);
    let id = ui.input.held;
    let dragged = ui.input.dragging;
    ui.input.held = 0;
    ui.input.dragging = false;
    drop_carried(ui);
    let n = ui.find_node(id);
    if n == NIL {
        return;
    }
    let clicks = ui.input.press_clicks;
    let clicked = !dragged && !selected && is_inside(ui, hit, n) && target_of(ui, n, ASK_PRESS) == n;
    ui.input.signal(id, |s| {
        s.drag_ended = dragged;
        s.clicked = clicked;
        s.double_clicked = clicked && clicks == 2;
        s.clicks = clicks;
    });
}

/// What isn't an event but a state: hovered, pressed, focused, and where the pointer is.
pub(crate) fn mark_states(ui: &mut Ui, hot: u32) {
    for s in ui.input.signals.values_mut() {
        s.hovered = false;
        s.pressed = false;
        s.focused = false;
    }
    ui.input.hot = if hot == NIL { 0 } else { ui.nodes[hot as usize].id };
    let held = ui.input.held;
    let mut mark = 0;
    // While something is held, only it and what it's in are hovered
    let mut counts = held == 0;
    let mut n = hot;
    while n != NIL {
        let Node { id, parent, .. } = ui.nodes[n as usize];
        counts |= id == held;
        if counts {
            mark = id_nth(mark, id, 0);
            let at = ui.point_from(n, ui.input.pointer);
            ui.input.signal(id, |s| {
                s.hovered = true;
                s.at = at;
            });
        }
        n = parent;
    }
    ui.input.hover_mark = mark;
    let holds = ui.find_node(held);
    if holds != NIL {
        let at = ui.point_from(holds, ui.input.pointer);
        // Also when nothing moved, and when the app declares again because of what did
        let total = if ui.input.dragging { ui.input.pointer.sub(ui.input.press_at) } else { Vec2::DEFAULT };
        ui.input.signal(held, |s| {
            s.pressed = true;
            s.at = at;
            s.drag_total = total;
        });
    }
    if ui.focus != 0 {
        ui.input.signal(ui.focus, |s| s.focused = true);
    }
    let mut path = std::mem::take(&mut ui.input.focus_path);
    path.clear();
    path.extend(ui.outward(ui.find_node(ui.focus)).map(|(_, node)| node.id));
    ui.input.focus_path = path;
}

/// After layout: what's under the pointer now, and where the focus goes when its node is gone.
pub(crate) fn settle_input(ui: &mut Ui) {
    ui.input.settled = true;
    if ui.find_node(ui.input.held) == NIL {
        ui.input.held = 0;
        ui.input.dragging = false;
    }
    if ui.find_node(ui.input.held_right) == NIL {
        ui.input.held_right = 0;
    }
    settle_selection(ui);
    let focus = ui.focus;
    settle_focus(ui);
    if ui.focus != focus {
        ui.awake = true;
        if ui.input.read_focus {
            ui.declare_again();
        }
    }
    scroll_to_wanted(ui);
    let over = ui.input.over;
    ui.input.over = drop_target_at(ui);
    if ui.input.over != over {
        ui.declare_again();
    }
    let mark = ui.input.hover_mark;
    mark_states(ui, node_at(ui, ui.input.pointer));
    if ui.input.hover_mark != mark {
        // For looks that move there
        ui.awake = true;
        if ui.input.read_hover {
            ui.declare_again();
        }
    }
    if !ui.input.queue.is_empty() {
        ui.awake = true;
        // The last pass delivers nothing, so it's no use for this
        if ui.input.pass + 1 < PASSES {
            ui.again = true;
        }
    }
    if is_scrolling(ui) {
        ui.awake = true;
    }
    if !ui.again {
        tell_platform(ui);
    }
}

pub(crate) fn tell_platform(ui: &mut Ui) {
    let cursor = wanted_cursor(ui);
    if cursor != ui.input.cursor {
        ui.input.cursor = cursor;
        ui.requests.push(Request::Cursor(cursor));
    }
    let n = ui.find_node(ui.input.ime_node);
    let hears = n != NIL && ui.input.ime_node == ui.focus;
    let ime = ui.input.want_ime.filter(|_| hears).map(|r| r.offset(ui.shown_at(n)));
    if ime != ui.input.ime {
        ui.input.ime = ime;
        ui.requests.push(Request::Ime(ime));
    }
}

/// The one of what's held or under the pointer, or of what that's in.
pub(crate) fn wanted_cursor(ui: &Ui) -> Cursor {
    let held = ui.find_node(ui.input.held);
    let n = if held != NIL { held } else { ui.find_node(ui.input.hot) };
    if held == NIL && n != NIL && ui.nodes[n as usize].style.cursor == Cursor::Default {
        let over = text_cursor(ui, n);
        if over != Cursor::Default {
            return over;
        }
    }
    ui.outward(n).map(|(_, node)| node.style.cursor).find(|c| *c != Cursor::Default).unwrap_or(Cursor::Default)
}

#[cfg(test)]
mod tests;
