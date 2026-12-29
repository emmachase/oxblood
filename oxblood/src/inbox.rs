//! What other threads have for the app:
//!
//! ```no_run
//! # use oxblood as ox;
//! # fn look() -> String { String::new() }
//! let mut win = ox::open(ox::window("Search", 800.0, 600.0));
//! let (outbox, inbox) = win.inbox();
//! std::thread::spawn(move || outbox.send(look()));
//! while win.frame() {
//!     for found in inbox.take() { /* .. */ }
//! }
//! ```

use std::sync::mpsc;

use crate::{Waker, Window};

/// The app takes everything out of it in a frame.
#[derive(Debug)]
pub struct Inbox<T>(mpsc::Receiver<T>);

/// Any thread puts things in with it, and several can use clones of it.
#[derive(Clone, Debug)]
pub struct Outbox<T> {
    to: mpsc::Sender<T>,
    waker: Waker,
}

impl Window {
    /// A way for other threads to hand something to the loop, which wakes up for it.
    pub fn inbox<T>(&self) -> (Outbox<T>, Inbox<T>) {
        let (to, from) = mpsc::channel();
        (Outbox { to, waker: self.waker() }, Inbox(from))
    }
}

impl<T> Inbox<T> {
    /// Everything that arrived since the last time, oldest first.
    pub fn take(&self) -> impl Iterator<Item = T> {
        self.0.try_iter()
    }
}

impl<T> Outbox<T> {
    /// Hands it over and wakes the loop. False when the inbox is gone, a good moment for a thread to stop.
    pub fn send(&self, item: T) -> bool {
        let went = self.to.send(item).is_ok();
        if went {
            self.waker.wake();
        }
        went
    }
}
