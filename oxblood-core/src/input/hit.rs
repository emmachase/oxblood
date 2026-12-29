//! What's where: which node is on top, and which of the nodes around it wants something.

use crate::*;

// What a node wants, in [`Node::asks`]. Reading a signal says so.

pub const ASK_PRESS: u32 = 1;
pub const ASK_RIGHT: u32 = 2;
pub const ASK_DRAG: u32 = 4;
pub const ASK_WHEEL: u32 = 8;
pub const ASK_FILES: u32 = 16;
/// Presses outside of it, and Escape
pub const ASK_OUTSIDE: u32 = 32;
pub const ASK_ESCAPE: u32 = 64;
/// Keys that edit text, and with `LINES` also Enter, Up and Down
pub const ASK_KEYS: u32 = 128;
pub const ASK_LINES: u32 = 256;
pub const ASK_PINCH: u32 = 512;
/// With `ASK_KEYS`, Tab too, but not Shift+Tab
pub const ASK_TABS: u32 = 1024;
/// Every key but Tab, before shortcuts and all else
pub const ASK_ALL_KEYS: u32 = 2048;
/// The wheel, but only when it goes this way
pub const ASK_WHEEL_LEFT: u32 = 4096;
pub const ASK_WHEEL_UP: u32 = 8192;
pub const ASK_WHEEL_RIGHT: u32 = 16384;
pub const ASK_WHEEL_DOWN: u32 = 32768;
/// The wheel, whichever way it goes, when nothing further out wants it either
pub const ASK_WHEEL_SPARE: u32 = 65536;

impl Kept {
    fn scale_now(&self) -> f32 {
        self.channels.now[Channel::Scale as usize]
    }

    fn turn_now(&self) -> f32 {
        self.channels.now[Channel::Rotate as usize]
    }

    /// Takes back how a node is scaled and turned around its middle, as [`paint`] does it.
    fn unturned(&self, at: Vec2) -> Vec2 {
        let scale = self.scale_now();
        let turn = self.turn_now();
        // Nothing can be seen at 0, so there's no place to find
        if (scale == 1.0 && turn == 0.0) || scale <= 0.0 {
            return at;
        }
        let middle = self.shown.center();
        let d = at.sub(middle).scale(1.0 / scale);
        let sin = (turn * FULL_TURN).sin();
        let cos = (turn * FULL_TURN).cos();
        vec2(middle.x + d.x * cos + d.y * sin, middle.y + d.y * cos - d.x * sin)
    }

    /// Scaled to 0, so nothing can be seen of it and what's inside.
    fn is_nothing(&self) -> bool {
        self.motion.placed && self.scale_now() <= 0.0
    }
}

impl Style {
    pub(crate) fn starts_layer(&self) -> bool {
        self.place.floats() || self.modal
    }
}

impl Ui {
    /// Its place in the tree, or [`NIL`] when it isn't declared right now.
    pub fn find_node(&self, id: u64) -> u32 {
        if id == 0 {
            return NIL;
        }
        let Some(&k) = self.index.get(&id) else { return NIL };
        let n = self.kept[k as usize].node;
        if self.nodes.get(n as usize).is_some_and(|node| node.id == id) { n } else { NIL }
    }

    /// The other half of node `n`.
    pub(crate) fn kept_at(&self, n: u32) -> &Kept {
        &self.kept[self.nodes[n as usize].kept as usize]
    }

    /// `n` and everything around it, from the inside out. Nothing for [`NIL`].
    pub(crate) fn outward(&self, n: u32) -> impl Iterator<Item = (u32, &Node)> {
        let mut at = n;
        std::iter::from_fn(move || {
            // No tree is that big, so `NIL` finds nothing
            let node = self.nodes.get(at as usize)?;
            Some((std::mem::replace(&mut at, node.parent), node))
        })
    }

    /// A point of the window to where it would be if neither `n` nor anything around it was scaled or turned, which is how
    /// [`Kept::shown`] counts. Floats don't turn with what they're declared in.
    pub(crate) fn point_in(&self, n: u32, at: Vec2) -> Vec2 {
        if n == NIL {
            return at;
        }
        let node = &self.nodes[n as usize];
        let outer = if node.style.place.floats() { at } else { self.point_in(node.parent, at) };
        self.kept[node.kept as usize].unturned(outer)
    }

    /// Where a point of the window is from the node's own top left.
    pub(crate) fn point_from(&self, n: u32, at: Vec2) -> Vec2 {
        self.point_in(n, at).sub(self.shown_at(n))
    }

    /// Where a node's top left is in the window, before scale and rotation.
    pub(crate) fn shown_at(&self, n: u32) -> Vec2 {
        let r = self.kept_at(n).shown;
        vec2(r.x, r.y)
    }

    /// Declared in this frame, and not a node that only plays its `exit`.
    pub(crate) fn is_alive(&self, n: u32) -> bool {
        self.kept_at(n).node == n
    }

    /// The end of the nodes that are inside `n`, which are all right behind it.
    pub(crate) fn end_of(&self, n: u32) -> u32 {
        let mut i = n + 1;
        while self.nodes.get(i as usize).is_some_and(|node| node.parent != NIL && node.parent >= n) {
            i += 1;
        }
        i
    }
}

/// Where the topmost modal node is in [`Ui::order`], 0 when there's none. What's before it can't be reached.
pub(crate) fn modal_from(ui: &Ui) -> usize {
    ui.order.iter().rposition(|&n| ui.nodes[n as usize].style.modal && ui.is_alive(n)).unwrap_or(0)
}

/// For each node its place in [`Ui::order`], and [`NIL`] when something modal is above it.
pub(crate) fn reachable_ranks(ui: &Ui) -> Vec<u32> {
    let mut ranks = vec![NIL; ui.nodes.len()];
    for (i, &n) in ui.order.iter().enumerate().skip(modal_from(ui)) {
        ranks[n as usize] = i as u32;
    }
    ranks
}

/// `n` is `outer` or inside it.
pub(crate) fn is_inside(ui: &Ui, n: u32, outer: u32) -> bool {
    let mut at = n;
    while at != NIL && at > outer {
        at = ui.nodes[at as usize].parent;
    }
    at == outer && at != NIL
}

/// `n` was declared to float above `popover`, like a toast above a dialog, so it isn't what's around it.
pub(crate) fn is_above(ui: &Ui, n: u32, popover: u32) -> bool {
    // The upper one of the two
    n != NIL && ui.order.iter().rev().find(|&&at| at == n || at == popover) == Some(&n)
}

/// The topmost node at a point of the window, or [`NIL`]. A node that's a `ghost` doesn't count, and what's in it only
/// counts when it wants input, so a layer over everything can hold buttons and a tooltip is out of the way. Nothing in a
/// ghost that's disabled counts. Goes by [`Ui::order`], so it's only right after a layout.
pub fn node_at(ui: &Ui, at: Vec2) -> u32 {
    // Nothing is seen there, though boxes may reach out of the window
    if !rect(0.0, 0.0, ui.size.x, ui.size.y).contains(at) {
        return NIL;
    }
    let points = turned_points(ui, at);
    let is_hit = |n: u32| {
        let over = match points.get(n as usize) {
            Some(p) => p.inside,
            None => ui.kept_at(n).visible.contains(at),
        };
        over && ui.is_alive(n) && takes_point(ui, n, at)
    };
    ui.order[modal_from(ui)..].iter().copied().rfind(|&n| is_hit(n)).unwrap_or(NIL)
}

/// A point as one node sees it, whether nothing around cuts it off there, and whether it's in the node's box too.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TurnedPoint {
    pub(crate) at: Vec2,
    pub(crate) open: bool,
    pub(crate) inside: bool,
}

/// For each node, when any is scaled or turned. Mostly none is, and then this is empty and [`Kept::visible`] is right.
fn turned_points(ui: &Ui, at: Vec2) -> Vec<TurnedPoint> {
    let turned = ui.nodes.iter().any(|node| {
        let kept = &ui.kept[node.kept as usize];
        let scale = kept.scale_now();
        (scale != 1.0 && scale > 0.0) || kept.turn_now() != 0.0 || kept.is_nothing()
    });
    if !turned {
        return Vec::new();
    }
    let mut points: Vec<TurnedPoint> = Vec::with_capacity(ui.nodes.len());
    for node in &ui.nodes {
        let mut outer = at;
        let mut open = true;
        if node.parent != NIL && !node.style.place.floats() {
            let p = points[node.parent as usize];
            outer = p.at;
            // What isn't cut can reach out of its parent, but not out of what cuts the parent
            let style = &ui.nodes[node.parent as usize].style;
            open = if style.clip || style.scroll_x || style.scroll_y { p.inside } else { p.open };
        }
        let kept = &ui.kept[node.kept as usize];
        if kept.is_nothing() {
            open = false;
        }
        let own = kept.unturned(outer);
        points.push(TurnedPoint { at: own, open, inside: open && kept.shown.contains(own) });
    }
    points
}

/// Whether a node with `at` in its box is really there: not a ghost, and inside its outline and those that cut it.
pub(crate) fn takes_point(ui: &Ui, n: u32, at: Vec2) -> bool {
    let node = &ui.nodes[n as usize];
    let style = &node.style;
    if style.ghost || !ui.inside_outline(n, at) {
        return false;
    }
    let mut ghostly = false;
    let mut floats = style.place.floats();
    for (p, outer) in ui.outward(node.parent) {
        if outer.style.ghost {
            if outer.style.disabled {
                return false;
            }
            ghostly = true;
        }
        if !floats && outer.style.clip && !ui.inside_outline(p, at) {
            return false;
        }
        floats |= outer.style.place.floats();
    }
    !ghostly || style.pressable || style.focusable || style.selectable || node.asks != 0
}

pub(crate) fn wants(n: &Node, ask: u32) -> bool {
    if ask == ASK_PRESS {
        return n.style.pressable || (n.asks & (ASK_PRESS | ASK_DRAG)) != 0;
    }
    (n.asks & ask) != 0
}

/// The nearest node around `n` that wants something, or [`NIL`]. Nothing disabled gets anything, and what floats
/// doesn't pass it on to what it's declared in: pressing a menu isn't pressing the button it belongs to.
pub(crate) fn target_of(ui: &Ui, n: u32, ask: u32) -> u32 {
    let mut found = NIL;
    for (at, node) in ui.outward(n) {
        if node.style.disabled {
            return NIL;
        }
        if found == NIL && wants(node, ask) {
            found = at;
        }
        if node.style.starts_layer() {
            break;
        }
    }
    found
}

/// The topmost node that wants to know about presses outside of it or Escape.
pub(crate) fn top_popover(ui: &Ui, ask: u32) -> u32 {
    let reachable = &ui.order[modal_from(ui)..];
    reachable.iter().copied().rfind(|&n| (ui.nodes[n as usize].asks & ask) != 0 && ui.is_alive(n)).unwrap_or(NIL)
}
