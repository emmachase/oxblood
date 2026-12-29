//! Pages the user turns with the wheel or a touchpad:
//! ```ignore
//! if let Some(to) = ui.pager("welcome", app.page, 3, PagerLook::DEFAULT, |ui, i| ..) { app.page = to }
//! ```

use crate::*;

options! {
    /// How a [`Ui::pager`] works.
    #[derive(Clone, Debug)]
    pub struct PagerLook {
        /// The pages are beside each other instead of below. A wheel that only goes up and down turns them too, unless
        /// something around them can scroll that way.
        pub across: bool = false,
        /// For pages that belong to something that moves, as for [`Ui::pages`]
        pub ids: Vec<u64> = Vec::new(),
        /// Pages that were shown once stay as they were, see [`PagesLook`]
        pub keep: bool = false,
        /// It has the size it's given: `style().h(Len::Fill)`, or that of the page when none is. Its `motion` is that of the pages.
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    struct PagerPlace {
        /// The page of the last frame, its node, and whether there was one
        page: usize = 0,
        node: u64 = 0,
        known: bool = false,
        /// Where the sheet with all pages is, in pages from the first
        spot: f32 = 0.0,
        /// How far it's pulled over without being turned yet, positive is toward the next one
        pull: f32 = 0.0,
        /// It was pulled before this frame already
        held: bool = false,
        /// How far from its page the sheet still was when the fingers took it
        slip: f32 = 0.0,
        /// This scroll has turned one already, that way, at that time
        turned: f32 = 0.0,
        at: f64 = 0.0,
    }
}

/// So many points turn a page, or one notch of a wheel
const PAGER_PULL: f32 = 60.0;
/// A wheel that goes on turning takes the next page after so many seconds
const PAGER_AGAIN: f64 = 0.4;
/// The number that moves the sheet
const PAGER_SHEET: &str = "sheet";

fn pager_scope(around: u64, ids: &[u64], i: usize) -> u64 {
    id_nth(around, 0x17, ids.get(i).copied().unwrap_or(i as u64))
}

impl Ui {
    /// The node of page `i` in the open one.
    fn pager_node(&mut self, ids: &[u64], i: usize) -> u64 {
        let around = self.scope;
        self.scope = pager_scope(around, ids, i);
        let node = self.id_inside("page");
        self.scope = around;
        node
    }

    /// Where the pager `key` in the open node is, from 0.0 at the first page: 0.5 is halfway to the second. It has the slide and
    /// the fingers in it, for something that moves along: `ui.block(style().image(art).y(-80.0 * ui.pager_at("steps")))`.
    pub fn pager_at(&self, key: &str) -> f32 {
        let state = self.index.get(&self.id_inside(key)).and_then(|&k| self.kept[k as usize].state.as_ref());
        state.and_then(|s| s.downcast_ref::<PagerPlace>()).map_or(0.0, |p| p.spot)
    }

    /// Shows page `current` of `count`. `Some` with another one when the user turned to it with the wheel or a touchpad. One
    /// scroll turns one page, however long it is. The page follows the fingers and goes back when they stop too early. A
    /// change by the app slides too. The pages are one sheet: on the way to one further off those between them pass. What
    /// scrolls inside of a page goes first, and at its first and last page the scroll is for what's around it.
    ///
    /// The body is called with the number of the page to declare, and for each that's seen while they slide. It can change the
    /// page too, with a button on it: `if ui.button("Next", style()) { app.page = i + 1 }`.
    pub fn pager(
        &mut self,
        key: &str,
        current: usize,
        count: usize,
        how: PagerLook,
        mut body: impl FnMut(&mut Ui, usize),
    ) -> Option<usize> {
        self.pager_of(key, current, count, how, &mut body)
    }

    fn pager_of(
        &mut self,
        key: &str,
        current: usize,
        count: usize,
        how: PagerLook,
        body: &mut dyn FnMut(&mut Ui, usize),
    ) -> Option<usize> {
        let PagerLook { across, ids, keep, mut style } = how;
        let motion = or_motion(std::mem::replace(&mut style.motion, Motion::Default), SNAPPY);
        if style.key.is_empty() {
            style.key = key.into();
        }
        let tall = !matches!(style.h, Len::Fit);
        self.start(self.dress(Style { clip: true, ..Style::DEFAULT }, style));
        let r = self.laid();
        let size = if across { r.w } else { r.h };

        let mut p = *self.state(PagerPlace::DEFAULT);
        let page = turn_page(self, &mut p, current, count, across, size);

        let around = self.scope;
        let node = self.pager_node(&ids, page);
        // The same page with another number, because there are more or fewer before it, stays where it is
        if p.known && p.page != page && p.node == node {
            let by = page as f32 - p.page as f32;
            self.shift_number(PAGER_SHEET, by);
            p.spot += by;
        }
        p.spot = self.pager_sheet(&mut p, page, count, size, motion);
        p.page = page;
        p.node = node;
        p.known = true;
        for i in 0..count {
            self.scope = pager_scope(around, &ids, i);
            let shown = i == page;
            let there = (i as f32 - p.spot) * size;
            let seen = shown || there.abs() < size - 0.5;
            if !seen && !(keep && self.index.contains_key(&self.id_inside("page"))) {
                continue;
            }
            let h = if tall { Len::Fill } else { Len::Fit };
            // All of them move as the sheet does, so none has a motion of its own
            let mut s = Style {
                key: Str::from_static("page"),
                role: Role::TabPanel,
                h,
                motion: Motion::None,
                layout_motion: Motion::None,
                ..Style::DEFAULT
            };
            if seen {
                if across {
                    s.x = there;
                } else {
                    s.y = there;
                }
            }
            if !shown {
                // As big as it was, so nothing inside changes
                s.place = Place::Absolute;
                s.left = if seen { 0.0 } else { AWAY };
                s.right = if seen { 0.0 } else { -AWAY };
                s.top = 0.0;
                if tall {
                    s.bottom = 0.0;
                }
                s.ghost = true;
                s.disabled = !seen;
            }
            self.start(s);
            // The slide's motion isn't that of what's inside
            self.start(Style {
                h,
                motion: self.theme.motion,
                layout_motion: self.theme.layout_motion,
                ..Style::DEFAULT
            });
            body(self, i);
            self.shut();
            self.shut();
        }
        self.scope = around;
        *self.state(PagerPlace::DEFAULT) = p;
        self.shut();
        (page != current).then_some(page)
    }

    /// Moves the sheet to `page` or with the fingers, and says where it is.
    fn pager_sheet(&mut self, p: &mut PagerPlace, page: usize, count: usize, size: f32, motion: Motion) -> f32 {
        let to = page as f32;
        // The fingers take the sheet where it is, and then it goes on from there with their speed
        if p.pull != 0.0 && !p.held {
            p.slip = p.spot - to;
        }
        if p.pull != 0.0 && size > 0.0 {
            // There may be no pages any more
            self.drive(PAGER_SHEET, (to + p.slip + p.pull / size).max(0.0).min(count as f32 - 1.0));
        }
        // It ends when nobody can see the rest of the way
        let rest = if size > 0.0 { 0.1 / size / to.clamp(1.0, 50.0) } else { 0.001 };
        self.animate_to(PAGER_SHEET, to, to, motion, rest)
    }
}

/// Pulls the sheet by what the wheel or fingers did, and says the page it's at then.
fn turn_page(ui: &mut Ui, p: &mut PagerPlace, current: usize, count: usize, across: bool, size: f32) -> usize {
    let mut page = current;
    let (back, on) = (current > 0, current + 1 < count);
    // None at all would be every way
    let w = if count < 2 {
        Wheel::DEFAULT
    } else if across {
        ui.wheel(WheelWays { left: back, right: on, spare: true, ..WheelWays::DEFAULT })
    } else {
        ui.wheel(WheelWays { up: back, down: on, ..WheelWays::DEFAULT })
    };
    let by = if !across || w.delta.x.abs() < w.delta.y.abs() { w.delta.y } else { w.delta.x };
    if w.began {
        p.pull = 0.0;
        p.turned = 0.0;
    }
    p.held = p.pull != 0.0;
    if by != 0.0 && size > 0.0 {
        // The other way is a new wish, and so is a wheel that goes on
        if by * p.turned < 0.0 || (w.phase == Phase::Notch && ui.now - p.at >= PAGER_AGAIN) {
            p.turned = 0.0;
        }
        if p.turned == 0.0 {
            p.pull = (p.pull + by).clamp(if back { -size } else { 0.0 }, if on { size } else { 0.0 });
            let enough = if w.phase == Phase::Notch { 1.0 } else { PAGER_PULL.min(size * 0.5) };
            if p.pull.abs() >= enough {
                page = if p.pull > 0.0 { current + 1 } else { current - 1 };
                p.turned = p.pull;
                p.at = ui.now;
                p.pull = 0.0;
            }
        }
    }
    if w.ended {
        p.pull = 0.0;
    }
    page
}

#[cfg(test)]
mod tests;
