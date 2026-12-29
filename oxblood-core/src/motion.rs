//! Moves every animated value toward where layout and style want it. Exits are in `motion_exit.blood`, what apps
//! call in `motion_app.blood` and the arithmetic in `motion_math.blood`.
//!
//! Everything happens in one walk in declaration order, so a parent is done before what's inside it. A node that's
//! where it should be costs a comparison and its place in the window. One that moves borrows a [`Run`].

mod app;
mod exit;
mod math;

use crate::*;

pub use app::*;
pub use exit::*;
pub use math::*;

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
    pub(crate) late: usize,
    /// The pass got as far as [`retire`], so its tree is what was on screen
    pub whole: bool,
    /// Free places in [`Ui::kept`]. Those have the id 0.
    pub free: Vec<u32>,
    /// How many exits play
    pub ghosts: usize,
    pub(crate) moved: usize,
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
        todo!()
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
        todo!()
    }
}

impl Runs {
    pub(crate) fn borrow(&mut self) -> u32 {
        todo!()
    }

    pub(crate) fn give_back(&mut self, m: &mut Moving) {
        todo!()
    }

    pub(crate) fn spring(&mut self, slot: usize, response: f32, bounce: f32, dt: f32) -> SpringStep {
        todo!()
    }
}

/// Advances [`Kept::channels`] by [`Ui::dt`] and works out [`Kept::shown`] and [`Kept::visible`].
///
/// `shown` has everything but `scale` and `rotate`, which the painter applies to a node with all that's inside.
pub(crate) fn move_on(ui: &mut Ui) {
    todo!()
}

/// How many nodes may hang on each other, each on one declared after it
pub(crate) const MOST_WALKS: u32 = 4;

/// Placed in the window, wherever it's declared.
pub(crate) fn in_window(p: Place) -> bool {
    todo!()
}

pub(crate) const LIT_HOVER: u32 = 1;

pub(crate) const LIT_PRESS: u32 = 2;

pub(crate) const LIT_FOCUS: u32 = 4;

/// `m`, or what it stands for: `fallback` for `.Default`, and `.None` when it would take no time.
pub(crate) fn or_motion(m: Motion, fallback: Motion) -> Motion {
    todo!()
}

#[inline]
pub(crate) fn is_default(m: Motion) -> bool {
    todo!()
}

impl Look {
    /// Is anything set?
    pub(crate) fn says(self) -> bool {
        todo!()
    }
}

impl Kept {
    /// How a node looks right now, for the painter. A bouncy spring can shoot past what makes sense, so that's cut off.
    pub fn look(&self) -> Look {
        todo!()
    }
}
