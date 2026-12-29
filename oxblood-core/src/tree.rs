//! The two halves of the tree: what the app declared this frame ([`Node`]), and what outlives a frame ([`Kept`]).

use std::any::Any;

use crate::*;

/// No node, in links between nodes.
pub const NIL: u32 = 0xffff_ffff;

/// One node of this frame. In declaration order, so a parent comes before what's inside it.
#[derive(Clone, Debug)]
pub struct Node {
    pub id: u64,
    pub parent: u32,
    pub first: u32,
    pub last: u32,
    pub next: u32,
    /// Index in [`Ui::kept`]
    pub kept: u32,
    pub style: Style,
    /// Range in [`Ui::text_pool`], empty when this isn't text
    pub text_from: u32,
    pub text_to: u32,
    /// Range in [`Ui::spans`] when parts of the text have their own style
    pub spans_from: u32,
    pub spans_to: u32,
    /// What a [`Painter`] recorded for it, a range in [`Ui::marks`]
    pub marks_from: u32,
    pub marks_to: u32,
    /// What input it wants, set by `ui.clicked()` and the like, see `ASK_PRESS`
    pub asks: u32,
    /// Relative to the parent, before scrolling
    pub rect: Rect,
    /// The size of what's inside, for scrolling
    pub content: Vec2,
    /// Index in [`Ui::lines`] of its text
    pub para: u32,
}

impl Node {
    pub fn new(id: u64, parent: u32, kept: u32, style: Style) -> Self {
        Self {
            id,
            parent,
            first: NIL,
            last: NIL,
            next: NIL,
            kept,
            style,
            text_from: 0,
            text_to: 0,
            spans_from: 0,
            spans_to: 0,
            marks_from: 0,
            marks_to: 0,
            asks: 0,
            rect: Rect::DEFAULT,
            content: Vec2::DEFAULT,
            para: NIL,
        }
    }
}

/// The animated values of a node, by index in [`Channels`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Channel {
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
    BgR,
    BgG,
    BgB,
    BgA,
    FgR,
    FgG,
    FgB,
    FgA,
    BorderR,
    BorderG,
    BorderB,
    BorderA,
    Border,
    Radius,
    ShadowR,
    ShadowG,
    ShadowB,
    ShadowA,
    ShadowX,
    ShadowY,
    ShadowBlur,
    ShadowSpread,
}

pub const CHANNELS: usize = 32;

defaults! {
    /// Where every animated value is, how fast it moves and where it's going.
    #[derive(Clone, Copy, Debug)]
    pub struct Channels {
        pub now: [f32; 32] = [0.0f32; 32],
        pub speed: [f32; 32] = [0.0f32; 32],
        pub to: [f32; 32] = [0.0f32; 32],
    }
}

/// What outlives a frame about a node.
#[derive(Debug)]
pub struct Kept {
    pub id: u64,
    /// The frames it was first and last declared in
    pub born: u64,
    pub seen: u64,
    /// Its index in this frame's nodes, or [`NIL`] while it plays its `exit`
    pub node: u32,
    /// How many more without a key, or with the same one, came after it in this pass, see `next_unnamed` and `keep`
    pub(crate) twins: u32,
    pub channels: Channels,
    /// Where layout put it in the window, before any motion. For [`Ui::laid`] and [`Ui::rect_of`].
    pub laid: Rect,
    /// The app read `laid`, so when it changes the app declares again
    pub laid_read: bool,
    /// Some of its text didn't fit
    pub cut: bool,
    /// Any channel still moves
    pub moving: bool,
    /// Where it was painted last, in the window. For hit testing and anchors.
    pub shown: Rect,
    /// The part of it that wasn't cut off
    pub visible: Rect,
    pub scroll: Vec2,
    pub scroll_to: Vec2,
    pub scroll_max: Vec2,
    /// What a canvas was last drawn for, see [`Ui::canvas`]
    pub drawn: Drawn,
    /// For a group, which node in it had the focus last
    pub last_focus: u64,
    /// Set it, or call [`Ui::snap`], and for one frame position and size jump, here and in everything inside.
    /// For what follows the pointer or typing.
    pub snap: bool,
    /// Plays its `exit`: the node isn't declared any more, and what's in `Ui.nodes` is a copy from the last time
    pub leaving: bool,
    /// When it was first declared, as in [`Ui::now`]
    pub since: f64,
    pub motion: Moving,
    /// What [`Ui::state`] keeps here
    pub(crate) state: Option<Box<dyn Any>>,
}

impl Kept {
    pub fn new(id: u64, born: u64, seen: u64) -> Self {
        Self {
            id,
            born,
            seen,
            node: NIL,
            twins: 0,
            channels: Channels::DEFAULT,
            laid: Rect::DEFAULT,
            laid_read: false,
            cut: false,
            moving: false,
            shown: Rect::DEFAULT,
            visible: Rect::DEFAULT,
            scroll: Vec2::DEFAULT,
            scroll_to: Vec2::DEFAULT,
            scroll_max: Vec2::DEFAULT,
            drawn: Drawn::DEFAULT,
            last_focus: 0,
            snap: false,
            leaving: false,
            since: 0.0,
            motion: Moving::DEFAULT,
            state: None,
        }
    }
}

defaults! {
    /// When and for what a canvas was drawn. Only passes that got to layout count, as only those become `Ui.old_marks`.
    #[derive(Clone, Copy, Debug)]
    pub struct Drawn {
        /// In points, from the last layout
        pub size: Vec2 = Vec2::DEFAULT,
        pub keep: u64 = 0,
        pub frame: u64 = 0,
        /// Its range in that frame's [`Ui::marks`]
        pub from: u32 = 0,
        pub to: u32 = 0,
    }
}

defaults! {
    /// Scrolling for a node to use as it likes: paging, zooming, pulling to refresh. See [`Ui::wheel`].
    #[derive(Clone, Copy, Debug)]
    pub struct Wheel {
        /// In points since the last frame, positive is down or right
        pub delta: Vec2 = Vec2::DEFAULT,
        /// `Phase::Notch` for a wheel that turns in steps
        pub phase: Phase = Phase::Ended,
        /// The gesture began in this frame. It stays with this node until it ends, whatever is under the pointer.
        pub began: bool = false,
        /// It's over: the fingers are gone and nothing runs out any more, or the wheel rests. Comes once, maybe together with
        /// the last `delta`, and half a second after it for wheels and on Windows.
        pub ended: bool = false,
    }
}

options! {
    /// Which ways of the wheel [`Ui::wheel`] is about, all when none is set.
    #[derive(Clone, Copy, Debug)]
    pub struct WheelWays {
        pub left: bool = false,
        pub up: bool = false,
        pub right: bool = false,
        pub down: bool = false,
        /// The other ways too, when nothing around it could use them
        pub spare: bool = false,
    }
}

options! {
    /// A part of a text with its own style, see [`Ui::rich`]. What isn't set is that of the text.
    #[derive(Clone, Debug)]
    pub struct Span {
        /// Range in [`Ui::text_pool`]
        pub from: u32 = 0,
        pub to: u32 = 0,
        pub fg: Color = NO_COLOR,
        pub bg: Color = NO_COLOR,
        pub size: f32 = UNSET,
        pub weight: Weight = Weight::Theme,
        pub italic: bool = false,
        pub underline: bool = false,
        pub strike: bool = false,
        pub font: Str = Str::EMPTY,
        pub features: Str = Str::EMPTY,
        /// Not 0 when it can be pressed, a link. See [`Ui::clicked_span`].
        pub link: u32 = 0,
    }
}

defaults! {
    /// What happened to a node since the last frame.
    #[derive(Clone, Copy, Debug)]
    pub struct Signals {
        /// Pressed and released on it, or Enter or Space with the focus
        pub clicked: bool = false,
        pub double_clicked: bool = false,
        pub right_clicked: bool = false,
        pub hovered: bool = false,
        /// Held down, also while the pointer is outside
        pub pressed: bool = false,
        pub focused: bool = false,
        /// How far the pointer moved while holding it, since the last frame and in total
        pub drag: Vec2 = Vec2::DEFAULT,
        pub drag_total: Vec2 = Vec2::DEFAULT,
        pub drag_started: bool = false,
        pub drag_ended: bool = false,
        /// Where the pointer is, from the node's top left
        pub at: Vec2 = Vec2::DEFAULT,
        /// The button went down just now, for the `clicks`th time in a row
        pub press_started: bool = false,
        pub clicks: u32 = 0,
        /// For popovers: pressed somewhere else, or Escape
        pub outside: bool = false,
        pub escaped: bool = false,
        /// Scrolling that no area inside could use when it began, see [`Ui::wheel`]
        pub wheel: Wheel = Wheel::DEFAULT,
        /// Change in size by a pinch since the last frame, 1 for none
        pub pinch: f32 = 1.0,
        pub submitted: bool = false,
        pub changed: bool = false,
    }
}

/// The parts of an id: FNV-1a over the parent's id and the key.
pub fn id_of(parent: u64, key: &[u8]) -> u64 {
    let mut h = parent ^ 0xcbf2_9ce4_8422_2325;
    for b in key {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    // 0 stands for no node
    h.max(1)
}

/// The id of the `n`th thing of a kind in `parent`.
pub fn id_nth(parent: u64, kind: u64, n: u64) -> u64 {
    let mut h = (parent ^ kind.wrapping_mul(0x9e37_79b9_7f4a_7c15)).wrapping_add(n).wrapping_add(1);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

#[cfg(test)]
mod edge_tests;
