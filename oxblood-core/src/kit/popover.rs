//! Panels that float next to something, and what all things that float share: growing out of the side they're on, hiding
//! with what they belong to, and what's open.
//!
//! The app says whether one is open and hears when the user closes it, see [`Closed`]. It isn't changed in place because a
//! body that uses `app` can't be in the same call as `&mut app.open`:
//! ```ignore
//! ui.row(style(), |ui| {
//!     if ui.button("Filter", style()) { app.filtering = !app.filtering }
//!     let filter = ui.last_id();
//!     let closed = ui.popover(app.filtering, Popover::DEFAULT.anchor(filter), |ui| {
//!         ui.checkbox("Only unread", &mut app.unread, style());
//!         if ui.button("Done", style()) { ui.close() }
//!     });
//!     if closed.is_some() { app.filtering = false }
//! });
//! ```
//! The body can also just say `app.filtering = false`.

use crate::*;

defaults! {
    /// What menus, combos, toasts and tooltips remember between frames. One menu or list is open at a time, so none of them
    /// needs a place of its own.
    #[derive(Clone, Debug)]
    pub struct Floats {
        /// [`Ui::close`] was called and the thing around it hasn't heard yet
        pub(crate) closing: bool = false,
        /// [`Ui::enter_pressed`] was called and the dialog around it hasn't heard yet
        pub(crate) enter: bool = false,
        pub(crate) opened: Opened = Opened::DEFAULT,
        pub(crate) typed: Typed = Typed::DEFAULT,
        pub(crate) menus: Vec<MenuLevel> = Vec::new(),
        pub(crate) in_menus: Vec<MenuSpot> = Vec::new(),
        pub(crate) bar: Bar = Bar::DEFAULT,
        pub(crate) combo: ComboOpen = ComboOpen::DEFAULT,
        pub(crate) suggest: Suggesting = Suggesting::DEFAULT,
        pub(crate) tip: TipTime = TipTime::DEFAULT,
        pub(crate) toasts: Toasts = Toasts::DEFAULT,
    }
}

defaults! {
    /// The menu or list that's open, by the node it belongs to. For those where the app doesn't keep that itself.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Opened {
        pub(crate) owner: u64 = 0,
        /// The last pass its owner was declared in. If that's longer ago, nothing is open.
        pub(crate) seen: u64 = 0,
        /// Where in the window, for a menu at the pointer
        pub(crate) at: Vec2 = Vec2::DEFAULT,
        pub(crate) by_keyboard: bool = false,
        /// The menu bar the owner is in
        pub(crate) bar: u64 = 0,
    }
}

/// How something that was open got closed. It's told once, by [`Ui::popover`], [`Ui::menu`], [`Ui::dialog`] and [`Ui::sheet`],
/// and the app then doesn't declare it as open any more. Without that it stays, for one that asks first:
/// `Some(_) => if app.changed { app.asking = true } else { app.editing = false }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// [`Ui::close`] was called in it. Choosing something in a menu does that too.
    Called,
    /// Escape was pressed
    Escape,
    /// A press somewhere else
    Outside,
    /// A sheet was pushed back to where it came from
    Pushed,
}

options! {
    /// How a popover is placed and looks.
    #[derive(Clone, Debug)]
    pub struct Popover {
        pub place: Place = Place::Below,
        /// How it lines up with the edges of what it's next to, `Align::Stretch` makes it at least as wide
        pub align: Align = Align::Start,
        /// The node it's next to, or the open one when 0. See [`Ui::last_id`].
        pub anchor: u64 = 0,
        /// Points at what it's next to
        pub arrow: bool = false,
        pub style: Style = Style::DEFAULT,
    }
}

impl Ui {
    /// A panel next to the open node or `anchor`, while `open`. `Some` when it should close: by Escape, a press anywhere else
    /// or [`Ui::close`] in it. The focus goes to the first thing in it, and back afterwards.
    ///
    /// Give it a `label` or `key` in its style when there are two in one node.
    pub fn popover(&mut self, open: bool, how: Popover, body: impl FnOnce(&mut Ui)) -> Option<Closed> {
        if !open {
            return None;
        }
        self.start_popover(how);
        body(self);
        self.wants_input(ASK_OUTSIDE | ASK_ESCAPE);
        let closed = self.take_closed();
        self.shut();
        closed
    }

    fn start_popover(&mut self, how: Popover) {
        let Popover { place, align, anchor, arrow, style } = how;
        let base = Style {
            key: Str::from_static("popover"),
            role: Role::Group,
            place,
            anchor,
            self_align: Some(align),
            pad: 12.0,
            gap: self.theme.gap,
            scroll_y: true,
            ..self.panel_style()
        };
        if self.start_float(self.dress(base, style), arrow) {
            self.set_focus(self.id());
        }
    }

    /// Closes the popover, menu or dialog around the open node.
    pub fn close(&mut self) {
        self.floats.closing = true;
        self.declare_again();
    }

    /// Whether [`Ui::close`] was called in what's just been declared.
    pub(crate) fn take_close(&mut self) -> bool {
        std::mem::take(&mut self.floats.closing)
    }

    /// How the open node was closed, after its body. It has asked for the presses outside and the Escape it goes by.
    pub(crate) fn take_closed(&mut self) -> Option<Closed> {
        let s = self.signals_here();
        self.used(s.outside || s.escaped);
        if self.take_close() {
            Some(Closed::Called)
        } else if s.escaped {
            Some(Closed::Escape)
        } else if s.outside {
            Some(Closed::Outside)
        } else {
            None
        }
    }

    /// The id of the node declared last in the open one, to put something next to it: `let b = ui.last_id()`. 0 for none.
    pub fn last_id(&self) -> u64 {
        match self.nodes[self.here() as usize].last {
            NIL => 0,
            n => self.nodes[n as usize].id,
        }
    }

    /// How everything that floats looks.
    pub(crate) fn panel_style(&self) -> Style {
        let t = &self.theme;
        Style {
            backdrop: if t.panel.a < 1.0 { t.panel_blur } else { 0.0 },
            bg: t.panel,
            fg: t.text,
            border: 1.0,
            border_color: t.line,
            radius: t.radius,
            offset: 4.0,
            motion: t.motion,
            shadow: Shadow {
                color: rgba(if self.dark { 0x00000080 } else { 0x00000030 }),
                y: 8.0,
                blur: 24.0,
                ..Shadow::DEFAULT
            },
            enter: Look { opacity: 0.0, scale: 0.95, ..Look::DEFAULT },
            exit: Look { opacity: 0.0, scale: 0.97, ..Look::DEFAULT },
            ..Style::DEFAULT
        }
    }

    /// The open node wasn't there in the last frame. True in every pass until it's seen.
    pub fn appears(&self) -> bool {
        let kept = &self.kept[self.nodes[self.here() as usize].kept as usize];
        !kept.motion.placed || kept.leaving
    }

    /// Starts a floating node, which grows out of what it's next to and can't be seen or used while that is out of view.
    /// Says whether it's new.
    pub(crate) fn start_float(&mut self, mut s: Style, arrow: bool) -> bool {
        let at_point = is_set(s.left) && is_set(s.top);
        if s.anchor == 0 {
            s.anchor = self.id();
        }
        let anchor = s.anchor;
        let near = if at_point { rect(s.left, s.top, 0.0, 0.0) } else { self.rect_of(anchor).unwrap_or(Rect::DEFAULT) };
        let hidden = !at_point && self.is_out_of_view(anchor);
        if arrow {
            s.offset += ARROW;
        }
        let radius = s.radius;
        if hidden {
            s.opacity = 0.0;
            s.ghost = true;
            s.disabled = true;
        }
        let n = self.start(s) as usize;
        let r = self.laid();
        if !r.is_empty() {
            let from = nearest_in(r, near.center());
            let outline = if arrow { Some(self.arrow_outline(r, near, radius)) } else { None };
            let style = &mut self.nodes[n].style;
            style.enter = style.enter.grown_from(r, from);
            style.exit = style.exit.grown_from(r, from);
            if let Some(outline) = outline {
                style.outline = outline;
            }
        }
        self.appears()
    }

    /// A rounded box at `r` with an arrow to the middle of `near`, or to where that's closest.
    fn arrow_outline(&mut self, r: Rect, near: Rect, radius: f32) -> OutlineId {
        let to = near.center();
        let edge = radius + ARROW;
        let x = (to.x - r.x).min(r.w - edge).max(edge);
        let y = (to.y - r.y).min(r.h - edge).max(edge);
        self.outline(|s| {
            let join = SdfJoin::DEFAULT;
            s.fill(radius, join);
            // It starts well inside the box, so there's no border between the two
            let (a, wide) = (ARROW, ARROW * 2.0);
            if near.bottom() <= r.y {
                s.triangle(vec2(x - wide, a), vec2(x + wide, a), vec2(x, -a), join);
            } else if near.y >= r.bottom() {
                s.from(From::BottomLeft, |s| s.triangle(vec2(x - wide, -a), vec2(x + wide, -a), vec2(x, a), join));
            } else if near.right() <= r.x {
                s.triangle(vec2(a, y - wide), vec2(a, y + wide), vec2(-a, y), join);
            } else if near.x >= r.right() {
                s.from(From::TopRight, |s| s.triangle(vec2(-a, y - wide), vec2(-a, y + wide), vec2(a, y), join));
            }
        })
    }
}

/// How far an arrow sticks out, and half of how wide it is
pub(crate) const ARROW: f32 = 7.0;

/// The point of `r` that's nearest to `p`.
pub(crate) fn nearest_in(r: Rect, p: Vec2) -> Vec2 {
    vec2(p.x.clamp(r.x, r.right()), p.y.clamp(r.y, r.bottom()))
}

impl Look {
    /// Nodes scale around their middle. With this added to its `scale`, the point `from` of the node at `r` stays in place.
    pub(crate) fn grown_from(self, r: Rect, from: Vec2) -> Look {
        if !is_set(self.scale) {
            return self;
        }
        let by = from.sub(r.center()).scale(1.0 - self.scale);
        Look { x: or_else(self.x, 0.0) + by.x, y: or_else(self.y, 0.0) + by.y, ..self }
    }
}

impl Ui {
    /// Nothing of a node can be seen, because it's scrolled away or cut off, or it's in a float for which that's true.
    pub fn is_out_of_view(&mut self, id: u64) -> bool {
        let mut at = self.find_node(id);
        if at == NIL {
            return false;
        }
        let Some(seen) = self.rect_of(id) else { return false };
        // Not laid out yet
        if seen == Rect::DEFAULT {
            return false;
        }
        loop {
            let node = &self.nodes[at as usize];
            let floats = node.style.place.floats();
            if floats && node.style.ghost && node.style.disabled {
                return true;
            }
            at = node.parent;
            if at == NIL {
                return false;
            }
            let outer = &self.nodes[at as usize];
            let outer_id = outer.id;
            // What floats isn't cut by what it's in, but goes when that does
            if floats {
                return self.is_out_of_view(outer_id);
            }
            let cuts = outer.style.clip || outer.style.scroll_x || outer.style.scroll_y;
            if at != 0 && !cuts {
                continue;
            }
            let Some(around) = self.rect_of(outer_id) else { return false };
            if around.is_empty() {
                return false;
            }
            if seen.right() <= around.x
                || seen.bottom() <= around.y
                || seen.x >= around.right()
                || seen.y >= around.bottom()
            {
                return true;
            }
        }
    }

    /// Opens the menu or list of `owner`, and closes any other.
    pub(crate) fn open_for(&mut self, owner: u64, how: Opened) {
        self.floats.opened = Opened { owner, seen: self.frame, ..how };
        self.declare_again();
    }

    pub(crate) fn is_open_for(&mut self, owner: u64) -> bool {
        let opened = &mut self.floats.opened;
        if opened.owner != owner || opened.seen + 1 < self.frame {
            return false;
        }
        opened.seen = self.frame;
        true
    }

    pub(crate) fn close_for(&mut self, owner: u64) {
        if self.floats.opened.owner != owner {
            return;
        }
        self.floats.opened.owner = 0;
        self.declare_again();
    }
}

defaults! {
    /// What was typed lately at the node `owner`.
    #[derive(Clone, Debug)]
    pub(crate) struct Typed {
        pub(crate) owner: u64 = 0,
        pub(crate) text: String = String::new(),
        pub(crate) at: f64 = 0.0,
    }
}

/// A pause this long starts over.
pub(crate) const TYPING_PAUSE: f64 = 1.0;

impl Ui {
    /// Takes what was typed since the last pass. True when there's something new to look for in `ui.floats.typed.text`.
    /// Only while `owner` or something in it has the focus.
    pub(crate) fn take_typed(&mut self, owner: u64) -> bool {
        let mut new = String::new();
        self.input.keys.retain(|key| {
            let Event::Text(text) = key else { return true };
            new.push_str(text);
            false
        });
        if new.is_empty() {
            return false;
        }
        let typed = &mut self.floats.typed;
        if typed.owner != owner || self.now - typed.at > TYPING_PAUSE {
            typed.text.clear();
        }
        // Space alone presses things
        if typed.text.is_empty() && new == " " {
            return false;
        }
        typed.owner = owner;
        typed.at = self.now;
        typed.text.push_str(&new);
        self.used(true)
    }

    /// Something is being typed at `owner`, so Space is a part of it.
    pub(crate) fn is_typing(&self, owner: u64) -> bool {
        let typed = &self.floats.typed;
        typed.owner == owner && self.now - typed.at <= TYPING_PAUSE && !typed.text.is_empty()
    }
}

/// Texts to choose from, by index. What takes `&[impl AsRef<str>]` hands them on as this, so most of it is compiled once.
pub(crate) trait Names {
    fn count(&self) -> usize;
    fn name(&self, i: usize) -> &str;
}

impl<S: AsRef<str>> Names for &[S] {
    fn count(&self) -> usize {
        self.len()
    }

    fn name(&self, i: usize) -> &str {
        self[i].as_ref()
    }
}

/// The next name after `from` that starts with `typed`, or `from` itself if it still does. The same letter again and
/// again goes through all that start with it, as in the system's lists. `names.count()` when there's none.
pub(crate) fn find_typed(names: &dyn Names, from: usize, typed: &str) -> usize {
    let n = names.count();
    if n == 0 || typed.is_empty() {
        return n;
    }
    let first = next_grapheme(typed, 0);
    let mut repeats = typed.len() > first;
    let mut at = first;
    while at < typed.len() {
        let next = next_grapheme(typed, at);
        if typed[at..next] != typed[..first] {
            repeats = false;
        }
        at = next;
    }
    let look = if repeats { &typed[..first] } else { typed };
    let skip = usize::from(repeats || typed.len() == first);
    (0..n)
        .map(|i| if from >= n { i } else { (from + skip + i) % n })
        .find(|&k| starts_like(names.name(k), look))
        .unwrap_or(n)
}

/// `name` starts with `with`, in small or capital letters.
pub(crate) fn starts_like(name: &str, with: &str) -> bool {
    let (mut at, mut want) = (0, 0);
    while want < with.len() {
        if at >= name.len() {
            return false;
        }
        let a = next_grapheme(name, at);
        let b = next_grapheme(with, want);
        if !eq_fold(&name[at..a], &with[want..b]) {
            return false;
        }
        at = a;
        want = b;
    }
    true
}

impl Ui {
    /// [`Ui::shortcut_of`] for another node than the open one.
    pub(crate) fn shortcut_on(&mut self, node: u64, keys: Shortcut) -> bool {
        self.input.shortcuts.push(InputShortcut { node, keys });
        let fired = self.input.fired.is_some_and(|f| f.node == node && f.keys == keys);
        self.used(fired)
    }

    /// A key without modifiers, on the open node.
    pub(crate) fn plain_key(&mut self, key: Key) -> bool {
        self.shortcut_of(Shortcut::new(key))
    }
}

#[cfg(test)]
mod tests;
