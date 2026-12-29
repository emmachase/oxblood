//! What apps and widgets ask while they declare a node. All of it is about the open node, and asking is enough to get
//! events: `ui.clicked()` in a row makes the row react to presses.

use crate::*;

impl Ui {
    /// Says that the open node wants something, see [`Node::asks`].
    pub(crate) fn wants_input(&mut self, what: u32) {
        let n = self.here() as usize;
        self.nodes[n].asks |= what;
    }

    /// Something happened and the app knows, so what it changed has to be declared before it's painted.
    pub(crate) fn used(&mut self, happened: bool) -> bool {
        if happened {
            self.declare_again();
        }
        happened
    }

    pub(crate) fn signals_here(&self) -> Signals {
        self.input.signals.get(&self.id()).copied().unwrap_or_default()
    }

    /// Everything that happened to the open node. The node has to be `pressable` or ask with one of the functions below to
    /// get events.
    pub fn signals(&mut self) -> Signals {
        let s = self.signals_here();
        self.used(
            s.clicked
                || s.double_clicked
                || s.right_clicked
                || s.press_started
                || s.drag_started
                || s.drag_ended
                || s.drag.x != 0.0
                || s.drag.y != 0.0,
        );
        s
    }

    /// Pressed and released, or Enter or Space with the focus.
    pub fn clicked(&mut self) -> bool {
        self.wants_input(ASK_PRESS);
        self.used(self.signals_here().clicked)
    }

    /// The second click, which is also `clicked`.
    pub fn double_clicked(&mut self) -> bool {
        self.wants_input(ASK_PRESS);
        self.used(self.signals_here().double_clicked)
    }

    pub fn right_clicked(&mut self) -> bool {
        self.wants_input(ASK_RIGHT);
        self.used(self.signals_here().right_clicked)
    }

    /// The moment the button goes down. How often it was pressed quickly is in `ui.signals().clicks`.
    pub fn press_started(&mut self) -> bool {
        self.wants_input(ASK_PRESS);
        self.used(self.signals_here().press_started)
    }

    /// The pointer is over it or something in it.
    pub fn hovered(&mut self) -> bool {
        self.input.read_hover = true;
        self.signals_here().hovered
    }

    /// Held down, also while the pointer is outside.
    pub fn pressed(&mut self) -> bool {
        self.wants_input(ASK_PRESS);
        self.signals_here().pressed
    }

    pub fn focused(&mut self) -> bool {
        self.input.read_focus = true;
        self.focus == self.id()
    }

    /// The focus is on it or on something in it.
    pub fn focus_within(&mut self) -> bool {
        self.input.read_focus = true;
        self.input.focus_path.contains(&self.id())
    }

    /// How far it was dragged since the last frame. Nothing before the pointer moved 4 points, then all of it.
    pub fn drag(&mut self) -> Vec2 {
        self.wants_input(ASK_DRAG);
        let d = self.signals_here().drag;
        self.used(d.x != 0.0 || d.y != 0.0);
        d
    }

    /// How far it was dragged since the button went down.
    pub fn drag_total(&mut self) -> Vec2 {
        self.wants_input(ASK_DRAG);
        let s = self.signals_here();
        self.used(s.drag.x != 0.0 || s.drag.y != 0.0);
        s.drag_total
    }

    pub fn drag_started(&mut self) -> bool {
        self.wants_input(ASK_DRAG);
        self.used(self.signals_here().drag_started)
    }

    /// Let go after dragging.
    pub fn drag_ended(&mut self) -> bool {
        self.wants_input(ASK_DRAG);
        self.used(self.signals_here().drag_ended)
    }

    /// Where the pointer is, from the open node's top left.
    pub fn at(&self) -> Vec2 {
        self.point_from(self.here(), self.input.pointer)
    }

    /// Where the pointer is in the window.
    pub fn pointer(&self) -> Vec2 {
        self.input.pointer
    }

    /// How much bigger two fingers, or the wheel with Ctrl, made it since the last frame. 1 for not at all.
    pub fn pinch(&mut self) -> f32 {
        self.wants_input(ASK_PINCH);
        let scale = self.signals_here().pinch;
        self.used(scale != 1.0);
        scale
    }

    /// For popovers: the pointer was pressed somewhere else. Only the topmost one hears of it, and nothing else does.
    pub fn pressed_outside(&mut self) -> bool {
        self.wants_input(ASK_OUTSIDE);
        self.used(self.signals_here().outside)
    }

    /// The same, or Escape. `if ui.dismissed() { app.menu_open = false; }`
    pub fn dismissed(&mut self) -> bool {
        self.wants_input(ASK_OUTSIDE | ASK_ESCAPE);
        let s = self.signals_here();
        self.used(s.outside || s.escaped)
    }

    /// The open node has the focus, and may use it: it can have been disabled since.
    fn hears_keys(&self) -> bool {
        self.focus == self.id() && !is_disabled(self, self.here())
    }

    /// Keys, text and what the input method does, for a node that edits text and has the focus. Keys that edit then don't
    /// fire shortcuts. `lines`: Enter, Up and Down are for it too. `tabs`: and Tab.
    pub fn take_keys(&mut self, lines: bool, tabs: bool) -> Vec<Event> {
        self.wants_input(ASK_KEYS | if lines { ASK_LINES } else { 0 } | if tabs { ASK_TABS } else { 0 });
        self.heard_keys()
    }

    /// Every key while the open node has the focus, also Escape and what would be a shortcut. For setting shortcuts.
    /// Only Tab and Shift+Tab still move on.
    pub fn take_all_keys(&mut self) -> Vec<Event> {
        self.wants_input(ASK_ALL_KEYS);
        self.heard_keys()
    }

    fn heard_keys(&mut self) -> Vec<Event> {
        if !self.hears_keys() {
            return Vec::new();
        }
        self.used(!self.input.keys.is_empty());
        std::mem::take(&mut self.input.keys)
    }

    /// `key` was pressed while the open node has the focus, for sliders and the like. Groups and Tab come first, and Enter
    /// and Space are clicks. For what's inside too, use [`Ui::shortcut`].
    pub fn key(&mut self, key: Key) -> bool {
        if !self.hears_keys() {
            return false;
        }
        let found = self.input.keys.iter().position(|e| is_plain_key(e, key));
        if let Some(i) = found {
            self.input.keys.remove(i);
        }
        self.used(found.is_some())
    }

    /// The user wants to close the window.
    pub fn close_requested(&mut self) -> bool {
        self.used(self.input.closing && self.input.close_pass == self.input.pass)
    }

    /// Puts text on the clipboard.
    pub fn copy_text(&mut self, text: &str) {
        self.requests.push(Request::Copy(text.into()));
    }

    /// Asks for what's on the clipboard. It comes as [`Event::Paste`] to what has the focus then.
    pub fn paste(&mut self) {
        self.requests.push(Request::Paste);
    }

    /// Where the caret is, from the open node's top left, so the input method's window goes there. Call it in every frame
    /// the open node edits text and has the focus.
    pub fn ime(&mut self, caret: Rect) {
        self.input.ime_node = self.id();
        self.input.want_ime = Some(caret);
    }

    /// Ctrl, Shift and so on, as they were at the last event.
    pub fn mods(&self) -> Mods {
        self.input.mods
    }
}

fn is_plain_key(e: &Event, want: Key) -> bool {
    matches!(e, Event::KeyDown { key, mods, .. } if *key == want && mods.is_plain())
}
