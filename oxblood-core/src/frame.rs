//! One frame, from input to a [`Scene`]. A host calls [`Ui::begin`], lets the app declare, then [`Ui::finish`]:
//! while that says [`Outcome::Again`] the app declares once more, so what's painted always includes what the input
//! changed.

use std::mem;

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Painted,
    Again,
}

impl Ui {
    /// Routes the events against the last tree and opens the root. `now` is in seconds.
    pub fn begin(&mut self, events: Vec<Event>, now: f64) {
        self.passes = if self.again { self.passes + 1 } else { 1 };
        if !self.again {
            self.dt = ((now - self.now) as f32).clamp(0.0, 0.05);
            self.now = now;
            // Declaring again must not lose what was asked for in the pass that saw the click
            self.requests.clear();
            self.motions.tick += 1;
        }
        route(self, events);
        self.again = false;
        self.frame += 1;
        self.unsettled = false;
        // A pass that was thrown away isn't what was on screen, exits still need the one before
        if mem::replace(&mut self.motions.whole, false) {
            mem::swap(&mut self.nodes, &mut self.old_nodes);
            mem::swap(&mut self.text_pool, &mut self.old_pool);
            mem::swap(&mut self.marks, &mut self.old_marks);
            mem::swap(&mut self.spans, &mut self.old_spans);
            mem::swap(&mut self.outlines, &mut self.old_outlines);
            mem::swap(&mut self.paint_list, &mut self.old_paint_list);
            mem::swap(&mut self.brush.pool, &mut self.brush.old_pool);
            self.brush.old_frame = self.frame - 1;
        }
        self.nodes.clear();
        self.text_pool.clear();
        self.marks.clear();
        self.outlines.clear();
        self.paint_list.clear();
        self.brush.pool.clear();
        self.brush.canvases.clear();
        self.said.clear();
        self.spans.clear();
        self.wake_at = NEVER;
        self.open.clear();
        self.scope = 0;
        self.floats.closing = false;
        self.start(Style {
            key: Str::from_static("window"),
            role: Role::Window,
            w: Len::Px(self.size.x),
            h: Len::Px(self.size.y),
            ..Style::DEFAULT
        });
    }

    pub fn finish(&mut self) -> Outcome {
        // Toasts come last, above everything
        self.open.truncate(1);
        self.scope = 0;
        self.show_toasts();
        self.open.clear();
        scroll_by_keys(self);
        if self.again {
            return Outcome::Again;
        }
        // Brings back nodes that play their exit, forgets the ones that are gone
        retire(self);
        layout(self);
        check_reads(self);
        // A canvas that got another size than it was drawn for is drawn again
        check_canvases(self);
        if self.again {
            return Outcome::Again;
        }
        settle_edits(self);
        if self.again {
            return Outcome::Again;
        }
        arrange(self);
        move_on(self);
        settle_input(self);
        if self.again {
            return Outcome::Again;
        }
        paint(self);
        Outcome::Painted
    }
}

#[cfg(test)]
mod paint_tests;
#[cfg(test)]
mod tests;
