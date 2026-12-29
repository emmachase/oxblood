//! What a window's two threads share: a few numbers and two queues, one with events for the app and one with commands
//! for the window.
//!
//! Rule: never call a function that can send a window message while holding the lock. The other thread may need it to
//! answer that.

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use oxblood_core::{Answer, Event, Rect};

use super::dialogs::end_dialog;
use super::drag::{DragPart, DragPhase};
use super::sys::{Desktop, HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, Hwnd, Signal, WM_COMMANDS, post};
use super::thread::Pane;
use super::{Look, Show};

pub(super) const EVENTS: usize = 2048;
const COMMANDS: usize = 256;
/// Moves, wheels and keys leave this many places for what must not get lost, like releases and closing
pub(super) const KEPT_FREE: usize = 256;
pub(super) const MAX_AREAS: usize = 48;

/// What the window's thread says.
#[derive(Debug)]
pub(super) enum Said {
    Event(Event),
    /// Nothing for the app itself: [`Window::drag`](super::Window::drag) has another phase
    Drag,
}

/// What the window's thread is told to do.
pub(super) enum Command {
    Show(Show),
    Hide,
    Title(Vec<u16>),
    /// `None` hides it.
    Cursor(Option<u16>),
    /// Where the caret is, in points
    Ime(Option<Rect>),
    Copy(Vec<u16>),
    Paste,
    Url(Vec<u16>),
    Place(i32, i32),
    Size(f32, f32),
    State(Change),
    Look(Look),
    /// For what few apps use, so that it's only in the program when they do
    Call(Box<dyn FnOnce(&Pane) + Send>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Minimize,
    /// Or goes back
    Maximize,
    Restore,
}

/// Parts of an own title bar. Where they overlap, the later one counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Moves the window, and maximizes it with a double click
    Bar,
    Minimize,
    Maximize,
    Close,
    /// Ordinary, for things on the bar
    Inside,
}

impl Part {
    pub(super) fn hit(self) -> isize {
        match self {
            Self::Bar => HTCAPTION,
            Self::Minimize => HTMINBUTTON,
            Self::Maximize => HTMAXBUTTON,
            Self::Close => HTCLOSE,
            Self::Inside => HTCLIENT,
        }
    }
}

/// A part of the window that acts like a piece of a title bar, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub part: Part,
    pub r: Rect,
}

pub fn area(part: Part, r: Rect) -> Area {
    Area { part, r }
}

/// The dialog of a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Guest {
    #[default]
    None,
    Coming,
    /// On this thread
    There(u32),
}

/// In order, and never more than `most`.
pub(super) struct Queue<T> {
    items: VecDeque<T>,
    most: usize,
}

impl<T> Queue<T> {
    pub fn new(most: usize) -> Self {
        Self { items: VecDeque::new(), most }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// False when it's full.
    pub fn push(&mut self, item: T) -> bool {
        let fits = self.len() < self.most;
        if fits {
            self.items.push_back(item);
        }
        fits
    }

    pub fn pop(&mut self) -> Option<T> {
        self.items.pop_front()
    }
}

pub(super) struct State {
    pub window: Hwnd,
    pub events: Queue<Said>,
    pub commands: Queue<Command>,
    pub areas: Vec<Area>,
    /// The inner size in pixels the app last presented
    pub shown: (u32, u32),
    pub hz: u32,
    /// A message that says there are commands is on its way
    pub called: bool,
    /// The app is closing the window, so nothing waits for it any more
    pub closing: bool,
    /// The app missed the time limit for a frame in the new size
    pub late: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub visible: bool,
    /// Threads of dialogs that still need the window
    pub guests: u32,
    pub guest: Guest,
    pub drag: DragPart,
}

pub(super) struct Shared {
    state: Mutex<State>,
    /// There's an event
    pub event: Signal,
    /// Another thread wants the app to run. A [`Waker`](super::Waker) can outlive the window.
    pub poke: Arc<Signal>,
    /// The app presented, or answered about a drag
    pub presented: Signal,
    /// See [`Options::desktop`](super::Options::desktop)
    pub desktop: Option<Desktop>,
}

impl Shared {
    pub fn new(desktop: Option<Desktop>) -> io::Result<Self> {
        let state = State {
            window: Hwnd::NONE,
            events: Queue::new(EVENTS),
            commands: Queue::new(COMMANDS),
            areas: Vec::new(),
            shown: (0, 0),
            hz: 60,
            called: false,
            closing: false,
            late: false,
            minimized: false,
            maximized: false,
            visible: false,
            guests: 0,
            guest: Guest::None,
            drag: DragPart::default(),
        };
        Ok(Self {
            state: Mutex::new(state),
            event: Signal::new()?,
            poke: Arc::new(Signal::new()?),
            presented: Signal::new()?,
            desktop,
        })
    }

    /// Nothing is left half done when a thread panics with the lock, so that doesn't matter.
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives the app an event and wakes it.
    pub fn say(&self, said: Said) {
        push_event(&mut self.lock().events, said);
        self.event.set();
    }

    pub fn answer(&self, key: String, answer: Answer) {
        self.say(Said::Event(Event::Answer { key, answer }));
    }

    /// Everything that happened since the last time, oldest first.
    pub fn take_events(&self) -> Vec<Event> {
        let mut state = self.lock();
        let events = state.events.items.drain(..).filter_map(|said| match said {
            Said::Event(event) => Some(event),
            Said::Drag => None,
        });
        events.collect()
    }

    /// Gives the window's thread something to do. A message wakes it, because every loop inside Windows delivers those.
    pub fn command(&self, command: Command) {
        let (window, called) = {
            let mut state = self.lock();
            state.commands.push(command);
            (state.window, std::mem::replace(&mut state.called, true))
        };
        if !called && !post(window, WM_COMMANDS) {
            self.lock().called = false;
        }
    }

    pub fn next_command(&self) -> Option<Command> {
        let mut state = self.lock();
        let next = state.commands.pop();
        if next.is_none() {
            state.called = false;
        }
        next
    }

    /// Goes from one phase to another, if it's in that one.
    pub fn pass_phase(&self, from: DragPhase, to: DragPhase) -> bool {
        let drag = &mut self.lock().drag;
        let done = drag.phase == from;
        if done {
            drag.phase = to;
        }
        done
    }

    /// An open dialog goes before the window, as it needs that to do so. One that doesn't is left alone.
    pub fn end_dialogs(&self) {
        for i in 0..300 {
            let (guests, guest) = {
                let state = self.lock();
                (state.guests, state.guest)
            };
            if guests == 0 {
                return;
            }
            // Now and then, because it may only just be opening
            if i % 10 == 0
                && let Guest::There(thread) = guest
            {
                end_dialog(thread);
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Moves, sizes and wheels that the app hasn't seen yet become one, so a slow app doesn't fall behind. Gives back what
/// has to stay by itself.
fn merge(last: &mut Said, next: Said) -> Option<Said> {
    match (&mut *last, &next) {
        (Said::Event(Event::Move(_)), Said::Event(Event::Move(_)))
        | (Said::Event(Event::Resize { .. }), Said::Event(Event::Resize { .. }))
        | (Said::Drag, Said::Drag) => *last = next,
        (
            Said::Event(Event::Wheel { at, dx, dy, precise, mods, .. }),
            Said::Event(Event::Wheel { at: to, dx: more_x, dy: more_y, precise: same, mods: held, .. }),
        ) if precise == same && mods == held => {
            *at = *to;
            *dx += more_x;
            *dy += more_y;
        }
        (
            Said::Event(Event::Pinch { at, scale, phase }),
            Said::Event(Event::Pinch { at: to, scale: more, phase: now }),
        ) => {
            *at = *to;
            *scale *= more;
            *phase = *now;
        }
        _ => return Some(next),
    }
    None
}

fn may_be_lost(said: &Said) -> bool {
    use Event::{Compose, Down, KeyDown, Move, Pinch, Text, Wheel};
    matches!(
        said,
        Said::Event(Move(_) | Wheel { .. } | Pinch { .. } | Down { .. } | KeyDown { .. } | Text(_) | Compose { .. })
    )
}

/// False when it's lost.
fn push_event(events: &mut Queue<Said>, said: Said) -> bool {
    let said = match events.items.back_mut() {
        Some(last) => match merge(last, said) {
            Some(said) => said,
            None => return true,
        },
        None => said,
    };
    if may_be_lost(&said) && events.len() + KEPT_FREE >= EVENTS {
        return false;
    }
    events.push(said)
}

#[cfg(test)]
mod tests;
