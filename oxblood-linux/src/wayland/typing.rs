//! Input methods, through `zwp_text_input_v3`.

use oxblood_core::{Event, Rect};

use super::wire::{Incoming, NULL, Object};
use super::{Failed, Window};

pub(super) struct Typing {
    pub(super) manager: Object,
    pub(super) at: Object,
    /// Our surface has the input method's attention
    here: bool,
    /// Where the caret is while a text field has focus
    caret: Option<Rect>,
    /// What the compositor knows about it
    told: bool,

    // Everything until `done` belongs together
    preedit: String,
    preedit_caret: i32,
    commit: String,
    /// The tree shows something that's being composed
    composing: bool,
}

impl Default for Typing {
    fn default() -> Self {
        Self {
            manager: Object::NONE,
            at: Object::NONE,
            here: false,
            caret: None,
            told: false,
            preedit: String::new(),
            preedit_caret: 0,
            commit: String::new(),
            composing: false,
        }
    }
}

impl Window {
    pub(super) fn start_typing(&mut self) -> Result<(), Failed> {
        if self.typing.manager.is_some() && self.seat.is_some() {
            let args = args![NULL, &self.seat];
            self.typing.at = self.wire.make(&self.typing.manager, 1, "zwp_text_input_v3", 1, args)?;
        }
        Ok(())
    }

    pub(super) fn set_caret(&mut self, caret: Option<Rect>) {
        self.typing.caret = caret;
        self.tell_caret();
    }

    /// Turns the input method on, off, or moves its window.
    fn tell_caret(&mut self) {
        let Typing { at, here, caret, told, .. } = &mut self.typing;
        if at.is_none() || !*here {
            return;
        }
        if let Some(r) = caret {
            if !*told {
                self.wire.send(at, 1, &mut []);
                // Nothing special about what's typed: no hints, normal purpose
                self.wire.send(at, 5, args![0, 0]);
            }
            self.wire.send(at, 6, args![r.x as i32, r.y as i32, r.w.max(1.0) as i32, r.h.max(1.0) as i32]);
            *told = true;
        } else {
            if !*told {
                return;
            }
            self.wire.send(at, 2, &mut []);
            *told = false;
        }
        self.wire.send(at, 7, &mut []);
    }

    pub(super) fn typing_event(&mut self, e: &Incoming) {
        match e.op {
            0 => {
                self.typing.here = e.id(0) == self.surface.id();
                self.typing.told = false;
                self.tell_caret();
            }
            1 => {
                // The compositor turned it off, and wants to hear the same from us
                if self.typing.told {
                    self.wire.send(&self.typing.at, 2, &mut []);
                    self.wire.send(&self.typing.at, 7, &mut []);
                }
                self.typing.here = false;
                self.typing.told = false;
                self.end_compose();
            }
            2 => {
                self.typing.preedit = e.text();
                self.typing.preedit_caret = e.int(1);
            }
            3 => self.typing.commit = e.text(),
            // 4 deletes around the caret. It needs the text there, which we never send, so nothing asks for it.
            5 => self.typing_done(),
            _ => {}
        }
    }

    /// The order is the protocol's: the old composition goes, then the committed text, then the new composition.
    fn typing_done(&mut self) {
        let commit = std::mem::take(&mut self.typing.commit);
        let preedit = std::mem::take(&mut self.typing.preedit);
        if !commit.is_empty() {
            self.end_compose();
            self.events.push(Event::Text(commit));
        }
        if preedit.is_empty() {
            self.end_compose();
            return;
        }
        // -1 hides the caret, which then is best at the end
        let caret = u32::try_from(self.typing.preedit_caret).unwrap_or(preedit.len() as u32);
        self.typing.composing = true;
        self.events.push(Event::Compose { text: preedit, caret });
    }

    fn end_compose(&mut self) {
        if self.typing.composing {
            self.typing.composing = false;
            self.events.push(Event::Compose { text: String::new(), caret: 0 });
        }
    }
}
