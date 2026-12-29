//! Moves every animated value toward where layout and style want it. Exits are in `motion/exit.rs`, what apps
//! call in `motion/app.rs` and the arithmetic in `motion/math.rs`.
//!
//! Everything happens in one walk in declaration order, so a parent is done before what's inside it. A node that's
//! where it should be costs a comparison and its place in the window. One that moves borrows a [`Run`].

mod app;
mod exit;
mod math;

use crate::*;

pub use app::*;
pub(crate) use exit::*;
pub(crate) use math::*;

// Sets of channels, a bit for each [`Channel`]
pub(crate) const PLACE_BITS: u32 = 0x0000_000f;
/// Position and size, and moving, scaling and turning what's painted
pub(crate) const BODY_BITS: u32 = 0x0000_00ff;
pub(crate) const LOOK_BITS: u32 = 0xffff_fff0;
pub(crate) const INK_BITS: u32 = 0x0f3f_fc00;
pub(crate) const BORDER_INK_BITS: u32 = 0x003c_0000;
pub(crate) const SHADOW_INK_BITS: u32 = 0x0f00_0000;
pub(crate) const SHADOW_SHAPE_BITS: u32 = 0xf000_0000;

/// How close to its target a channel is there: 1/20 point, or less than a step of an 8-bit color
pub(crate) const REST: [f32; 32] = [
    0.05, 0.05, 0.05, 0.05, 0.05, 0.05, 0.0004, 0.0002, 0.002, 0.05, 0.001, 0.001, 0.001, 0.002, 0.001, 0.001, 0.001,
    0.002, 0.001, 0.001, 0.001, 0.002, 0.02, 0.05, 0.001, 0.001, 0.001, 0.002, 0.05, 0.05, 0.05, 0.05,
];

defaults! {
    /// What a node remembers about its motion.
    #[derive(Clone, Copy, Debug)]
    pub struct Moving {
        /// Channels on their way, and channels a gesture holds
        pub busy: u32 = 0,
        pub held: u32 = 0,
        /// Channels whose target changed in this frame, in any of its passes, and in the one before
        pub changed: u32 = 0,
        pub(crate) before: u32 = 0,
        /// Its [`Run`], or [`NIL`] at rest
        pub run: u32 = NIL,
        /// Hover, press and focus, see `take_signals`
        pub lit: u32 = 0,
        /// Had a place on screen before
        pub placed: bool = false,
        /// It plays its `enter`, or came back while it left. Until that's over `enter_motion` holds.
        pub entering: bool = false,
        /// Its exit is over
        pub gone: bool = false,
        /// The last frame it was brought back in to play an exit
        pub ghost_in: u64 = 0,
    }
}

defaults! {
    /// What's only needed while a node moves. Colors are in the space of [`to_moving`] here, and so are their speeds.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Run {
        pub(crate) at: [f32; 32] = [0.0f32; 32],
        pub(crate) goal: [f32; 32] = [0.0f32; 32],
        // For curves: where and how fast each channel started, and how long ago
        pub(crate) from: [f32; 32] = [0.0f32; 32],
        pub(crate) push: [f32; 32] = [0.0f32; 32],
        pub(crate) clock: [f32; 32] = [0.0f32; 32],
        /// Channels that follow a curve, and those whose curve took over from another motion
        pub(crate) easing: u32 = 0,
        pub(crate) cut: u32 = 0,
        pub(crate) look_curve: Curve = Curve::DEFAULT,
        pub(crate) place_curve: Curve = Curve::DEFAULT,
        /// Seconds until it starts
        pub(crate) wait: f32 = 0.0,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct Curve {
        pub(crate) secs: f32 = 0.0,
        pub(crate) x1: f32 = 0.0,
        pub(crate) y1: f32 = 0.0,
        pub(crate) x2: f32 = 0.0,
        pub(crate) y2: f32 = 0.0,
    }
}

defaults! {
    /// The runs in use, and the last springs worked out: most of what moves in a frame moves alike.
    #[derive(Clone, Debug)]
    pub(crate) struct Runs {
        pub(crate) list: Vec<Run> = Vec::new(),
        pub(crate) free: Vec<u32> = Vec::new(),
        /// How many nodes moved in this frame
        pub(crate) moving: usize = 0,
        pub(crate) known: [KnownSpring; 2] = [KnownSpring::DEFAULT; 2],
        /// And the last point worked out on a curve
        pub(crate) curve: Curve = Curve::DEFAULT,
        pub(crate) curve_s: f32 = -1.0,
        pub(crate) curve_at: CurveAt = CurveAt::DEFAULT,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct KnownSpring {
        pub(crate) response: f32 = 0.0,
        pub(crate) bounce: f32 = 0.0,
        pub(crate) dt: f32 = -1.0,
        pub(crate) step: SpringStep = SpringStep::DEFAULT,
    }
}

/// The engine's part of [`Ui`].
#[derive(Clone, Debug)]
pub struct Motions {
    /// Counts the steps in time, so that a second pass doesn't move things again
    pub tick: u64,
    /// The last step whose passes weren't enough, see [`Ui::lay_again`]
    pub(crate) late: u64,
    /// The pass got as far as [`retire`], so its tree is what was on screen
    pub whole: bool,
    /// Free places in [`Ui::kept`]. Those have the id 0.
    pub free: Vec<u32>,
    /// How many exits play
    pub ghosts: usize,
    pub(crate) moved: u64,
    pub(crate) size: Vec2,
    pub(crate) scale: f32,
    pub(crate) runs: Runs,
    pub(crate) above: Vec<Above>,
    /// Nodes with [`Moving::lit`] set
    pub(crate) lit: Vec<u32>,
    pub(crate) places: Vec<u32>,
    pub(crate) drives: Vec<Drive>,
    pub(crate) numbers: Vec<Number>,
    pub(crate) by_key: IdMap<u32>,
}

impl Motions {
    pub fn new() -> Motions {
        Motions {
            tick: 0,
            late: 0xffff_ffff_ffff,
            whole: false,
            free: Vec::new(),
            ghosts: 0,
            moved: 0,
            size: Vec2::DEFAULT,
            scale: 0.0,
            runs: Runs::DEFAULT,
            above: Vec::new(),
            lit: Vec::new(),
            places: Vec::new(),
            drives: Vec::new(),
            numbers: Vec::new(),
            by_key: IdMap::default(),
        }
    }
}

impl Default for Motions {
    fn default() -> Self {
        Self::new()
    }
}

defaults! {
    /// What a node hands down to what's inside it.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Above {
        /// Where its content starts in the window
        pub(crate) origin: Vec2 = Vec2::DEFAULT,
        pub(crate) clip: Rect = Rect::DEFAULT,
        pub(crate) fg: Color = BLACK,
        /// The nodes whose motion holds, [`NIL`] for the theme's
        pub(crate) look_from: u32 = NIL,
        pub(crate) place_from: u32 = NIL,
        /// It's new itself, so what's inside doesn't play `enter`, unless it's `enter_nested`
        pub(crate) fresh: bool = true,
        pub(crate) snap: bool = false,
    }
}

/// What's the same for all nodes in a frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tempo {
    pub(crate) dt: f32,
    pub(crate) hidden: bool,
    pub(crate) reduced: bool,
    pub(crate) resized: bool,
    pub(crate) window: Rect,
    pub(crate) line: Color,
    /// The theme's motions
    pub(crate) look: Motion,
    pub(crate) place: Motion,
}

/// How a node that isn't at rest moves.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Manner {
    pub(crate) look: Motion,
    pub(crate) place: Motion,
    pub(crate) fg: Color,
    pub(crate) fresh: bool,
    pub(crate) snap: bool,
    /// Its targets are those of the last frame
    pub(crate) same: bool,
}

impl Ui {
    /// A place in [`Ui::kept`] for a new node.
    pub(crate) fn free_slot(&mut self) -> u32 {
        if let Some(k) = self.motions.free.pop() {
            return k;
        }
        self.kept.push(Kept::new(0, 0, 0));
        (self.kept.len() - 1) as u32
    }
}

impl Runs {
    pub(crate) fn borrow(&mut self) -> u32 {
        if let Some(r) = self.free.pop() {
            self.list[r as usize] = Run::DEFAULT;
            return r;
        }
        self.list.push(Run::DEFAULT);
        (self.list.len() - 1) as u32
    }

    pub(crate) fn give_back(&mut self, m: &mut Moving) {
        if m.run != NIL {
            self.free.push(m.run);
        }
        m.run = NIL;
    }

    pub(crate) fn spring(&mut self, slot: usize, response: f32, bounce: f32, dt: f32) -> SpringStep {
        let k = &self.known[slot];
        if k.response == response && k.bounce == bounce && k.dt == dt {
            return k.step;
        }
        let step = spring_step(response, bounce, dt);
        self.known[slot] = KnownSpring { response, bounce, dt, step };
        step
    }

    /// [`bezier_at`], but what started together shares the work.
    fn point_at(&mut self, c: Curve, s: f32) -> CurveAt {
        if s != self.curve_s || c != self.curve {
            self.curve = c;
            self.curve_s = s;
            self.curve_at = bezier_at(c.x1, c.y1, c.x2, c.y2, s);
        }
        self.curve_at
    }
}

/// Advances [`Kept::channels`] by [`Ui::dt`] and works out [`Kept::shown`] and [`Kept::visible`].
///
/// `shown` has everything but `scale` and `rotate`, which the painter applies to a node with all that's inside.
pub(crate) fn move_on(ui: &mut Ui) {
    let tempo = Tempo {
        // The second pass of a frame has no time left
        dt: if ui.motions.moved == ui.motions.tick && ui.motions.tick > 0 { 0.0 } else { ui.dt },
        hidden: ui.hidden,
        reduced: ui.reduced_motion,
        resized: ui.size != ui.motions.size || ui.scale != ui.motions.scale,
        window: rect(0.0, 0.0, ui.size.x, ui.size.y),
        line: ui.theme.line,
        look: or_motion(ui.theme.motion, SNAPPY),
        place: or_motion(ui.theme.layout_motion, SNAPPY),
    };
    ui.motions.moved = ui.motions.tick;
    ui.motions.size = ui.size;
    ui.motions.scale = ui.scale;
    take_signals(ui);
    take_drives(ui);
    walk(ui, &tempo);
    // What hangs on a node that's declared later went by where that was before. Now it's known, and no time passes.
    for _ in 0..MOST_WALKS {
        if !hangs_wrong(ui) {
            break;
        }
        walk(ui, &Tempo { dt: 0.0, ..tempo });
    }
    if ui.motions.runs.moving > 0 || ui.motions.ghosts > 0 {
        ui.awake = true;
        ui.unsettled = true;
    }
}

/// How many nodes may hang on each other, each on one declared after it
pub(crate) const MOST_WALKS: u32 = 4;

/// Something isn't next to its anchor.
fn hangs_wrong(ui: &Ui) -> bool {
    ui.texts.sides.iter().any(|s| {
        let Some(&k) = ui.index.get(&s.id) else { return false };
        let Some(node) = hanging_node(ui, k) else { return false };
        let Some(at) = hangs_at(ui, s.id, &node.style) else { return false };
        let to = &ui.kept[k as usize].channels.to;
        (at.x - to[0]).abs() > 0.01 || (at.y - to[1]).abs() > 0.01
    })
}

/// The node of this frame at place `k` of [`Ui::kept`], also when it plays its exit.
fn hanging_node(ui: &Ui, k: u32) -> Option<&Node> {
    match ui.kept[k as usize].node {
        NIL => ui.nodes.iter().find(|n| n.kept == k),
        n => Some(&ui.nodes[n as usize]),
    }
}

/// Every node a step further, parents first.
fn walk(ui: &mut Ui, tempo: &Tempo) {
    ui.motions.runs.moving = 0;
    ui.motions.above.clear();
    ui.motions.above.reserve(ui.nodes.len() + 1);
    // What node `n` hands down is at `n + 1`
    ui.motions.above.push(Above { clip: tempo.window, fg: ui.theme.text, ..Above::DEFAULT });
    for n in 0..ui.nodes.len() {
        let k = ui.nodes[n].kept as usize;
        if ui.kept[k].leaving {
            settle_ghost(&mut ui.nodes[n], &mut ui.kept[k]);
        }
        let node = &ui.nodes[n];
        // What belongs to the window moves in it, not with the node it's declared in
        let mut in_win = in_window(node.style.place);
        let mut target = if in_win && !ui.kept[k].leaving { ui.kept[k].laid } else { node.rect };
        // Neither does what hangs on another node, which goes along with the edge it's lined up with
        if !in_win
            && node.style.place.floats()
            && let Some(at) = hangs_at(ui, node.id, &node.style)
        {
            target = at;
            in_win = true;
        }
        let from = if node.parent == NIL { 0 } else { node.parent as usize + 1 };
        let mut out = ui.motions.above[from];
        if in_win {
            out.origin = Vec2::DEFAULT;
        }
        let down = move_node(&ui.nodes, n, &mut ui.kept[k], &mut ui.motions.runs, target, &out, tempo);
        ui.motions.above.push(down);
    }
}

/// Placed in the window, wherever it's declared.
pub(crate) fn in_window(p: Place) -> bool {
    matches!(p, Place::Center | Place::Window)
}

const LIT_HOVER: u32 = 1;
const LIT_PRESS: u32 = 2;
const LIT_FOCUS: u32 = 4;

/// Notes on each node which of its state looks apply. Few nodes have any, so this looks at those instead of asking
/// for every node.
fn take_signals(ui: &mut Ui) {
    for k in ui.motions.lit.drain(..) {
        ui.kept[k as usize].motion.lit = 0;
    }
    let mut light = |id: u64, bits: u32| {
        if let Some(&k) = ui.index.get(&id) {
            ui.kept[k as usize].motion.lit |= bits;
            ui.motions.lit.push(k);
        }
    };
    if ui.focus != 0 && ui.focus_shown {
        light(ui.focus, LIT_FOCUS);
    }
    for (&id, s) in &ui.input.signals {
        let bits = if s.hovered { LIT_HOVER } else { 0 } | if s.pressed { LIT_PRESS } else { 0 };
        if bits != 0 {
            light(id, bits);
        }
    }
}

/// `m`, or what it stands for: `fallback` for [`Motion::Default`], and [`Motion::None`] when it would take no time.
pub(crate) fn or_motion(m: Motion, fallback: Motion) -> Motion {
    match m {
        Motion::Default if is_default(fallback) => SNAPPY,
        Motion::Default => or_motion(fallback, SNAPPY),
        Motion::Spring { response: secs, .. } | Motion::Ease { secs, .. } if secs > 0.0 => m,
        _ => Motion::None,
    }
}

fn place_motion(s: &Style, theme: Motion) -> Motion {
    or_motion(if is_default(s.layout_motion) { s.motion } else { s.layout_motion }, theme)
}

#[inline]
pub(crate) fn is_default(m: Motion) -> bool {
    matches!(m, Motion::Default)
}

impl Look {
    /// Is anything set?
    pub(crate) fn says(&self) -> bool {
        self.bg.is_set()
            || self.fg.is_set()
            || self.border_color.is_set()
            || self.shadow.color.is_set()
            || is_set(self.border)
            || is_set(self.radius)
            || is_set(self.opacity)
            || is_set(self.scale)
            || is_set(self.rotate)
            || is_set(self.x)
            || is_set(self.y)
            || is_set(self.blur)
    }
}

/// One node: its targets, a step toward them, and its place in the window.
fn move_node(
    nodes: &[Node],
    n: usize,
    kept: &mut Kept,
    runs: &mut Runs,
    target: Rect,
    above: &Above,
    tempo: &Tempo,
) -> Above {
    let style = &nodes[n].style;
    let look_from = if is_default(style.motion) { above.look_from } else { n as u32 };
    let place_from =
        if is_default(style.layout_motion) && is_default(style.motion) { above.place_from } else { n as u32 };
    let snap = above.snap || kept.snap;
    let fresh = !kept.motion.placed;
    let same = kept.motion.lit == 0
        && !fresh
        && !kept.leaving
        && on_target(style, target, above.fg, tempo.line, &kept.channels.to);
    let m = &kept.motion;
    if !same || (m.busy | m.held | m.changed | m.before) != 0 || m.entering {
        let look = match look_from {
            NIL => tempo.look,
            from => or_motion(nodes[from as usize].style.motion, tempo.look),
        };
        let place = match place_from {
            NIL => tempo.place,
            from => place_motion(&nodes[from as usize].style, tempo.place),
        };
        let how = Manner { look, place, fg: above.fg, fresh: above.fresh, snap, same };
        steer(style, kept, runs, target, &how, tempo);
    }
    kept.snap = false;
    // An exit that's over isn't seen again, the next frame forgets it
    if kept.leaving && !kept.moving {
        kept.channels.now[8] = 0.0;
        kept.motion.gone = true;
    }
    let origin = above.origin;
    let now = &kept.channels.now;
    let shown =
        Rect { x: origin.x + now[0] + now[4], y: origin.y + now[1] + now[5], w: now[2].max(0.0), h: now[3].max(0.0) };
    let clip = if style.place.floats() { tempo.window } else { above.clip };
    kept.shown = shown;
    kept.visible = shown.intersect(clip);
    Above {
        origin: vec2(shown.x - kept.scroll.x, shown.y - kept.scroll.y),
        clip: if style.clip || style.scroll_x || style.scroll_y { kept.visible } else { clip },
        fg: color_at(&kept.channels.to, 14),
        look_from,
        place_from,
        fresh,
        snap,
    }
}

/// Whether the targets of a node without hover and the like are still `to`. The same as comparing [`channels_of`] with
/// it, but reading each value once from where it is: this runs for every node in every frame.
#[inline]
fn on_target(s: &Style, r: Rect, fg: Color, line: Color, to: &[f32; 32]) -> bool {
    if r.x != to[0] || r.y != to[1] || r.w != to[2] || r.h != to[3] {
        return false;
    }
    if s.x != to[4] || s.y != to[5] || s.scale != to[6] || s.rotate != to[7] || s.opacity != to[8] || s.blur != to[9] {
        return false;
    }
    let same = same_color(s.bg, to, 10)
        && same_color(s.fg.or_else(fg), to, 14)
        && same_color(s.border_color.or_else(line), to, 18)
        && s.border == to[22]
        && s.radius == to[23];
    if !same {
        return false;
    }
    if !s.shadow.color.is_set() {
        return to[27] == 0.0;
    }
    same_color(s.shadow.color, to, 24)
        && s.shadow.x == to[28]
        && s.shadow.y == to[29]
        && s.shadow.blur == to[30]
        && s.shadow.spread == to[31]
}

#[inline]
fn same_color(c: Color, v: &[f32; 32], at: usize) -> bool {
    c.r == v[at] && c.g == v[at + 1] && c.b == v[at + 2] && c.a == v[at + 3]
}

/// The node's look with what its state puts over it.
fn state_look(style: &Style, kept: &Kept) -> Look {
    let mut look = style.look();
    if kept.leaving {
        return look.under(style.exit);
    }
    let lit = kept.motion.lit;
    if (lit & LIT_FOCUS) != 0 {
        look = look.under(style.focus);
    }
    if (lit & LIT_HOVER) != 0 && !style.disabled {
        look = look.under(style.hover);
    }
    if (lit & LIT_PRESS) != 0 && !style.disabled {
        look = look.under(style.press);
    }
    look
}

/// The targets in the order of [`Channel`]. A color that isn't set comes from outside (`fg`) or the theme (`line`),
/// and a shadow that isn't there keeps its shape while it fades.
fn channels_of(l: &Look, r: Rect, fg: Color, line: Color, old: &[f32; 32]) -> [f32; 32] {
    let ink = l.fg.or_else(fg);
    let edge = l.border_color.or_else(line);
    let s = if l.shadow.color.is_set() {
        l.shadow
    } else {
        Shadow { color: CLEAR, x: old[28], y: old[29], blur: old[30], spread: old[31] }
    };
    #[rustfmt::skip]
    let channels = [
        r.x, r.y, r.w, r.h,
        l.x, l.y, l.scale, l.rotate, l.opacity, l.blur,
        l.bg.r, l.bg.g, l.bg.b, l.bg.a,
        ink.r, ink.g, ink.b, ink.a,
        edge.r, edge.g, edge.b, edge.a,
        l.border, l.radius,
        s.color.r, s.color.g, s.color.b, s.color.a, s.x, s.y, s.blur, s.spread,
    ];
    channels
}

/// The channels in which two sets of values differ.
#[inline]
fn differing(a: &[f32; 32], b: &[f32; 32]) -> u32 {
    let mut bits = 0;
    // Without a branch or an early way out, so that it's done for many at once
    for i in 0..32 {
        bits |= u32::from(a[i] != b[i]) << i;
    }
    bits
}

/// Where the colors are, each of 4 channels
const COLORS: [usize; 4] = [10, 14, 18, 24];

/// A color moves as a whole.
fn whole_colors(bits: u32) -> u32 {
    if (bits & INK_BITS) == 0 {
        return bits;
    }
    let mut all = bits;
    for at in COLORS {
        if any_of(bits, at, 15) {
            all |= 15 << at;
        }
    }
    all
}

/// Starts, turns, stops and advances what moves in a node.
#[inline(never)]
fn steer(style: &Style, kept: &mut Kept, runs: &mut Runs, target: Rect, how: &Manner, tempo: &Tempo) {
    let enters = !kept.motion.placed && (!how.fresh || style.enter_nested) && style.enter.says();
    if enters {
        kept.motion.entering = true;
    }
    // Later passes of a frame have no time
    if tempo.dt > 0.0 {
        kept.motion.before = std::mem::take(&mut kept.motion.changed);
    }
    let look = if kept.leaving {
        or_motion(style.exit_motion, how.look)
    } else if kept.motion.entering {
        or_motion(style.enter_motion, how.look)
    } else {
        how.look
    };
    let mut jump = still_bits(style, how, look, tempo);
    let changed = if !kept.motion.placed {
        arrive_new(style, kept, runs, target, enters, how.fg, tempo.line)
    } else if how.same {
        0
    } else {
        let want = channels_of(&state_look(style, kept), target, how.fg, tempo.line, &kept.channels.to);
        let changed = whole_colors(differing(&want, &kept.channels.to));
        // A target that's new in two frames in a row is animated by the app, or follows the pointer: go along with it,
        // a spring would only lag behind
        jump |= changed & kept.motion.before;
        jump |= unseen_bits(kept, &want);
        kept.channels.to = want;
        changed
    };
    if !enters {
        kept.motion.changed |= changed;
    }
    let held = kept.motion.held;
    let active = (kept.motion.busy | changed) & !held;
    let go = active & !jump;
    for i in bits_of(active & jump) {
        kept.channels.now[i] = kept.channels.to[i];
        kept.channels.speed[i] = 0.0;
    }
    if (go | held) == 0 {
        kept.motion.entering = false;
        kept.motion.busy = 0;
        kept.moving = false;
        runs.give_back(&mut kept.motion);
        return;
    }
    if kept.motion.run == NIL {
        kept.motion.run = runs.borrow();
    }
    let run = &mut runs.list[kept.motion.run as usize];
    if enters {
        run.wait = style.delay.max(0.0);
    } else if kept.leaving {
        run.wait = 0.0;
    }
    aim(run, &kept.channels, changed & !jump, active & jump, kept.motion.busy);
    let dt = (tempo.dt - run.wait).max(0.0);
    run.wait = (run.wait - tempo.dt).max(0.0);
    let left =
        advance(kept, runs, go & PLACE_BITS, how.place, 1, dt) | advance(kept, runs, go & LOOK_BITS, look, 0, dt);
    show(&mut kept.channels, &runs.list[kept.motion.run as usize], go, left);
    kept.motion.busy = left;
    if (left & LOOK_BITS) == 0 {
        kept.motion.entering = false;
    }
    kept.moving = left != 0;
    if left != 0 {
        runs.moving += 1;
    }
    if (left | held) == 0 {
        runs.give_back(&mut kept.motion);
    }
}

/// A node's first frame: it's in its place, or at its `enter` look on the way there. Gives the channels that move.
fn arrive_new(
    style: &Style,
    kept: &mut Kept,
    runs: &mut Runs,
    target: Rect,
    enters: bool,
    fg: Color,
    line: Color,
) -> u32 {
    let want = channels_of(&state_look(style, kept), target, fg, line, &kept.channels.to);
    kept.motion.placed = true;
    kept.channels.to = want;
    kept.channels.now = want;
    let mut changed = 0;
    if enters {
        let from = channels_of(&style.look().under(style.enter), Rect::DEFAULT, fg, line, &want);
        kept.channels.now[4..].copy_from_slice(&from[4..]);
        changed = whole_colors(differing(&from, &want) & LOOK_BITS);
    }
    hold_on(kept, runs);
    changed
}

/// Channels that jump to their targets.
fn still_bits(style: &Style, how: &Manner, look: Motion, tempo: &Tempo) -> u32 {
    if tempo.hidden {
        return 0xffff_ffff;
    }
    let mut jump = 0;
    if matches!(look, Motion::None) {
        jump |= LOOK_BITS;
    }
    if matches!(how.place, Motion::None) || tempo.resized {
        jump |= PLACE_BITS;
    }
    if how.snap || tempo.reduced {
        jump |= BODY_BITS;
    }
    // What's next to something else stays there
    if style.place.floats() && (style.anchor != 0 || !in_window(style.place)) {
        jump |= PLACE_BITS;
    }
    jump
}

/// Channels that jump because something that couldn't be seen until now doesn't change its shape or color while it
/// appears.
fn unseen_bits(kept: &Kept, want: &[f32; 32]) -> u32 {
    let now = &kept.channels.now;
    let mut jump = 0;
    if now[27] == 0.0 && (kept.motion.busy & SHADOW_INK_BITS) == 0 {
        jump |= SHADOW_SHAPE_BITS;
    }
    if now[22] == 0.0 && want[22] != 0.0 && !any_of(kept.motion.busy, 22, 1) {
        jump |= BORDER_INK_BITS;
    }
    jump
}

/// A node that's driven in its first frame is where the gesture says.
fn hold_on(kept: &mut Kept, runs: &mut Runs) {
    if kept.motion.held == 0 {
        return;
    }
    let run = &mut runs.list[kept.motion.run as usize];
    for i in bits_of(kept.motion.held) {
        kept.channels.now[i] = run.at[i];
        run.goal[i] = kept.channels.to[i];
    }
}

/// The places of the bits that are set, from the lowest.
#[inline]
fn bits_of(bits: u32) -> impl Iterator<Item = usize> {
    let mut left = bits;
    std::iter::from_fn(move || {
        if left == 0 {
            return None;
        }
        let i = left.trailing_zeros() as usize;
        left &= left - 1;
        Some(i)
    })
}

/// Whether any of the bits of `mask` is set in `bits` from `at` on.
#[inline]
fn any_of(bits: u32, at: usize, mask: u32) -> bool {
    ((bits >> at) & mask) != 0
}

fn color_at(v: &[f32; 32], at: usize) -> Color {
    Color { r: v[at], g: v[at + 1], b: v[at + 2], a: v[at + 3] }
}

/// Points the changed channels at their new targets. Where they are and how fast they move stays.
fn aim(run: &mut Run, c: &Channels, changed: u32, jumped: u32, busy: u32) {
    for i in bits_of(jumped & !INK_BITS) {
        run.goal[i] = c.to[i];
        run.at[i] = c.to[i];
    }
    for i in bits_of(changed & !INK_BITS) {
        if !any_of(busy, i, 1) {
            run.at[i] = c.now[i];
        }
        run.goal[i] = c.to[i];
    }
    for at in COLORS {
        if !any_of(changed, at, 15) {
            continue;
        }
        run.goal[at..at + 4].copy_from_slice(&to_moving(color_at(&c.to, at)));
        if !any_of(busy, at, 15) {
            run.at[at..at + 4].copy_from_slice(&to_moving(color_at(&c.now, at)));
        }
    }
    // A curve starts over for a new target, and at its flat beginning when something already moved
    run.cut = (run.cut & !changed) | (changed & busy);
    run.easing &= !(changed | jumped);
}

/// A step of `dt` for the channels in `bits`. Gives those that aren't there yet.
fn advance(kept: &mut Kept, runs: &mut Runs, bits: u32, motion: Motion, slot: usize, dt: f32) -> u32 {
    if bits == 0 {
        return 0;
    }
    let r = kept.motion.run as usize;
    let speed = &mut kept.channels.speed;
    match motion {
        Motion::Spring { response, bounce } => {
            let s = runs.spring(slot, response, bounce, dt);
            let run = &mut runs.list[r];
            run.easing &= !bits;
            advance_spring(run, speed, bits, s)
        }
        Motion::Ease { secs, x1, y1, x2, y2 } => {
            advance_curve(runs, r, speed, bits, Curve { secs, x1, y1, x2, y2 }, slot, dt)
        }
        _ => 0,
    }
}

fn advance_spring(run: &mut Run, speed: &mut [f32; 32], bits: u32, s: SpringStep) -> u32 {
    let mut left = bits;
    for i in bits_of(bits) {
        let before = run.at[i];
        let y = before - run.goal[i];
        let v = speed[i];
        let y2 = s.yy * y + s.yv * v;
        let v2 = s.vy * y + s.vv * v;
        run.at[i] = run.goal[i] + y2;
        speed[i] = v2;
        let there = y2.abs() < REST[i] && v2.abs() < REST[i] * s.omega;
        if there || !y2.is_finite() || s.stalls(before, run.at[i], v, v2) {
            left &= !(1 << i);
        }
    }
    // A color arrives as a whole
    whole_colors(left)
}

fn advance_curve(
    runs: &mut Runs,
    r: usize,
    speed: &mut [f32; 32],
    bits: u32,
    curve: Curve,
    slot: usize,
    dt: f32,
) -> u32 {
    start_curve(&mut runs.list[r], speed, bits, curve, slot);
    let mut left = bits;
    for i in bits_of(bits) {
        let bit = 1 << i;
        let run = &mut runs.list[r];
        run.clock[i] += dt;
        let s = run.clock[i] / curve.secs;
        if s >= 0.99999 {
            run.at[i] = run.goal[i];
            speed[i] = 0.0;
            left &= !bit;
            continue;
        }
        let point = runs.point_at(curve, s);
        let run = &mut runs.list[r];
        let e = ease_step(point, s, (run.cut & bit) != 0);
        let from = run.from[i];
        let push = run.push[i];
        let way = run.goal[i] - from;
        run.at[i] = from + way * e.at + push * curve.secs * e.rush;
        speed[i] = way * e.slope / curve.secs + push * e.rush_slope;
    }
    left
}

/// Channels that aren't on this curve yet begin it where they are.
fn start_curve(run: &mut Run, speed: &[f32; 32], bits: u32, curve: Curve, slot: usize) {
    let known = if slot == 0 { &mut run.look_curve } else { &mut run.place_curve };
    if *known != curve {
        *known = curve;
        run.cut |= bits & run.easing;
        run.easing &= !bits;
    }
    for i in bits_of(bits & !run.easing) {
        run.from[i] = run.at[i];
        run.push[i] = speed[i];
        run.clock[i] = 0.0;
        if speed[i] != 0.0 {
            run.cut |= 1 << i;
        }
    }
    run.easing |= bits;
}

/// Copies what moved to where the painter reads it. What's arrived is exactly on its target.
fn show(c: &mut Channels, run: &Run, moved: u32, left: u32) {
    for i in bits_of(moved & !left) {
        c.now[i] = c.to[i];
        c.speed[i] = 0.0;
    }
    for i in bits_of(left & !INK_BITS) {
        c.now[i] = run.at[i];
    }
    for at in COLORS {
        if !any_of(left, at, 15) {
            continue;
        }
        let moving = [run.at[at], run.at[at + 1], run.at[at + 2], run.at[at + 3]];
        let Color { r, g, b, a } = from_moving(moving, color_at(&c.to, at));
        c.now[at..at + 4].copy_from_slice(&[r, g, b, a]);
    }
}

impl Kept {
    /// How a node looks right now, for the painter. A bouncy spring can shoot past what makes sense, so that's cut off.
    pub fn look(&self) -> Look {
        let c = &self.channels.now;
        Look {
            bg: seen_color(c, 10),
            fg: seen_color(c, 14),
            border_color: seen_color(c, 18),
            border: c[22].max(0.0),
            radius: c[23].max(0.0),
            opacity: c[8].clamp(0.0, 1.0),
            scale: c[6].max(0.0),
            rotate: c[7],
            x: c[4],
            y: c[5],
            blur: c[9].max(0.0),
            shadow: Shadow { color: seen_color(c, 24), x: c[28], y: c[29], blur: c[30].max(0.0), spread: c[31] },
        }
    }
}

fn seen_color(v: &[f32; 32], at: usize) -> Color {
    Color {
        r: v[at].clamp(0.0, 1.0),
        g: v[at + 1].clamp(0.0, 1.0),
        b: v[at + 2].clamp(0.0, 1.0),
        a: v[at + 3].clamp(0.0, 1.0),
    }
}

#[cfg(test)]
mod tests;
