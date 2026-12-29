//! The loop of events. The app calls it, not AppKit, so it only runs while the app waits or asks for events. Menus, and
//! what else AppKit follows the mouse for, have a loop of their own inside of that, and the app stands still meanwhile.

use super::Window;
use super::api::{app, bounds_of};
use super::frame::{edge_at, pulled};
use super::keys::mods_of;
use super::process::seconds;
use super::state::{Pull, Shared, shared_of};
use super::view::{APP_DEFINED, KEY_UP, LEFT_DOWN, LEFT_DRAGGED, LEFT_UP, flags_of, refresh, settle};
use crate::geometry::{Bounds, Pair};
use crate::objc::{NsString, Obj, Pool, Receiver, class, msg};

/// The subtype of our own events, which end waiting. Their `data1` is a [`Why`].
const OURS: i16 = 21351;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Poked = 1,
    Ticked = 2,
}

/// Why [`wait`] came back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woke {
    /// There are events in one of the windows
    Events,
    /// By a [`Waker`]
    Poked,
    TimeOut,
}

/// For [`wait`]: until something happens
pub const FOREVER: f64 = 1.0e9;

/// Sleeps until there's an event in one of `windows`, someone wakes them or `secs` are over. 0% CPU meanwhile.
pub fn wait<'a>(windows: impl IntoIterator<Item = &'a Window, IntoIter: Clone>, secs: f64) -> Woke {
    let windows = windows.into_iter();
    let end = seconds() + secs.min(FOREVER);
    // Once without sleeping, as something may have happened already
    let mut most = 0.0;
    loop {
        // Changes of size whose frame never came
        for w in windows.clone() {
            end_transaction(&w.shared);
        }
        let why = pump(most);
        let now = seconds();
        let mut next = end;
        let mut any = false;
        for w in windows.clone() {
            settle(&w.shared, now);
            any |= w.shared.has_events();
            if let Some(scroll) = w.shared.state().scroll {
                next = next.min(scroll.ends);
            }
        }
        if any {
            return Woke::Events;
        }
        if why == Some(Why::Poked) {
            return Woke::Poked;
        }
        if now >= end {
            return Woke::TimeOut;
        }
        most = next - now;
    }
}

/// Handles everything there is, after waiting at most `secs` for the first. Returns what of our own was in it.
pub fn pump(secs: f64) -> Option<Why> {
    let _pool = Pool::open();
    let dates = class(c"NSDate");
    let application = app();
    let mode = NsString::new("kCFRunLoopDefaultMode");
    let mut why = None;
    // SAFETY: the types are those of NSDate, NSApplication and NSEvent. What they return lives as long as the pool.
    unsafe {
        let mut until = if secs <= 0.0 {
            msg!(dates, c"distantPast", fn() -> Obj)
        } else {
            msg!(dates, c"dateWithTimeIntervalSinceNow:", fn(f64) -> Obj, secs)
        };
        // Not without an end, or a flood of events would keep the app from drawing
        for _ in 0..500 {
            let event = msg!(
                application,
                c"nextEventMatchingMask:untilDate:inMode:dequeue:",
                fn(u64, Obj, Obj, bool) -> Obj,
                u64::MAX,
                until,
                mode.obj(),
                true
            );
            if event.is_nil() {
                break;
            }
            until = msg!(dates, c"distantPast", fn() -> Obj);
            if msg!(event, c"type", fn() -> u64) == APP_DEFINED && msg!(event, c"subtype", fn() -> i16) == OURS {
                if why != Some(Why::Poked) {
                    let poked = msg!(event, c"data1", fn() -> i64) == Why::Poked as i64;
                    why = Some(if poked { Why::Poked } else { Why::Ticked });
                }
                continue;
            }
            if handle(application, event) {
                break;
            }
        }
    }
    why
}

/// True when a frame should come before the next event.
fn handle(application: Obj, event: Obj) -> bool {
    // SAFETY: the types are those of NSEvent, NSApplication and NSWindow
    unsafe {
        let kind = msg!(event, c"type", fn() -> u64);
        // AppKit keeps the release of a key to itself while Command is held
        if kind == KEY_UP && mods_of(flags_of(event)).super_key {
            msg!(msg!(application, c"keyWindow", fn() -> Obj), c"sendEvent:", fn(Obj), event);
            return false;
        }
        if matches!(kind, LEFT_DOWN | LEFT_UP | LEFT_DRAGGED) {
            let window = msg!(event, c"window", fn() -> Obj);
            if let Some(shared) = shared_of(msg!(window, c"contentView", fn() -> Obj)) {
                if kind == LEFT_DOWN && grab_edge(&shared, event) {
                    return false;
                }
                if let Some(pull) = shared.state().pull {
                    if kind == LEFT_DRAGGED {
                        return pull_edge(&shared, pull);
                    }
                    shared.with(|s| s.pull = None);
                    return false;
                }
            }
        }
        msg!(application, c"sendEvent:", fn(Obj), event);
    }
    false
}

/// Where the pointer is on the desktop
pub fn pointer() -> Pair {
    // SAFETY: a class method of NSEvent with this type
    unsafe { msg!(class(c"NSEvent"), c"mouseLocation", fn() -> Pair) }
}

/// Moves a window and changes its size.
///
/// # Safety
///
/// It has to be an NSWindow, or nil.
pub unsafe fn set_frame(window: Obj, frame: Bounds, display: bool) {
    // SAFETY: the types are those of NSWindow
    unsafe { msg!(window, c"setFrame:display:", fn(Bounds, bool), frame, display) }
}

/// AppKit follows a pulled edge in a loop of its own, which the app couldn't draw in. So edges are pulled here.
fn grab_edge(shared: &Shared, event: Obj) -> bool {
    let s = shared.state();
    if s.fixed || s.full {
        return false;
    }
    // SAFETY: a window has a frame, and the type is NSEvent's
    let (frame, at) = unsafe { (bounds_of(s.window, "frame"), msg!(event, c"locationInWindow", fn() -> Pair)) };
    let edge = edge_at(at, frame.w, frame.h);
    if edge == 0 {
        return false;
    }
    let pointer = pointer();
    shared.with(|s| s.pull = Some(Pull { edge, pointer, frame }));
    // SAFETY: the type is NSWindow's
    unsafe { msg!(s.window, c"makeKeyAndOrderFront:", fn(Obj), Obj::NIL) };
    true
}

fn pull_edge(shared: &Shared, pull: Pull) -> bool {
    let s = shared.state();
    let now = pointer();
    // SAFETY: a window has a frame
    let is_at = unsafe { bounds_of(s.window, "frame") };
    let bar = is_at.h - f64::from(s.h);
    let by = Pair { x: now.x - pull.pointer.x, y: now.y - pull.pointer.y };
    let to = pulled(pull.frame, pull.edge, by, s.limits, bar);
    if to == is_at {
        return false;
    }
    // The new size and the frame in it are shown together, see `Window::presented`
    if !s.in_transaction {
        shared.with(|s| s.in_transaction = true);
        let transaction = class(c"CATransaction");
        // SAFETY: class methods with these types. `end_transaction` commits what begins here.
        unsafe {
            msg!(transaction, c"begin", fn());
            msg!(transaction, c"setDisableActions:", fn(bool), true);
        }
    }
    // SAFETY: it's the window
    unsafe { set_frame(s.window, to, true) };
    refresh(shared);
    true
}

pub fn end_transaction(shared: &Shared) {
    if shared.state().in_transaction {
        shared.with(|s| s.in_transaction = false);
        // SAFETY: a class method without arguments, for what `pull_edge` began
        unsafe { msg!(class(c"CATransaction"), c"commit", fn()) };
    }
}

/// Ends waiting. From any thread, as AppKit allows it for events.
pub fn wake_app(application: Obj, why: Why) {
    let _pool = Pool::open();
    // SAFETY: the types are those of NSEvent and NSApplication, which both allow this on any thread
    unsafe {
        let event = msg!(
            class(c"NSEvent"),
            c"otherEventWithType:location:modifierFlags:timestamp:windowNumber:context:subtype:data1:data2:",
            fn(u64, Pair, u64, f64, i64, Obj, i16, i64, i64) -> Obj,
            APP_DEFINED,
            Pair::default(),
            0,
            0.0,
            0,
            Obj::NIL,
            OURS,
            why as i64,
            0
        );
        if !event.is_nil() {
            msg!(application, c"postEvent:atStart:", fn(Obj, bool), event, false);
        }
    }
}

/// Wakes [`wait`] from any thread. Good for as long as the program runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waker(Obj);

// SAFETY: it's the NSApplication, which is never released, and all that is done with it is allowed on every thread
unsafe impl Send for Waker {}
// SAFETY: as for `Send`
unsafe impl Sync for Waker {}

impl Waker {
    pub(super) fn new() -> Self {
        Self(app())
    }

    pub fn wake(self) {
        wake_app(self.0, Why::Poked);
    }
}
