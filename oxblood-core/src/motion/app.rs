//! Motion by hand, for apps and widgets. All of it is about the open node, by key, and lives as long as it's asked
//! for in every frame.
//!
//! - [`Ui::animate`] and [`Ui::animate_color`]: a value that goes where you say
//! - [`Ui::drive`] and [`Ui::drive_node`]: a gesture has the value, a spring takes it when it lets go
//! - [`Ui::play`] and [`Ui::play_on`]: a sequence of steps, once
//! - [`Ui::cycle`], [`Ui::pulse`] and [`Ui::elapsed`]: endless
//! - [`Ui::snap`]: no motion for this frame

use crate::*;

/// What a gesture can move about a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    X,
    Y,
    W,
    H,
    MoveX,
    MoveY,
    Scale,
    Rotate,
    Opacity,
    Blur,
    Border,
    Radius,
}

/// How a value gets to the next step of a sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curved {
    /// Slow at both ends
    InOut,
    /// Starts slowly
    In,
    /// Ends slowly
    Out,
    Linear,
    /// Stays where it is, then jumps
    Hold,
}

/// One step of a sequence: `to` is reached after `secs`.
#[derive(Clone, Copy, Debug)]
pub struct Keyframe {
    pub to: f32,
    pub secs: f32,
    pub curve: Curved,
}

impl Grip {
    fn channel(self) -> Channel {
        match self {
            Grip::X => Channel::X,
            Grip::Y => Channel::Y,
            Grip::W => Channel::W,
            Grip::H => Channel::H,
            Grip::MoveX => Channel::MoveX,
            Grip::MoveY => Channel::MoveY,
            Grip::Scale => Channel::Scale,
            Grip::Rotate => Channel::Rotate,
            Grip::Opacity => Channel::Opacity,
            Grip::Blur => Channel::Blur,
            Grip::Border => Channel::Border,
            Grip::Radius => Channel::Radius,
        }
    }
}

impl Keyframe {
    pub fn new(to: f32, secs: f32) -> Self {
        Self { to, secs, curve: Curved::InOut }
    }
}

/// A value apps animate by key: a number, a color in the space of [`to_moving`], or a sequence.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Number {
    pub(crate) id: u64,
    /// The node it belongs to
    pub(crate) owner: u32,
    pub(crate) owner_id: u64,
    /// The pass it was last asked for in, and the step in time it was moved to
    pub(crate) seen: u64,
    pub(crate) tick: u64,
    pub(crate) at: [f32; 4],
    pub(crate) speed: [f32; 4],
    pub(crate) goal: [f32; 4],
    pub(crate) from: [f32; 4],
    pub(crate) push: [f32; 4],
    pub(crate) clock: f32,
    pub(crate) curve: Curve,
    pub(crate) easing: bool,
    pub(crate) cut: bool,
    pub(crate) busy: bool,
    /// The color it goes to, as it was given
    pub(crate) color: Color,
    /// [`Ui::play_on`]'s `run`
    pub(crate) run: u64,
    /// The pass a gesture had it in
    pub(crate) driven: u64,
    pub(crate) pull: Pull,
}

impl Number {
    pub(crate) fn new(id: u64, owner: u32, owner_id: u64, seen: u64, tick: u64, at: [f32; 4], goal: [f32; 4]) -> Self {
        Self {
            id,
            owner,
            owner_id,
            seen,
            tick,
            at,
            speed: [0.0f32; 4],
            goal,
            from: [0.0f32; 4],
            push: [0.0f32; 4],
            clock: 0.0,
            curve: Curve::DEFAULT,
            easing: false,
            cut: false,
            busy: false,
            color: CLEAR,
            run: 0,
            driven: 0,
            pull: Pull::DEFAULT,
        }
    }
}

defaults! {
    /// Works out the speed of something a gesture moves, from where it was at the last step in time.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Pull {
        pub(crate) base: f32 = 0.0,
        pub(crate) base_speed: f32 = 0.0,
        pub(crate) dt: f32 = 0.0,
        pub(crate) tick: u64 = 0,
    }
}

impl Pull {
    /// The speed at `value`, smoothed over about 30 ms: fingers and mice don't move evenly.
    fn speed_at(&mut self, value: f32, was: f32, was_speed: f32, tick: u64, dt: f32) -> f32 {
        if self.tick != tick {
            *self = Pull { base: was, base_speed: was_speed, dt, tick };
        }
        if self.dt <= 0.0 {
            return self.base_speed;
        }
        let keep = (-self.dt / 0.03).exp();
        self.base_speed * keep + (value - self.base) / self.dt * (1.0 - keep)
    }
}

/// A channel of a node a gesture has.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Drive {
    pub(crate) id: u64,
    pub(crate) kept: u32,
    pub(crate) channel: u32,
    pub(crate) seen: u64,
    pub(crate) value: f32,
    pub(crate) speed: f32,
    pub(crate) pull: Pull,
}

impl Ui {
    /// A number that goes to `to` by itself: `let open = ui.animate("open", if app.open { 1.0 } else { 0.0 }, Motion::Default)`.
    /// Starts at `to` when it's first asked for, see [`Ui::animate_from`]. Jumps with reduced motion.
    ///
    /// Ask for it in every frame. The same key twice with another target gives two separate numbers.
    pub fn animate(&mut self, key: &str, to: f32, motion: Motion) -> f32 {
        self.animate_from(key, to, to, motion)
    }

    /// Like [`Ui::animate`], but starts at `from` when it's first asked for.
    pub fn animate_from(&mut self, key: &str, from: f32, to: f32, motion: Motion) -> f32 {
        self.animate_to(key, from, to, motion, 0.001)
    }

    /// [`Ui::animate_from`] that ends when it's `rest` away, for numbers of which a thousandth can be seen.
    pub(crate) fn animate_to(&mut self, key: &str, from: f32, to: f32, motion: Motion, rest: f32) -> f32 {
        let goal = [to, 0.0, 0.0, 0.0];
        let i = self.number(self.number_id(0x21, key), [from, 0.0, 0.0, 0.0], goal, true);
        let how = if self.reduced_motion || self.hidden { Motion::None } else { self.motion_here(motion) };
        if self.motions.numbers[i].driven != self.frame {
            self.move_number(i, goal, how, rest);
        }
        self.motions.numbers[i].at[0]
    }

    /// Counts number `key` from somewhere else: where it is and where it goes are `by` more, and it moves on as before.
    pub(crate) fn shift_number(&mut self, key: &str, by: f32) {
        let Some(&i) = self.motions.by_key.get(&self.number_id(0x21, key)) else { return };
        let n = &mut self.motions.numbers[i as usize];
        n.at[0] += by;
        n.goal[0] += by;
        n.from[0] += by;
    }

    /// A color that goes to `to` by itself, the way [`Ui::animate`] does for numbers.
    pub fn animate_color(&mut self, key: &str, to: Color, motion: Motion) -> Color {
        let goal = to_moving(to);
        let i = self.number(self.number_id(0x22, key), goal, goal, true);
        let how = if self.hidden { Motion::None } else { self.motion_here(motion) };
        self.move_number(i, goal, how, 0.001);
        let n = &mut self.motions.numbers[i];
        n.color = to;
        if n.busy { from_moving(n.at, to) } else { to }
    }

    /// While a gesture has a number, say where it is in every frame: `if s.pressed { ui.drive("sheet", y) }`. Then ask for
    /// it as always, `ui.animate("sheet", rest, Motion::Default)`. That gives `value` now, and goes on from there with the gesture's speed
    /// once `drive` isn't called any more. Call it before `animate`.
    pub fn drive(&mut self, key: &str, value: f32) {
        self.drive_with(key, value, UNSET);
    }

    /// [`Ui::drive`] when you know the speed, in units per second.
    pub fn drive_with(&mut self, key: &str, value: f32, speed: f32) {
        let at = [value, 0.0, 0.0, 0.0];
        let i = self.number(self.number_id(0x21, key), at, at, false);
        let tick = self.motions.tick;
        let n = &mut self.motions.numbers[i];
        let measured = n.pull.speed_at(value, n.at[0], n.speed[0], tick, self.dt);
        let v = or_else(speed, measured);
        n.at[0] = value;
        n.speed[0] = v;
        n.driven = self.frame;
        n.tick = tick;
        n.easing = false;
        n.busy = true;
        self.keep_going(!is_set(speed) && v.abs() > 0.05);
    }

    /// While a gesture has the open node, say where it is in every frame: `if s.pressed { ui.drive_node(Grip::MoveX, s.drag_total.x) }`.
    /// Once you don't, it springs from there to where style and layout want it, with the gesture's speed.
    pub fn drive_node(&mut self, what: Grip, value: f32) {
        self.drive_node_with(what, value, UNSET);
    }

    /// [`Ui::drive_node`] when you know the speed, in units per second.
    pub fn drive_node_with(&mut self, what: Grip, value: f32, speed: f32) {
        let k = self.nodes[self.here() as usize].kept;
        let kept = &self.kept[k as usize];
        let id = kept.id;
        let channel = what.channel() as u32;
        let drives = &mut self.motions.drives;
        let i = drives.iter().rposition(|d| d.id == id && d.channel == channel).unwrap_or_else(|| {
            let c = &kept.channels;
            drives.push(Drive {
                id,
                kept: k,
                channel,
                seen: 0,
                value: if kept.motion.placed { c.now[channel as usize] } else { value },
                speed: c.speed[channel as usize],
                pull: Pull::DEFAULT,
            });
            drives.len() - 1
        });
        let d = &mut drives[i];
        let measured = d.pull.speed_at(value, d.value, d.speed, self.motions.tick, self.dt);
        let v = or_else(speed, measured);
        d.speed = v;
        d.value = value;
        d.seen = self.frame;
        self.keep_going(!is_set(speed) && v.abs() > 0.05);
    }

    /// Position and size of the open node and everything inside jump in this frame. For what follows the pointer or
    /// typing. A target that changes in every frame is followed without this.
    pub fn snap(&mut self) {
        let k = self.nodes[self.here() as usize].kept;
        self.kept[k as usize].snap = true;
    }
}

/// Frames a second for endless animations that nobody is likely to watch closely
pub const EASY_RATE: f32 = 30.0;

impl Ui {
    /// Seconds since the open node appeared. Asking for it brings every frame the screen can show for as long as you do, so
    /// don't when nothing endless is seen. With a `rate` it's about so many a second, which saves power for what changes
    /// slowly but looks jerky when something moves. While somebody uses another window, or nobody used this one for
    /// [`Ui::easy_after`] seconds, [`EASY_RATE`] is enough, and while it's hidden none come.
    pub fn elapsed(&mut self, rate: f32) -> f64 {
        // Not `unsettled`: nothing that ends is on its way
        let easy = !self.active || self.now - self.used_at >= self.easy_after;
        let rate = if easy && (rate <= 0.0 || rate > EASY_RATE) { EASY_RATE } else { rate };
        if !self.hidden {
            if rate > 0.0 {
                self.wake_in(1.0 / f64::from(rate));
            } else {
                self.awake = true;
            }
        }
        self.now - self.kept[self.nodes[self.here() as usize].kept as usize].since
    }

    /// 0 to 1, over and over, every `secs`: `.rotate(ui.cycle(1.0, 0.0))` for a spinner. `rate` is as for [`Ui::elapsed`].
    pub fn cycle(&mut self, secs: f32, rate: f32) -> f32 {
        if secs <= 0.0 || secs.is_nan() {
            return 0.0;
        }
        let t = self.elapsed(rate) / f64::from(secs);
        (t - t.floor()) as f32
    }

    /// 0 to 1 and back, softly, every `secs`.
    pub fn pulse(&mut self, secs: f32, rate: f32) -> f32 {
        0.5 - 0.5 * (self.cycle(secs, rate) * std::f32::consts::TAU).cos()
    }
}

/// Lets things enter one after the other: `.delay(stagger(i))`. Not longer than 0.3 seconds, nobody waits for a list.
pub fn stagger(i: usize) -> f32 {
    stagger_by(i, 0.03)
}

/// [`stagger`] with another time between two of them.
pub fn stagger_by(i: usize, secs: f32) -> f32 {
    (i as f32 * secs).min(0.3)
}

impl Ui {
    /// Plays `steps` once from when it's first asked for, then stays at the last one.
    pub fn play(&mut self, key: &str, from: f32, steps: &[Keyframe]) -> f32 {
        self.play_from(self.number_id(0x23, key), 1, true, from, steps)
    }

    /// Plays `steps` each time `run` changes, and stays at the last one in between: `ui.play_on("shake", app.errors, 0.0, &SHAKE)`.
    /// Doesn't play when it's first asked for.
    pub fn play_on(&mut self, key: &str, run: u64, from: f32, steps: &[Keyframe]) -> f32 {
        self.play_from(self.number_id(0x24, key), run, false, from, steps)
    }

    fn play_from(&mut self, id: u64, run: u64, at_once: bool, from: f32, steps: &[Keyframe]) -> f32 {
        let total = steps_secs(steps);
        let known = self.motions.by_key.contains_key(&id);
        let i = self.number(id, [0.0; 4], [0.0; 4], false);
        let tick = self.motions.tick;
        let n = &mut self.motions.numbers[i];
        let mut clock = n.clock;
        if !known {
            clock = if at_once { 0.0 } else { total };
        } else if n.run != run {
            clock = 0.0;
        } else if n.tick != tick {
            clock = (clock + self.dt).min(total);
        }
        if self.reduced_motion || self.hidden {
            clock = total;
        }
        n.clock = clock;
        n.run = run;
        n.tick = tick;
        self.keep_going(clock < total);
        steps_at(from, steps, clock)
    }
}

fn steps_secs(steps: &[Keyframe]) -> f32 {
    steps.iter().fold(0.0, |total, s| total + s.secs.max(0.0))
}

/// The value of a sequence `t` seconds after it started at `from`. Repeat one with `steps_at(0.0, &STEPS, ui.cycle(2.0, 0.0) * 2.0)`.
pub fn steps_at(from: f32, steps: &[Keyframe], t: f32) -> f32 {
    let mut at = from;
    let mut left = t;
    for s in steps {
        if left < s.secs {
            let part = left.max(0.0) / s.secs;
            return at + (s.to - at) * curved(s.curve, part);
        }
        left -= s.secs.max(0.0);
        at = s.to;
    }
    at
}

fn curved(c: Curved, t: f32) -> f32 {
    match c {
        Curved::Linear => t,
        Curved::In => t * t * t,
        Curved::Out => 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t),
        Curved::InOut if t < 0.5 => 4.0 * t * t * t,
        Curved::InOut => 1.0 - 4.0 * (1.0 - t) * (1.0 - t) * (1.0 - t),
        Curved::Hold => 0.0,
    }
}

impl Ui {
    /// Another frame is needed because something isn't there yet.
    fn keep_going(&mut self, moves: bool) {
        if moves && !self.hidden {
            self.awake = true;
            self.unsettled = true;
        }
    }

    fn number_id(&self, kind: u64, key: &str) -> u64 {
        id_of(id_nth(self.id() ^ self.scope, kind, 0), key.as_bytes())
    }

    /// The motion that [`Motion::Default`] means inside the open node.
    fn motion_here(&self, motion: Motion) -> Motion {
        let theme = or_motion(self.theme.motion, SNAPPY);
        if !is_default(motion) {
            return or_motion(motion, theme);
        }
        let mut around = self.open.iter().rev().map(|&n| self.nodes[n as usize].style.motion);
        around.find(|&m| !is_default(m)).map_or(theme, |m| or_motion(m, theme))
    }

    /// The place of number `id`, made with `from` when it's new. `apart` keeps two with the same key and different targets apart.
    fn number(&mut self, mut id: u64, from: [f32; 4], goal: [f32; 4], apart: bool) -> usize {
        while let Some(&i) = self.motions.by_key.get(&id) {
            let n = &mut self.motions.numbers[i as usize];
            // Asked for with another target in the same pass: two things have the same key
            if apart && n.clashes(self.frame, goal) {
                id = id_nth(id, 0x5a, 0);
                continue;
            }
            n.seen = self.frame;
            return i as usize;
        }
        let owner = self.nodes[self.here() as usize].kept;
        let owner_id = self.kept[owner as usize].id;
        let i = self.motions.numbers.len();
        self.motions.numbers.push(Number::new(id, owner, owner_id, self.frame, self.motions.tick, from, from));
        self.motions.by_key.insert(id, i as u32);
        i
    }

    /// Points a number at `goal` and moves it once per step in time.
    fn move_number(&mut self, i: usize, goal: [f32; 4], how: Motion, rest: f32) {
        let n = &mut self.motions.numbers[i];
        let dt = if n.tick == self.motions.tick { 0.0 } else { self.dt };
        n.tick = self.motions.tick;
        let spring = match how {
            Motion::Spring { response, bounce } => self.motions.runs.spring(0, response, bounce, dt),
            _ => SpringStep::DEFAULT,
        };
        n.step(goal, how, spring, dt, rest);
        let busy = n.busy;
        self.keep_going(busy);
    }
}

impl Number {
    fn clashes(&self, frame: u64, goal: [f32; 4]) -> bool {
        self.seen == frame && self.driven != frame && self.goal != goal
    }

    fn step(&mut self, goal: [f32; 4], how: Motion, spring: SpringStep, dt: f32, rest: f32) {
        if goal != self.goal {
            self.cut = self.busy;
            self.easing = false;
            self.busy = true;
            self.goal = goal;
        }
        if !self.busy {
            return;
        }
        match how {
            Motion::Spring { .. } => {
                self.easing = false;
                // In proportion, so 0 to 1 and 0 to 1000 both end when nobody can tell
                let mut there = true;
                for (c, &goal) in goal.iter().enumerate() {
                    let y = self.at[c] - goal;
                    let y2 = spring.yy * y + spring.yv * self.speed[c];
                    let v2 = spring.vy * y + spring.vv * self.speed[c];
                    let stalls = spring.stalls(self.at[c], goal + y2, self.speed[c], v2);
                    self.at[c] = goal + y2;
                    self.speed[c] = v2;
                    let close = rest * goal.abs().clamp(1.0, 50.0);
                    if y2.is_finite() && !stalls && (y2.abs() >= close || v2.abs() >= close * spring.omega) {
                        there = false;
                    }
                }
                if there {
                    self.arrive();
                }
            }
            Motion::Ease { secs, x1, y1, x2, y2 } => {
                let curve = Curve { secs, x1, y1, x2, y2 };
                if !self.easing || self.curve != curve {
                    self.cut = self.cut || self.easing || self.speed[0] != 0.0;
                    self.easing = true;
                    self.curve = curve;
                    self.from = self.at;
                    self.push = self.speed;
                    self.clock = 0.0;
                }
                self.clock += dt;
                let s = self.clock / secs;
                if s >= 0.99999 {
                    self.arrive();
                    return;
                }
                let e = ease_step(bezier_at(x1, y1, x2, y2, s), s, self.cut);
                for (c, &goal) in goal.iter().enumerate() {
                    let way = goal - self.from[c];
                    self.at[c] = self.from[c] + way * e.at + self.push[c] * secs * e.rush;
                    self.speed[c] = way * e.slope / secs + self.push[c] * e.rush_slope;
                }
            }
            _ => self.arrive(),
        }
    }

    fn arrive(&mut self) {
        self.at = self.goal;
        self.speed = [0.0; 4];
        self.busy = false;
        self.easing = false;
    }
}

/// Drops numbers nobody asked for, except those of a node that plays its exit: it may come back.
pub(crate) fn forget_numbers(ui: &mut Ui) {
    let Motions { numbers, by_key, .. } = &mut ui.motions;
    for i in (0..numbers.len()).rev() {
        let n = &numbers[i];
        let owner = &ui.kept[n.owner as usize];
        let stays = owner.id == n.owner_id && owner.motion.ghost_in == ui.frame;
        if n.seen == ui.frame || stays {
            continue;
        }
        by_key.remove(&n.id);
        numbers.swap_remove(i);
        if let Some(moved) = numbers.get(i) {
            by_key.insert(moved.id, i as u32);
        }
    }
}

/// Puts driven channels where the gesture has them, and lets go of those it doesn't have any more.
pub(crate) fn take_drives(ui: &mut Ui) {
    let Motions { drives, runs, .. } = &mut ui.motions;
    for i in (0..drives.len()).rev() {
        let d = &drives[i];
        let c = d.channel as usize;
        let bit = 1 << c;
        let kept = &mut ui.kept[d.kept as usize];
        let here = kept.id == d.id;
        if here && d.seen == ui.frame {
            if kept.motion.run == NIL {
                kept.motion.run = runs.borrow();
            }
            let run = &mut runs.list[kept.motion.run as usize];
            run.at[c] = d.value;
            run.goal[c] = kept.channels.to[c];
            kept.channels.now[c] = d.value;
            kept.channels.speed[c] = d.speed;
            kept.motion.held |= bit;
            kept.motion.busy &= !bit;
            continue;
        }
        if here {
            kept.motion.held &= !bit;
            kept.motion.busy |= bit;
            // Its target may have changed since, and a curve it was on before is over
            let run = &mut runs.list[kept.motion.run as usize];
            run.goal[c] = kept.channels.to[c];
            run.easing &= !bit;
        }
        drives.swap_remove(i);
    }
}

#[cfg(test)]
mod tests;
