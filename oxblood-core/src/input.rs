//! Turns events into [`Signals`] of nodes: hit testing, capture, focus, scrolling.
//!
//! [`route`] gives events to nodes of the last tree before the app declares, [`settle_input`] looks again after layout.
//! What a widget reads while it's declared (`ui.clicked()`, `ui.drag()`) also says that its node wants this, so the next
//! event of the kind finds it. The rest is in `input_hit` (what's where), `input_signals` (what apps call), `focus`,
//! `input_shortcuts`, `input_carry` (drag and drop), `input_text` (links and selecting plain text) and `scroll`.

mod carry;
mod hit;
mod outline;
mod shortcuts;
mod signals;
mod text;
mod text_select;

use crate::*;

pub use carry::*;
pub use hit::*;
pub use outline::*;
pub use shortcuts::*;
pub use signals::*;
pub use text::*;
pub use text_select::*;

/// Passes per frame. Events are only delivered in all but the last, so what's painted never misses what they changed.
pub(crate) const PASSES: u32 = 3;

/// How far the pointer has to go while down to count as dragging
pub(crate) const DRAG_START: f32 = 4.0;

#[derive(Clone, Debug)]
pub struct Input {
    pub pointer: Vec2,
    pub mods: Mods,
    /// The node under the pointer and the one holding it, 0 for none
    pub hot: u64,
    pub held: u64,
    /// What happened this frame, by node id
    pub signals: IdMap<Signals>,
    /// Keys and text for the node with the focus, which takes them out as it uses them
    pub keys: Vec<Event>,
    /// The user wants to close the window, see [`Ui::close_requested`]
    pub closing: bool,
    /// The pass it was told in, as only that one hears of it
    pub(crate) close_pass: u32,
    /// Events nobody got yet, in order
    pub(crate) queue: Vec<Event>,
    /// Which pass of the frame this is, from 1
    pub(crate) pass: u32,
    /// The last pass got as far as [`settle_input`], so rectangles belong to the tree
    pub(crate) settled: bool,
    pub(crate) press_at: Vec2,
    pub(crate) press_clicks: u32,
    /// Where the pointer was when `drag` was last told
    pub(crate) drag_at: Vec2,
    pub(crate) dragging: bool,
    pub(crate) held_right: u64,
    pub(crate) read_hover: bool,
    pub(crate) read_focus: bool,
    /// Says which nodes are hovered, to notice a change
    pub(crate) hover_mark: u64,
    pub(crate) want_focus: Option<u64>,
    pub(crate) by_keyboard: bool,
    pub(crate) layers: Vec<InputLayer>,
    /// The layer the focus was in, 0 for the window
    pub(crate) focus_layer: u64,
    pub(crate) focus_order: Vec<FocusStop>,
    /// The node with the focus and all around it
    pub(crate) focus_path: Vec<u64>,
    /// Alt is down and nothing else happened since, and it was let go like that
    pub(crate) alt_alone: bool,
    pub(crate) alt_tapped: bool,
    pub(crate) shortcuts: Vec<InputShortcut>,
    pub(crate) fired: Option<InputShortcut>,
    pub(crate) carry: Option<Payload>,
    pub(crate) carry_from: u64,
    /// The drop target under what's carried
    pub(crate) over: u64,
    pub(crate) landed: Option<Payload>,
    pub(crate) landed_on: u64,
    pub(crate) targets: Vec<DropTarget>,
    pub(crate) files: Vec<String>,
    pub(crate) files_on: u64,
    /// The node the gesture belongs to, 0 between gestures, and whether it reads the wheel instead of scrolling
    pub(crate) wheel_area: u64,
    pub(crate) wheel_reads: bool,
    pub(crate) wheel_time: f64,
    pub(crate) wheel_at: Vec2,
    pub(crate) wheel_phase: Phase,
    /// The system says when gestures end
    pub(crate) wheel_phases: bool,
    /// Who got [`Signals::wheel`] in this pass, and that it was the end
    pub(crate) wheel_told: u64,
    pub(crate) wheel_done: bool,
    pub(crate) reveal: Vec<u64>,
    /// The plain text that's selected
    pub(crate) pick: TextPick,
    /// The button is down and changes the selection
    pub(crate) select_held: bool,
    pub(crate) link_node: u64,
    pub(crate) link_held: u32,
    pub(crate) link_clicked: u32,
    pub(crate) link_path: Vec<u64>,
    pub(crate) fields: Vec<EditField>,
    pub(crate) pins: Vec<EditPin>,
    /// Where Enter was pressed in a field: the pass, the field and all around it
    pub(crate) submitted_in: u64,
    pub(crate) submitted_path: Vec<u64>,
    pub(crate) cursor: Cursor,
    pub(crate) ime: Option<Rect>,
    pub(crate) want_ime: Option<Rect>,
    pub(crate) ime_node: u64,
}

impl Input {
    pub fn new() -> Input {
        todo!()
    }
}

impl Ui {
    /// Has the app declare again before anything is painted, or in another frame if it already did that often enough.
    pub fn declare_again(&mut self) {
        todo!()
    }
}

impl Input {
    pub(crate) fn signal(&mut self, id: u64, change: impl FnOnce(&mut Signals)) {
        todo!()
    }
}

pub(crate) fn route(ui: &mut Ui, events: Vec<Event>) {
    todo!()
}

/// Hands out what's in the queue as far as this pass goes.
pub(crate) fn deliver(ui: &mut Ui) {
    todo!()
}

pub(crate) fn give_event(ui: &mut Ui, event: Event) {
    todo!()
}

pub(crate) fn keep_key(ui: &mut Ui, event: Event) {
    todo!()
}

/// The window lost the keyboard: nothing is held any longer, and nothing was clicked.
pub(crate) fn let_go(ui: &mut Ui) {
    todo!()
}

pub(crate) fn pointer_moved(ui: &mut Ui, to: Vec2) {
    todo!()
}

pub(crate) fn pointer_down(ui: &mut Ui, at: Vec2, button: MouseButton, clicks: u32, mods: Mods) {
    todo!()
}

pub(crate) fn pointer_up(ui: &mut Ui, at: Vec2, button: MouseButton) {
    todo!()
}

/// What isn't an event but a state: hovered, pressed, focused, and where the pointer is.
pub(crate) fn mark_states(ui: &mut Ui, hot: u32) {
    todo!()
}

/// After layout: what's under the pointer now, and where the focus goes when its node is gone.
pub(crate) fn settle_input(ui: &mut Ui) {
    todo!()
}

pub(crate) fn tell_platform(ui: &mut Ui) {
    todo!()
}

/// The one of what's held or under the pointer, or of what that's in.
pub(crate) fn wanted_cursor(ui: &Ui) -> Cursor {
    todo!()
}
