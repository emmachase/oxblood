//! What apps and widgets ask while they declare a node. All of it is about the open node, and asking is enough to get
//! events: `ui.clicked()` in a row makes the row react to presses.

use crate::*;

impl Ui {
    /// Says that the open node wants something, see [`Node::asks`].
    pub(crate) fn wants_input(&mut self, what: u32) {
        todo!()
    }

    /// Something happened and the app knows, so what it changed has to be declared before it's painted.
    pub(crate) fn used(&mut self, happened: bool) -> bool {
        todo!()
    }

    pub(crate) fn signals_here(&self) -> Signals {
        todo!()
    }

    /// Everything that happened to the open node. The node has to be `pressable` or ask with one of the functions below to
    /// get events.
    pub fn signals(&mut self) -> Signals {
        todo!()
    }

    /// Pressed and released, or Enter or Space with the focus.
    pub fn clicked(&mut self) -> bool {
        todo!()
    }

    /// The second click, which is also `clicked`.
    pub fn double_clicked(&mut self) -> bool {
        todo!()
    }

    pub fn right_clicked(&mut self) -> bool {
        todo!()
    }

    /// The moment the button goes down. How often it was pressed quickly is in `ui.signals().clicks`.
    pub fn press_started(&mut self) -> bool {
        todo!()
    }

    /// The pointer is over it or something in it.
    pub fn hovered(&mut self) -> bool {
        todo!()
    }

    /// Held down, also while the pointer is outside.
    pub fn pressed(&mut self) -> bool {
        todo!()
    }

    pub fn focused(&mut self) -> bool {
        todo!()
    }

    /// The focus is on it or on something in it.
    pub fn focus_within(&mut self) -> bool {
        todo!()
    }

    /// How far it was dragged since the last frame. Nothing before the pointer moved 4 points, then all of it.
    pub fn drag(&mut self) -> Vec2 {
        todo!()
    }

    /// How far it was dragged since the button went down.
    pub fn drag_total(&mut self) -> Vec2 {
        todo!()
    }

    pub fn drag_started(&mut self) -> bool {
        todo!()
    }

    /// Let go after dragging.
    pub fn drag_ended(&mut self) -> bool {
        todo!()
    }

    /// Where the pointer is, from the open node's top left.
    pub fn at(&self) -> Vec2 {
        todo!()
    }

    /// Where the pointer is in the window.
    pub fn pointer(&self) -> Vec2 {
        todo!()
    }

    /// How much bigger two fingers, or the wheel with Ctrl, made it since the last frame. 1 for not at all.
    pub fn pinch(&mut self) -> f32 {
        todo!()
    }

    /// For popovers: the pointer was pressed somewhere else. Only the topmost one hears of it, and nothing else does.
    pub fn pressed_outside(&mut self) -> bool {
        todo!()
    }

    /// The same, or Escape. `if ui.dismissed() { app.menu_open = false }`
    pub fn dismissed(&mut self) -> bool {
        todo!()
    }

    /// Keys, text and what the input method does, for a node that edits text and has the focus. Keys that edit then don't
    /// fire shortcuts. `lines`: Enter, Up and Down are for it too. `tabs`: and Tab.
    pub fn take_keys(&mut self, lines: bool, tabs: bool) -> Vec<Event> {
        todo!()
    }

    /// Every key while the open node has the focus, also Escape and what would be a shortcut. For setting shortcuts.
    /// Only Tab and Shift+Tab still move on.
    pub fn take_all_keys(&mut self) -> Vec<Event> {
        todo!()
    }

    /// `key` was pressed while the open node has the focus, for sliders and the like. Groups and Tab come first, and Enter
    /// and Space are clicks. For what's inside too, use [`Ui::shortcut`].
    pub fn key(&mut self, key: Key) -> bool {
        todo!()
    }

    /// The user wants to close the window.
    pub fn close_requested(&mut self) -> bool {
        todo!()
    }

    /// Puts text on the clipboard.
    pub fn copy_text(&mut self, text: &str) {
        todo!()
    }

    /// Asks for what's on the clipboard. It comes as [`Event::Paste`] to what has the focus then.
    pub fn paste(&mut self) {
        todo!()
    }

    /// Where the caret is, from the open node's top left, so the input method's window goes there. Call it in every frame
    /// the open node edits text and has the focus.
    pub fn ime(&mut self, caret: Rect) {
        todo!()
    }

    /// Ctrl, Shift and so on, as they were at the last event.
    pub fn mods(&self) -> Mods {
        todo!()
    }
}
