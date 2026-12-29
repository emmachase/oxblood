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
    pub(crate) run: usize,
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
    /// A number that goes to `to` by itself: `let open = ui.animate("open", if app.open { 1.0 } else { 0.0 })`.
    /// Starts at `to` when it's first asked for, see [`Ui::animate_from`]. Jumps with reduced motion.
    ///
    /// Ask for it in every frame. The same key twice with another target gives two separate numbers.
    pub fn animate(&mut self, key: &str, to: f32, motion: Motion) -> f32 {
        todo!()
    }

    /// Like [`Ui::animate`], but starts at `from` when it's first asked for.
    pub fn animate_from(&mut self, key: &str, from: f32, to: f32, motion: Motion) -> f32 {
        todo!()
    }

    /// [`Ui::animate_from`] that ends when it's `rest` away, for numbers of which a thousandth can be seen.
    pub(crate) fn animate_to(&mut self, key: &str, from: f32, to: f32, motion: Motion, rest: f32) -> f32 {
        todo!()
    }

    /// Counts number `key` from somewhere else: where it is and where it goes are `by` more, and it moves on as before.
    pub(crate) fn shift_number(&mut self, key: &str, by: f32) {
        todo!()
    }

    /// A color that goes to `to` by itself, the way [`Ui::animate`] does for numbers.
    pub fn animate_color(&mut self, key: &str, to: Color, motion: Motion) -> Color {
        todo!()
    }

    /// While a gesture has a number, say where it is in every frame: `if s.pressed { ui.drive("sheet", y) }`. Then ask for
    /// it as always, `ui.animate("sheet", rest)`. That gives `value` now, and goes on from there with the gesture's speed
    /// once `drive` isn't called any more. Call it before `animate`.
    pub fn drive(&mut self, key: &str, value: f32) {
        todo!()
    }

    /// [`Ui::drive`] when you know the speed, in units per second.
    pub fn drive_with(&mut self, key: &str, value: f32, speed: f32) {
        todo!()
    }

    /// While a gesture has the open node, say where it is in every frame: `if s.pressed { ui.drive_node(.MoveX, s.drag_total.x) }`.
    /// Once you don't, it springs from there to where style and layout want it, with the gesture's speed.
    pub fn drive_node(&mut self, what: Grip, value: f32) {
        todo!()
    }

    /// [`Ui::drive_node`] when you know the speed, in units per second.
    pub fn drive_node_with(&mut self, what: Grip, value: f32, speed: f32) {
        todo!()
    }

    /// Position and size of the open node and everything inside jump in this frame. For what follows the pointer or
    /// typing. A target that changes in every frame is followed without this.
    pub fn snap(&mut self) {
        todo!()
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
        todo!()
    }

    /// 0 to 1, over and over, every `secs`: `rotate: ui.cycle(1.0)` for a spinner. `rate` is as for [`Ui::elapsed`].
    pub fn cycle(&mut self, secs: f32, rate: f32) -> f32 {
        todo!()
    }

    /// 0 to 1 and back, softly, every `secs`.
    pub fn pulse(&mut self, secs: f32, rate: f32) -> f32 {
        todo!()
    }
}

/// Lets things enter one after the other: `delay: stagger(i)`. Not longer than 0.3 seconds, nobody waits for a list.
pub fn stagger(i: usize) -> f32 {
    todo!()
}

/// [`stagger`] with another time between two of them.
pub fn stagger_by(i: usize, secs: f32) -> f32 {
    todo!()
}

impl Ui {
    /// Plays `steps` once from when it's first asked for, then stays at the last one.
    pub fn play(&mut self, key: &str, from: f32, steps: &[Keyframe]) -> f32 {
        todo!()
    }

    /// Plays `steps` each time `run` changes, and stays at the last one in between: `ui.play_on("shake", app.errors, 0.0, SHAKE)`.
    /// Doesn't play when it's first asked for.
    pub fn play_on(&mut self, key: &str, run: usize, from: f32, steps: &[Keyframe]) -> f32 {
        todo!()
    }
}

/// The value of a sequence `t` seconds after it started at `from`. Repeat one with `steps_at(0.0, STEPS, ui.cycle(2.0) * 2.0)`.
pub fn steps_at(from: f32, steps: &[Keyframe], t: f32) -> f32 {
    todo!()
}

/// Drops numbers nobody asked for, except those of a node that plays its exit: it may come back.
pub(crate) fn forget_numbers(ui: &mut Ui) {
    todo!()
}

/// Puts driven channels where the gesture has them, and lets go of those it doesn't have any more.
pub(crate) fn take_drives(ui: &mut Ui) {
    todo!()
}
