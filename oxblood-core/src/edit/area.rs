//! Editing text of many lines in a node that scrolls.

use crate::*;

/// How many line heights above and below what can be seen are declared too.
const AREA_SPARE: f32 = 4.0;

impl Ui {
    /// Edits text of any number of lines in the open node, which has to be `focusable` and `scroll_y`. Only the lines that
    /// can be seen are declared, so its length hardly matters. `lines` is how high the area gets before it scrolls, for the
    /// first layout.
    pub fn edit_area(&mut self, text: &mut String, lines: u32, how: Editing) -> EditReply {
        let id = self.id();
        let field = self.here();
        let kept = self.nodes[field as usize].kept as usize;
        let pad = self.nodes[field as usize].style.padding();
        let mut f = self.take_field(id);
        let off = is_disabled(self, field);
        f.editor.multiline = true;
        f.editor.read_only = how.read_only;
        f.editor.max = how.limit;

        // What the last layout said
        let mut a = std::mem::take(&mut f.area);
        let first_time = a.parts.is_empty();
        a.learn(self);
        let scrolled = self.kept[kept].scroll.y - pad.t;
        let mut held = a.part_at(scrolled);
        let into = if first_time { 0.0 } else { scrolled - a.parts[held].y };
        if a.update(text) {
            f.editor.sync(text);
            held = held.min(a.parts.len() - 1);
        }
        let room = self.rect_of(f.text_id).map_or(0.0, |r| r.w);
        let was = a.parts[held].y;
        // Without a width it's one line for each
        a.fit(if how.wrap { room } else { 0.0 }, self.text_size_here() * 1.3);
        if a.parts[held].y != was && self.kept[kept].scroll.y > 0.0 {
            // Guesses changed, but what can be seen stays
            let y = a.parts[held].y + into + pad.t;
            self.kept[kept].scroll.y = y;
            self.kept[kept].scroll_to.y = y;
        }

        f.take_focus(self, off);
        let mut r = EditReply::DEFAULT;
        if !off {
            let view_h = self.kept[kept].laid.h;
            f.editor.page = if a.line_h > 0.0 { ((view_h / a.line_h) as usize).max(2) - 1 } else { 10 };
            let keys = self.take_keys(true, how.tabs && !f.leaving);
            let keys = f.with_tabs(keys, how.tabs);
            let press = f.take_press(self);
            if !keys.is_empty() || press != PressTurn::None {
                let at = f.point_in(self, f.text_id);
                let all = AreaLines { area: a, texts: std::mem::take(&mut self.texts) };
                r = f.type_in(self, text, keys, &all);
                match press {
                    PressTurn::Down => {
                        f.editor.end_compose();
                        let clicks = self.signals_here().clicks;
                        f.editor.press(text, &all, all.line_at(at.y), at.x, clicks, self.input.mods.shift);
                    }
                    PressTurn::Held => f.editor.drag(text, &all, all.line_at(at.y), at.x),
                    PressTurn::None => {}
                }
                self.texts = all.texts;
                a = all.area;
                if r.changed {
                    a.update(text);
                }
            }
        }
        if f.held {
            let to = self.input.pointer;
            scroll_past_edge(self, kept as u32, to);
        }
        self.declare_area(&mut f, &mut a, &how, off, lines);
        f.area = a;
        self.keep_field(f);
        r
    }

    /// The text of an area, for whoever asks what's in it.
    pub(crate) fn edited_text(&self, id: u64) -> String {
        self.input.fields.iter().find(|f| f.id == id).map_or_else(String::new, |f| f.area.text.clone())
    }

    /// The text size of the open node, as far as styles say.
    fn text_size_here(&self) -> f32 {
        let mut at = self.here();
        while at != NIL {
            let node = &self.nodes[at as usize];
            if is_set(node.style.size) {
                return node.style.size;
            }
            at = node.parent;
        }
        self.theme.size
    }

    fn declare_area(&mut self, f: &mut EditField, a: &mut AreaText, how: &Editing, off: bool, lines: u32) {
        let field = self.here();
        let kept = self.nodes[field as usize].kept as usize;
        let pad = self.nodes[field as usize].style.padding();
        let laid_h = self.kept[kept].laid.h;
        let view_h = if laid_h > 0.0 { laid_h } else { (lines as f32 * a.line_h).min(self.size.y) };
        let shown = self.focus == f.id && !off;
        let at = a.part_at_byte(f.editor.caret);
        if f.reveal && shown {
            // Far away there's nothing laid out yet, so go there first
            let p = a.parts[at];
            let top = self.kept[kept].scroll.y - pad.t;
            if p.y > top + view_h || p.y + p.h < top {
                let y = scroll_showing(top + pad.t, view_h, p.y + pad.t, a.line_h).max(0.0);
                self.kept[kept].scroll.y = y;
                self.kept[kept].scroll_to.y = y;
            }
        }
        let top = self.kept[kept].scroll.y - pad.t;
        let spare = a.line_h * AREA_SPARE + if shown { view_h } else { 0.0 };
        let seen = AreaSpan { from: a.part_at(top - spare), to: a.part_at(top + view_h + spare) + 1 };
        let mut spans = (seen, None);
        if shown {
            // Up and Down need the lines around the caret
            let near = AreaSpan { from: at.saturating_sub(1), to: (at + 2).min(a.parts.len()) };
            spans = if near.to < seen.from {
                (near, Some(seen))
            } else if near.from > seen.to {
                (seen, Some(near))
            } else {
                (AreaSpan { from: near.from.min(seen.from), to: near.to.max(seen.to) }, None)
            };
        }

        let holder = self.start(Style {
            motion: Motion::None,
            layout_motion: Motion::None,
            // A long word doesn't make it wider than there's room for
            min_w: if how.wrap { 0.0 } else { UNSET },
            ..Style::DEFAULT
        });
        if !how.wrap {
            self.nodes[field as usize].style.scroll_x = true;
        }
        f.text_id = self.nodes[holder as usize].id;
        let mut pin = EditPin::new(self.frame, field, field);
        pin.reveal = f.reveal;
        pin.types = !how.read_only;
        if seen.from > 0 {
            pin.from = a.parts[seen.from].y + pad.t;
        }
        if seen.to < a.parts.len() {
            let last = a.parts[seen.to - 1];
            pin.to = last.y + last.h + pad.t;
        }
        // Before the first layout nobody knows how high a line is
        pin.stale = a.shown.is_empty();
        let anchor = a.part_at(top);
        let selected = if shown { f.editor.selection() } else { EditRange::DEFAULT };
        let before = std::mem::take(&mut a.shown);
        if a.text.is_empty() && !f.editor.is_composing() {
            self.show_hint(&how.hint, how.text_align, false);
        }
        let mut y = 0.0;
        for s in std::iter::once(spans.0).chain(spans.1) {
            if a.parts[s.from].y > y {
                self.block(Style { h: Len::Px(a.parts[s.from].y - y), ..Style::DEFAULT });
            }
            for i in s.from..s.to {
                let p = a.parts[i];
                let outer = self.start(Style::DEFAULT);
                if i == anchor && top > 0.0 {
                    pin.anchor = outer;
                    pin.anchor_y = p.y + pad.t;
                }
                let part = EditRange { from: selected.from.max(p.from), to: selected.to.min(p.to) };
                let past = !selected.is_empty() && selected.from <= p.to && selected.to > p.to;
                if !part.is_empty() || past {
                    if p.para == NIL {
                        pin.stale = true;
                    } else {
                        let inside = if part.is_empty() {
                            EditRange::DEFAULT
                        } else {
                            EditRange { from: part.from - p.from, to: part.to - p.from }
                        };
                        self.show_selected(p.para, inside, past);
                    }
                }
                let text = &a.text[p.from..p.to];
                let n = if i == at && shown {
                    let caret = f.editor.caret - p.from;
                    pin.text = self.declare_caret_part(&f.editor, text, caret, how);
                    pin.spot =
                        TextSpot { at: (caret + f.editor.composing_caret) as u32, upstream: f.editor.at_line_end };
                    pin.text
                } else {
                    let n = self.start_text(text, EditRange::DEFAULT, area_text_style(text, how));
                    self.shut();
                    n
                };
                self.shut();
                a.shown.push(AreaShown { part: i, id: self.nodes[n as usize].id });
            }
            let last = &a.parts[s.to - 1];
            y = last.y + last.h;
        }
        // Paras are given to other texts after a while, so they only count until here
        for s in before {
            if let Some(p) = a.parts.get_mut(s.part) {
                p.para = NIL;
            }
        }
        if a.height() > y {
            self.block(Style { h: Len::Px(a.height() - y), ..Style::DEFAULT });
        }
        if shown && self.active && !how.read_only {
            pin.caret = f.show_caret(self, how.fg);
        }
        self.shut();
        self.input.pins.push(pin);
    }

    /// The part with the caret, and what's being composed there.
    fn declare_caret_part(&mut self, e: &Editor, text: &str, at: usize, how: &Editing) -> u32 {
        let n = if e.is_composing() {
            let whole = [&text[..at], &e.composing, &text[at..]].concat();
            let composed = EditRange { from: at, to: at + e.composing.len() };
            self.start_text(&whole, composed, area_text_style(&whole, how))
        } else {
            self.start_text(text, EditRange::DEFAULT, area_text_style(text, how))
        };
        self.shut();
        n
    }
}

impl EditField {
    /// Turns Tab into text, and notices Escape.
    fn with_tabs(&mut self, mut keys: Vec<Event>, tabs: bool) -> Vec<Event> {
        if !tabs {
            return keys;
        }
        for e in &mut keys {
            if let Event::KeyDown { key, .. } = *e {
                self.leaving = key == Key::Escape;
                if key == Key::Tab && !self.editor.read_only {
                    *e = Event::Text("\t".into());
                }
            }
        }
        keys
    }
}

/// A range of parts that are declared.
#[derive(Clone, Copy, Debug)]
struct AreaSpan {
    from: usize,
    to: usize,
}

fn area_text_style(text: &str, how: &Editing) -> Style {
    Style {
        pad_r: CARET_W,
        nowrap: !how.wrap,
        text_align: how.text_align,
        role: if text.is_empty() { Role::Text } else { Role::None },
        ..Style::DEFAULT
    }
}
