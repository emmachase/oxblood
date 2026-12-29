//! What happened and the app hasn't seen yet.

use std::collections::VecDeque;

use oxblood_core::{Answer, Event};

use super::keys::only_text;

const MOST: usize = 2048;
/// Moves, wheels and keys leave this many places for what must not get lost, like releases and closing
const KEPT_FREE: usize = 256;

#[derive(Debug, Default)]
pub struct Queue {
    /// `None` is one that was taken back, or that said nothing. It still wakes the app.
    events: VecDeque<Option<Event>>,
}

impl Queue {
    pub const fn new() -> Self {
        Self { events: VecDeque::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// False when there's no room for it.
    pub fn push(&mut self, event: Option<Event>) -> bool {
        if let (Some(Some(last)), Some(next)) = (self.events.back_mut(), &event)
            && merge(last, next)
        {
            return true;
        }
        let most = if event.as_ref().is_some_and(may_be_lost) { MOST - KEPT_FREE } else { MOST };
        if self.events.len() >= most {
            return false;
        }
        self.events.push_back(event);
        true
    }

    /// The place of the newest event, for [`Queue::take_back`].
    pub fn newest(&self) -> Option<usize> {
        self.events.len().checked_sub(1)
    }

    /// Makes an event nothing that the app hasn't seen yet.
    pub fn take_back(&mut self, at: usize) {
        if let Some(event) = self.events.get_mut(at) {
            *event = None;
        }
    }

    /// Everything, oldest first.
    pub fn take(&mut self) -> Vec<Event> {
        self.events.drain(..).flatten().collect()
    }
}

/// Moves, sizes and wheels that the app hasn't seen yet become one, so a slow app doesn't fall behind. True when `next`
/// is in `last` now.
fn merge(last: &mut Event, next: &Event) -> bool {
    match (last, next) {
        (Event::Move(at), Event::Move(new)) => *at = *new,
        (Event::Resize { w, h, scale }, Event::Resize { w: new_w, h: new_h, scale: new_scale }) => {
            (*w, *h, *scale) = (*new_w, *new_h, *new_scale);
        }
        (
            Event::Wheel { at, dx, dy, precise, mods, phase },
            Event::Wheel { at: new, dx: x, dy: y, precise: same_precise, mods: same_mods, phase: same_phase },
        ) if precise == same_precise && mods == same_mods && phase == same_phase => {
            *at = *new;
            *dx += x;
            *dy += y;
        }
        (Event::Pinch { at, scale, phase }, Event::Pinch { at: new, scale: more, phase: same_phase })
            if phase == same_phase =>
        {
            *at = *new;
            *scale *= more;
        }
        _ => return false,
    }
    true
}

fn may_be_lost(event: &Event) -> bool {
    matches!(
        event,
        Event::Move(_)
            | Event::Wheel { .. }
            | Event::Pinch { .. }
            | Event::Down { .. }
            | Event::KeyDown { .. }
            | Event::Text(_)
            | Event::Compose { .. }
    )
}

/// Nothing when it was only a key that does something, like Enter.
pub fn typed(text: &str) -> Option<Event> {
    let text = only_text(text);
    (!text.is_empty()).then_some(Event::Text(text))
}

/// `caret` is in units of UTF-16.
pub fn composed(text: String, caret: u64) -> Event {
    let caret = bytes_before(&text, caret);
    Event::Compose { text, caret }
}

pub fn pasted(text: &str) -> Event {
    Event::Paste(text.replace("\r\n", "\n").replace('\r', "\n"))
}

/// What was chosen in a dialog, nothing when it was closed.
pub fn chosen(key: String, paths: Vec<String>) -> Event {
    let answer = if paths.is_empty() { Answer::Cancelled } else { Answer::Paths(paths) };
    Event::Answer { key, answer }
}

/// How many bytes the first `units` of UTF-16 are.
fn bytes_before(text: &str, units: u64) -> u32 {
    let mut seen = 0;
    let before = text.chars().take_while(|c| {
        let more = seen < units;
        seen += c.len_utf16() as u64;
        more
    });
    before.map(char::len_utf8).sum::<usize>() as u32
}

#[cfg(test)]
mod tests;
