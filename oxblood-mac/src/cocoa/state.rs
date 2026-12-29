//! What a window keeps between calls. Methods that AppKit calls get only the view, which has a pointer to this.
//!
//! Everything happens on the first thread, but AppKit can call back while we call it. Rule: never call the system between
//! reading something here and writing it, and never while something is borrowed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use oxblood_core::{Cursor, Event, Vec2};

use super::VIEW;
use super::api::pointer_in;
use super::frame::{Area, Limits, Part, part_at};
use super::queue::Queue;
use crate::geometry::{Bounds, Pair};
use crate::objc::{Flag, Id, Obj, class, msg};

/// The variable of a view with the pointer
pub const POINTER: &std::ffi::CStr = c"oxblood";

#[derive(Clone, Copy)]
pub struct State {
    // These are nil after the window was closed
    pub window: Obj,
    pub view: Obj,
    pub layer: Obj,
    /// CADisplayLink, nil before macOS 14
    pub link: Obj,

    // What the app was told last, see `refresh`
    pub told: bool,
    pub focused: bool,
    pub visible: bool,
    pub was_visible: bool,
    pub dark: bool,
    pub reduced: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub full: bool,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    /// The frame it goes back to
    pub usual: Bounds,

    pub fixed: bool,
    pub own_bar: bool,
    pub limits: Limits,
    /// Where the button went down
    pub bar_pressed: Part,
    /// The left button went down with Control, which makes it the right one
    pub as_right: bool,
    pub cursor: Cursor,
    pub cursor_hidden: bool,
    pub pointer_inside: bool,

    /// The edge that's being pulled
    pub pull: Option<Pull>,
    /// A change of size waits for the frame that belongs to it
    pub in_transaction: bool,

    /// A scroll whose fingers are gone
    pub scroll: Option<LooseScroll>,

    /// Input methods are on
    pub typing: bool,
    /// From the view's top left
    pub caret: Bounds,

    /// The refresh somebody waits for came
    pub ticked: bool,
    /// Somebody waits for one
    pub tick_wanted: bool,
}

/// An edge that's being pulled, where the pointer was and the frame.
#[derive(Clone, Copy)]
pub struct Pull {
    pub edge: u32,
    pub pointer: Pair,
    pub frame: Bounds,
}

/// When a scroll is over if it doesn't coast until then.
#[derive(Clone, Copy)]
pub struct LooseScroll {
    pub ends: f64,
    pub at: Vec2,
}

/// What an input method is composing.
pub struct Marked {
    pub text: String,
    /// In units of UTF-16
    pub length: u64,
    /// The caret in it, in units of UTF-16
    pub caret: u64,
}

/// An open dialog.
pub struct Asked {
    pub panel: Id,
    pub key: String,
}

pub struct Shared {
    state: Cell<State>,
    /// The display link, the view and the window, which are kept until it's closed
    pub own: Cell<[Option<Id>; 3]>,
    queue: RefCell<Queue>,
    pub areas: RefCell<Vec<Area>>,
    pub marked: RefCell<Option<Marked>>,
    pub asked: RefCell<Option<Asked>>,
    /// The key of the last menu
    pub menu_key: RefCell<String>,
}

impl Shared {
    pub fn new(own: [Option<Id>; 3], state: State) -> Self {
        Self {
            state: Cell::new(state),
            own: Cell::new(own),
            queue: RefCell::new(Queue::new()),
            areas: RefCell::default(),
            marked: RefCell::default(),
            asked: RefCell::default(),
            menu_key: RefCell::default(),
        }
    }

    /// A copy, which AppKit's calls don't change.
    pub fn state(&self) -> State {
        self.state.get()
    }

    /// Changes the state. `change` mustn't call the system.
    pub fn with(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.state.get();
        change(&mut state);
        self.state.set(state);
    }

    pub fn send(&self, event: Event) {
        self.send_or_wake(Some(event));
    }

    /// `None` only wakes the app.
    pub fn send_or_wake(&self, event: Option<Event>) {
        self.queue.borrow_mut().push(event);
    }

    pub fn has_events(&self) -> bool {
        !self.queue.borrow().is_empty()
    }

    pub fn take_events(&self) -> Vec<Event> {
        self.queue.borrow_mut().take()
    }

    /// Adds an event that may be taken back, and returns its place. `None` when the app is far behind and it got lost.
    pub fn send_for_now(&self, event: Event) -> Option<usize> {
        let mut queue = self.queue.borrow_mut();
        queue.push(Some(event)).then(|| queue.newest())?
    }

    pub fn take_back(&self, at: usize) {
        self.queue.borrow_mut().take_back(at);
    }

    pub fn part_at(&self, at: Vec2) -> Part {
        part_at(&self.areas.borrow(), at.x, at.y)
    }

    pub fn is_composing(&self) -> bool {
        self.marked.borrow().is_some()
    }
}

/// What the window of a view keeps. `None` when it isn't one of ours or its window is closed.
pub fn shared_of(view: Obj) -> Option<Rc<Shared>> {
    // SAFETY: every object has this method, and AppKit only gives us objects that exist
    if !unsafe { msg!(view, c"isKindOfClass:", fn(Obj) -> Flag, class(VIEW)) }.is_yes() {
        return None;
    }
    // SAFETY: a view of this class has the variable. It's null or from `Rc::into_raw`, whose count stays until the variable
    // is set to null, and this adds one of its own.
    unsafe {
        let at = pointer_in(view, POINTER).cast::<Shared>().cast_const();
        if at.is_null() {
            return None;
        }
        Rc::increment_strong_count(at);
        Some(Rc::from_raw(at))
    }
}
