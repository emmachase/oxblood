//! Helpers that tests of more than one module share, from `core/src/*_tests.blood` of spectrin.

use std::rc::Rc;

use crate::*;

// From edit_field_tests.blood

/// A whole frame with layout and motion, what a host does. Returns how many passes it took.
pub(crate) fn live_frame(ui: &mut Ui, events: Vec<Event>, now: f64, view: impl FnOnce(&mut Ui)) -> u32 {
    todo!()
}

/// Frames until nothing is left to do.
pub(crate) fn live_settle(ui: &mut Ui, start: f64, view: impl FnOnce(&mut Ui)) {
    todo!()
}

/// Where a node's caret is in the window, if it has one.
pub(crate) fn test_caret(ui: &Ui) -> Option<Rect> {
    todo!()
}

/// Its left edge without the half that's before the letter, -1 without a caret.
pub(crate) fn test_caret_x(ui: &Ui) -> f32 {
    todo!()
}

/// The rectangles of what's selected, in the window.
pub(crate) fn test_selected(ui: &Ui) -> Vec<Rect> {
    todo!()
}

// From edit_tests.blood

pub(crate) const WITH_CTRL: Mods = Mods { ctrl: true, ..Mods::DEFAULT };

pub(crate) const WITH_SHIFT: Mods = Mods { shift: true, ..Mods::DEFAULT };

// From edit_text_tests.blood

/// A family of three joined by zero-width joiners (18 bytes), one character to the user.
pub(crate) const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

// From frame_paint_tests.blood

pub(crate) const TENTH: Motion = Motion::Ease { secs: 0.1, x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0 };

/// What a host does for one frame. Returns how many passes it took.
pub(crate) fn play_frame(ui: &mut Ui, events: Vec<Event>, now: f64, view: impl FnOnce(&mut Ui)) -> u32 {
    todo!()
}

/// A window of 200 x 100 at 100% with text of 10 points.
pub(crate) fn play_window() -> Ui {
    todo!()
}

// From input_tests.blood

/// A whole frame, what a host does. Returns how many passes it took.
pub(crate) fn frame_of(ui: &mut Ui, events: Vec<Event>, now: f64, view: impl FnOnce(&mut Ui)) -> u32 {
    todo!()
}

pub(crate) fn press_at(x: f32, y: f32, clicks: u32) -> Event {
    todo!()
}

pub(crate) fn release_at(x: f32, y: f32) -> Event {
    todo!()
}

/// A button for tests: a box that says whether it was clicked.
pub(crate) fn test_button(ui: &mut Ui, key: &str, x: f32, y: f32, w: f32, h: f32) -> bool {
    todo!()
}

/// The id of a node with this key right in the window.
pub(crate) fn top_id(key: &str) -> u64 {
    todo!()
}

pub(crate) fn type_key(key: Key, mods: Mods) -> Event {
    todo!()
}

pub(crate) fn wheel_at(x: f32, y: f32, dy: f32, precise: bool) -> Event {
    todo!()
}

// From kit_base_tests.blood

/// Presses and lets go at a point.
pub(crate) fn kit_click(ui: &mut Ui, at: Vec2, view: impl FnOnce(&mut Ui)) {
    todo!()
}

pub(crate) fn kit_key(ui: &mut Ui, key: Key, view: impl FnOnce(&mut Ui)) {
    todo!()
}

pub(crate) fn kit_look(ui: &Ui, s: &Sem) -> Look {
    todo!()
}

/// One frame with these events, and more until nothing moves.
pub(crate) fn kit_run(ui: &mut Ui, events: Vec<Event>, view: impl FnOnce(&mut Ui)) {
    todo!()
}

/// What the widget said about it.
pub(crate) fn kit_said(ui: &Ui, role: Role, name: &str, nth: usize) -> Meaning {
    todo!()
}

/// The `nth` one with this role and name, as people and screen readers find it.
pub(crate) fn kit_sem(ui: &Ui, role: Role, name: &str, nth: usize) -> Sem {
    todo!()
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
    todo!()
}

pub(crate) fn click_on(p: Vec2) -> Vec<Event> {
    todo!()
}

pub(crate) fn field_box(ui: &Ui, name: &str) -> Rect {
    todo!()
}

/// Its entry for screen readers.
pub(crate) fn field_sem(ui: &Ui, name: &str) -> Sem {
    todo!()
}

// From kit_float_tests.blood

/// One frame, `secs` after the last.
pub(crate) fn float_after(ui: &mut Ui, secs: f64, now: &mut f64, view: impl FnOnce(&mut Ui)) {
    todo!()
}

pub(crate) fn float_box(ui: &Ui, name: &str) -> Rect {
    todo!()
}

/// A button in 100 x 30.
pub(crate) fn float_button(ui: &mut Ui, name: &str) -> bool {
    todo!()
}

pub(crate) fn float_click(at: Vec2) -> Vec<Event> {
    todo!()
}

/// The label or text of what has the focus.
pub(crate) fn float_focus(ui: &Ui) -> String {
    todo!()
}

/// Hands out `events` and runs frames until nothing moves, the way a host does.
pub(crate) fn float_go(ui: &mut Ui, events: Vec<Event>, now: &mut f64, view: impl FnOnce(&mut Ui)) {
    todo!()
}

pub(crate) fn float_key(key: Key, mods: Mods) -> Event {
    todo!()
}

pub(crate) fn float_mid(ui: &Ui, name: &str) -> Vec2 {
    todo!()
}

/// The node with this label, key or text that's declared right now, or [`NIL`].
pub(crate) fn float_node(ui: &Ui, name: &str) -> u32 {
    todo!()
}

pub(crate) fn float_press(at: Vec2) -> Event {
    todo!()
}

pub(crate) fn float_release(at: Vec2) -> Event {
    todo!()
}

pub(crate) fn float_right(at: Vec2) -> Vec<Event> {
    todo!()
}

pub(crate) fn float_step(ui: &mut Ui, events: Vec<Event>, secs: f64, now: &mut f64, view: impl FnOnce(&mut Ui)) {
    todo!()
}

pub(crate) fn float_there(ui: &Ui, name: &str) -> bool {
    todo!()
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
    todo!()
}

pub(crate) fn near_to(a: f32, b: f32) -> bool {
    todo!()
}

pub(crate) fn pick_app() -> PickApp {
    todo!()
}

pub(crate) fn picks_of(app: &PickApp) -> String {
    todo!()
}

/// Its top left in the window, and its height, by index. Not set when it isn't declared.
pub(crate) fn row_seen(ui: &Ui, list: u64, n: i64) -> Rect {
    todo!()
}

// From kit_scroll_tests.blood

/// What a host does for one frame.
pub(crate) fn kit_frame(ui: &mut Ui, events: Vec<Event>, now: f64, view: impl FnOnce(&mut Ui)) -> u32 {
    todo!()
}

pub(crate) fn kit_let_go(x: f32, y: f32, mods: Mods) -> Event {
    todo!()
}

pub(crate) fn kit_press(x: f32, y: f32, mods: Mods) -> Event {
    todo!()
}

pub(crate) fn kit_ui(w: f32, h: f32) -> Ui {
    todo!()
}

// From kit_tabs_tests.blood

/// Where the thing with this key and label is painted.
pub(crate) fn tab_seen(ui: &Ui, key: &str, label: &str) -> Rect {
    todo!()
}

// From kit_tree_tests.blood

pub(crate) fn named(ui: &Ui, name: &str) -> Sem {
    todo!()
}

// From layout_tests.blood

pub(crate) fn is_near(a: Rect, x: f32, y: f32, w: f32, h: f32) -> bool {
    todo!()
}

/// Declares a window of 400 x 300 with `body` inside and lays it out.
pub(crate) fn test_layout(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    todo!()
}

pub(crate) fn test_node(ui: &Ui, key: &str) -> usize {
    todo!()
}

pub(crate) fn test_rect(ui: &Ui, key: &str) -> Rect {
    todo!()
}

// From motion_math_tests.blood

pub(crate) fn near(a: f32, b: f32, off: f32) -> bool {
    todo!()
}

// From motion_tests.blood

pub(crate) const EASY: Motion = Motion::Ease { secs: 0.4, x1: 0.25, y1: 0.1, x2: 0.25, y2: 1.0 };

/// Starts a frame `dt` seconds after the last, however long that is.
pub(crate) fn after(ui: &mut Ui, dt: f32) {
    todo!()
}

/// A node at `r` in the open one, with nothing in it.
pub(crate) fn box_at(ui: &mut Ui, r: Rect, style: Style) -> u32 {
    todo!()
}

pub(crate) fn kept_of(ui: &Ui, n: u32) -> Kept {
    todo!()
}

/// The passes of [`Ui::finish`] that are about motion. Tests set [`Node::rect`] themselves, so layout stays out.
pub(crate) fn run_motion(ui: &mut Ui) {
    todo!()
}

// From paint_tests.blood

pub(crate) const BLUE: Color = rgb(0x0000ff);

pub(crate) const BLUE_PACKED: u32 = 0xffff0000;

pub(crate) const RED: Color = rgb(0xff0000);

pub(crate) const RED_PACKED: u32 = 0xff0000ff;

pub(crate) fn entry(ui: &Ui, i: u32) -> [f32; 4] {
    todo!()
}

/// The `keep` of the first step.
pub(crate) fn first_keep(ui: &Ui) -> usize {
    todo!()
}

/// A window of 200 x 100 at 100%, declared by the body and painted. Its text is 10 points high.
pub(crate) fn paint_view(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    todo!()
}

// From semantics_tests.blood

/// `depth role "name"` and what else is worth checking, one node a line.
pub(crate) fn told(ui: &Ui) -> String {
    todo!()
}

// From text_tests.blood

/// `text` in a box `w` wide.
pub(crate) fn test_para(fonts: &dyn Fonts, text: &str, w: f32, style: Style) -> Para {
    todo!()
}
