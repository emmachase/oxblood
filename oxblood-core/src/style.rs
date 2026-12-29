//! How a node is laid out, looks and moves. One flat struct, so any element takes any of it:
//! `ui.row(style().gap(8.0).pad(12.0).bg(t.panel).radius(8.0).hover(look().bg(t.panel_hot)), |ui| ..)`

use crate::*;

/// A width or height.
#[derive(Clone, Copy, Debug)]
pub enum Len {
    /// As big as what's inside
    Fit,
    /// A share of the space that's left, the same as `Len::Share(1.0)`
    Fill,
    Share(f32),
    Px(f32),
    /// A part of the parent, 0 to 1
    Part(f32),
}

impl Arg<Len> for f32 {
    fn arg(self) -> Len {
        Len::Px(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    /// The first lines of text in a row stand on the same line
    Baseline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
}

/// What a node does with its children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// A column, or what the widget has of its own
    Default,
    Column,
    Row,
    /// On top of each other, each placed by `align` and `justify`
    Stack,
    /// `cols` equal columns, as many of at least `col_min` as fit, or `columns` with a width each
    Grid,
}

options! {
    #[derive(Clone, Copy, Debug)]
    #[repr(C)]
    pub struct Shadow {
        pub color: Color = NO_COLOR,
        pub x: f32 = 0.0,
        pub y: f32 = 0.0,
        pub blur: f32 = 0.0,
        pub spread: f32 = 0.0,
    }
}

options! {
    /// What can change about a node without laying it out again. Anything not set stays as it was in [`Style`].
    /// Used for `hover`, `press`, `focus`, `enter` (where it comes from) and `exit` (where it goes).
    #[derive(Clone, Copy, Debug)]
    pub struct Look {
        pub bg: Color = NO_COLOR,
        pub fg: Color = NO_COLOR,
        pub border_color: Color = NO_COLOR,
        pub border: f32 = UNSET,
        pub radius: f32 = UNSET,
        pub opacity: f32 = UNSET,
        pub scale: f32 = UNSET,
        /// In turns
        pub rotate: f32 = UNSET,
        /// Moves what's painted, not the layout
        pub x: f32 = UNSET,
        pub y: f32 = UNSET,
        pub blur: f32 = UNSET,
        pub shadow: Shadow = Shadow::DEFAULT,
    }
}

/// How values get from where they are to where they should be.
#[derive(Clone, Copy, Debug)]
pub enum Motion {
    /// What the theme says, a quick spring
    Default,
    /// Jumps there
    None,
    /// `response` is about how many seconds it takes, `bounce` 0 doesn't overshoot and 1 never stops
    Spring { response: f32, bounce: f32 },
    /// A cubic Bezier curve over `secs`
    Ease { secs: f32, x1: f32, y1: f32, x2: f32, y2: f32 },
}

pub const SNAPPY: Motion = Motion::Spring { response: 0.25, bounce: 0.0 };

pub const SMOOTH: Motion = Motion::Spring { response: 0.45, bounce: 0.0 };

pub const BOUNCY: Motion = Motion::Spring { response: 0.45, bounce: 0.3 };

/// Where a floating node goes, relative to what it's anchored to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// In the flow of its parent
    Inline,
    /// Out of the flow, at `left`/`top`/`right`/`bottom` in the parent
    Absolute,
    /// Above everything, next to `anchor`, or to the point `left`, `top` of the window. Flips to the other side when
    /// there's no room.
    Below,
    Above,
    LeftOf,
    RightOf,
    /// Above everything, in the middle of the window
    Center,
    /// Above everything, at `left`/`top`/`right`/`bottom` of the window, two opposite ones stretch it: toasts, sheets, bars
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Default,
    Pointer,
    Text,
    Move,
    Grab,
    Grabbing,
    NotAllowed,
    Crosshair,
    ResizeX,
    ResizeY,
    ResizeNwse,
    ResizeNesw,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Theme,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    /// 1 to 1000
    Exact(u32),
}

/// Families every system has something for, as `font`.
pub const MONO: &str = "monospace";

pub const SERIF: &str = "serif";

/// How a picture fills its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Fills it, cutting off what's too much
    Cover,
    /// All of it can be seen
    Contain,
    Stretch,
    /// Its own size
    None,
    /// Like `Contain`, but never bigger than its own size
    Shrink,
}

/// What's outside a picture's edges, where the box shows more than the picture has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Beyond {
    Clear,
    Clamp,
    Repeat,
    Mirror,
}

/// What a node is to someone who can't see it, and to the agent driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Role {
    None,
    Window,
    Group,
    Text,
    Heading,
    Button,
    Link,
    Checkbox,
    Switch,
    Radio,
    Slider,
    TextField,
    TextArea,
    Combo,
    List,
    ListItem,
    Menu,
    MenuItem,
    Tab,
    TabList,
    TabPanel,
    Dialog,
    Tooltip,
    Progress,
    Image,
    ScrollArea,
    Table,
    Row,
    Cell,
    Tree,
    TreeItem,
    Canvas,
    RadioGroup,
    Status,
    Alert,
    Separator,
    Toolbar,
}

impl Role {
    /// The kind for [`id_nth`] of nodes without a key.
    pub const fn hash(self) -> u64 {
        // FNV-1a over its one byte
        (0xcbf2_9ce4_8422_2325 ^ self as u64).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

/// What something means, for widgets to choose colors by. `Quiet` has no background until the pointer is on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Accent,
    Danger,
    Good,
    Quiet,
}

options! {
    #[derive(Clone, Debug)]
    pub struct Style {
        /// Tells this node from its siblings. Needed for lists whose items move, come or go.
        pub key: Str = Str::EMPTY,
        /// The accessible name, when the text inside doesn't say it
        pub label: Str = Str::EMPTY,
        pub role: Role = Role::None,
        /// Only widgets look at it
        pub tone: Tone = Tone::Plain,
        pub flow: Flow = Flow::Default,
        pub w: Len = Len::Fit,
        pub h: Len = Len::Fit,
        pub min_w: f32 = UNSET,
        pub max_w: f32 = UNSET,
        pub min_h: f32 = UNSET,
        pub max_h: f32 = UNSET,
        /// Width divided by height
        pub aspect: f32 = UNSET,
        pub gap: f32 = 0.0,
        /// Between lines of a wrapping row and between rows of a grid, otherwise the same as `gap`
        pub gap_cross: f32 = UNSET,
        pub pad: f32 = 0.0,
        pub pad_x: f32 = UNSET,
        pub pad_y: f32 = UNSET,
        pub pad_l: f32 = UNSET,
        pub pad_t: f32 = UNSET,
        pub pad_r: f32 = UNSET,
        pub pad_b: f32 = UNSET,
        /// Across the flow
        pub align: Align = Align::Stretch,
        /// Along the flow
        pub justify: Justify = Justify::Start,
        /// Overrides the parent's `align` for this one
        pub self_align: Option<Align> = None,
        /// With `Align::Baseline` around its parent, that one stands on the first line in here instead of its first of all.
        /// Fields do it, so a button beside one with a title is level with what's typed.
        pub baseline: bool = false,
        pub wrap: bool = false,
        pub cols: u32 = 0,
        pub col_min: f32 = UNSET,
        /// A width for each column of a grid, instead of `cols`: `Len::Fit` is as wide as its widest cell, the rest as in a row
        pub columns: Vec<Len> = Vec::new(),
        /// How many columns and rows of a grid this one covers
        pub span: u32 = 1,
        pub row_span: u32 = 1,
        pub scroll_x: bool = false,
        pub scroll_y: bool = false,
        /// Cuts off what sticks out
        pub clip: bool = false,
        /// Scrolled to the end, it stays there when something is added
        pub stick_end: bool = false,
        pub place: Place = Place::Inline,
        pub left: f32 = UNSET,
        pub top: f32 = UNSET,
        pub right: f32 = UNSET,
        pub bottom: f32 = UNSET,
        /// The node to be placed next to, or the parent when 0
        pub anchor: u64 = 0,
        pub offset: f32 = 0.0,
        /// Above siblings with less, for painting and the pointer only. Layout and Tab stay in the order of declaration.
        pub z: i32 = 0,
        pub bg: Color = CLEAR,
        pub fg: Color = NO_COLOR,
        pub border_color: Color = NO_COLOR,
        pub border: f32 = 0.0,
        pub radius: f32 = 0.0,
        pub opacity: f32 = 1.0,
        pub scale: f32 = 1.0,
        pub rotate: f32 = 0.0,
        pub x: f32 = 0.0,
        pub y: f32 = 0.0,
        pub blur: f32 = 0.0,
        pub shadow: Shadow = Shadow::DEFAULT,
        /// Per corner, over `radius`
        pub corners: Option<Corners> = None,
        /// Per side, over `border`
        pub borders: Option<Edges> = None,
        pub gradient: Gradient = Gradient::DEFAULT,
        /// 0 for circular corners, 1 for corners with continuous curvature
        pub smooth: f32 = 0.0,
        /// Blurs what's behind
        pub backdrop: f32 = 0.0,
        /// Makes `blur` and `backdrop` grow with the distance from a shape, up to what they say
        pub blur_by: BlurBy = BlurBy { ..BlurBy::DEFAULT },
        /// `blur` stays inside of the box, whose edges are as sharp and solid as without it: it goes on past them as it is at
        /// them. For a canvas that fills its box, pictures always do it. Not while it's turned.
        pub blur_inside: bool = false,
        /// Another shape than the rounded box, from [`Ui::outline`]. Fill, border, shadow, `clip` and the pointer follow it.
        pub outline: OutlineId = OutlineId { n: 0 },
        /// More fills, gradients and shadows, also inside, from [`Ui::paints`]
        pub paints: PaintsId = PaintsId { ..PaintsId::DEFAULT },
        /// Fades out this far from each side, together with everything inside. As one, unless something in it has a `backdrop`
        /// or reads what's behind it.
        pub fade: Edges = Edges::DEFAULT,
        /// The ends of what scrolls fade out this far where there's more to see, and only there: `fade_ends(18.0)`
        pub fade_ends: f32 = 0.0,
        /// Its alpha is multiplied with everything inside
        pub mask: Gradient = Gradient::DEFAULT,
        pub image: ImageId = ImageId { n: 0 },
        pub fit: Fit = Fit::Cover,
        /// The point that stays visible when it's cut, 0 to 1
        pub image_at: Vec2 = Vec2 { x: 0.5, y: 0.5 },
        pub beyond: Beyond = Beyond::Clear,
        /// Only its alpha counts, filled with `fg`
        pub silhouette: bool = false,
        pub size: f32 = UNSET,
        pub weight: Weight = Weight::Theme,
        pub italic: bool = false,
        pub font: Str = Str::EMPTY,
        /// OpenType features and axes as in CSS: `"tnum, ss01, wdth 90"`
        pub features: Str = Str::EMPTY,
        /// From one line to the next, as a multiple of the size: 1.5. As the font has it when it isn't set.
        pub line_height: f32 = UNSET,
        pub spacing: f32 = UNSET,
        pub text_align: Align = Align::Start,
        /// How many lines at most, 0 for all. The last one gets an ellipsis.
        pub lines: u32 = 0,
        pub nowrap: bool = false,
        /// Can be selected with the pointer and copied. On a container all text in it together, see [`Ui::copy_rows`] for lists.
        pub selectable: bool = false,
        pub hover: Look = Look::DEFAULT,
        pub press: Look = Look::DEFAULT,
        pub focus: Look = Look::DEFAULT,
        pub enter: Look = Look::DEFAULT,
        pub exit: Look = Look::DEFAULT,
        /// Plays `enter` also in something that's new itself, for parts of a page that come in one after the other as it
        /// opens. What's new otherwise comes in as a whole, with the `enter` of the outermost
        pub enter_nested: bool = false,
        pub motion: Motion = Motion::Default,
        /// Overrides `motion` for position and size only
        pub layout_motion: Motion = Motion::Default,
        /// Seconds before `enter` starts, see [`stagger`]
        pub delay: f32 = 0.0,
        /// Override `motion` while entering and leaving
        pub enter_motion: Motion = Motion::Default,
        pub exit_motion: Motion = Motion::Default,
        /// Reacts to the pointer, and to Enter and Space when focusable
        pub pressable: bool = false,
        pub focusable: bool = false,
        /// Pressing it leaves the focus where it is, for buttons in a text field and lists driven from one
        pub keep_focus: bool = false,
        pub disabled: bool = false,
        pub cursor: Cursor = Cursor::Default,
        /// The pointer goes through
        pub ghost: bool = false,
        /// For [`Ui::canvas`]: when it's the same as in the last frame, and not 0, the canvas isn't drawn again
        pub keep: u64 = 0,
        /// Tab stays inside, and what's painted below it can't be pressed. What's above it still can.
        pub modal: bool = false,
        /// Tab sees what can have the focus in it as one, and these keys move between them
        pub arrows: Arrows = Arrows::None,
    }
}

impl Style {
    /// The inner margins after `pad_l` over `pad_x` over `pad`.
    pub fn padding(&self) -> Edges {
        let x = or_else(self.pad_x, self.pad);
        let y = or_else(self.pad_y, self.pad);
        Edges {
            l: or_else(self.pad_l, x),
            t: or_else(self.pad_t, y),
            r: or_else(self.pad_r, x),
            b: or_else(self.pad_b, y),
        }
    }

    pub fn look(&self) -> Look {
        Look {
            bg: self.bg,
            fg: self.fg,
            border_color: self.border_color,
            border: self.border,
            radius: self.radius,
            opacity: self.opacity,
            scale: self.scale,
            rotate: self.rotate,
            x: self.x,
            y: self.y,
            blur: self.blur,
            shadow: self.shadow,
        }
    }
}

impl Look {
    /// `over` where it says something, `base` elsewhere.
    pub fn under(self, over: Look) -> Look {
        Look {
            bg: over.bg.or_else(self.bg),
            fg: over.fg.or_else(self.fg),
            border_color: over.border_color.or_else(self.border_color),
            border: or_else(over.border, self.border),
            radius: or_else(over.radius, self.radius),
            opacity: or_else(over.opacity, self.opacity),
            scale: or_else(over.scale, self.scale),
            rotate: or_else(over.rotate, self.rotate),
            x: or_else(over.x, self.x),
            y: or_else(over.y, self.y),
            blur: or_else(over.blur, self.blur),
            shadow: if over.shadow.color.is_set() { over.shadow } else { self.shadow },
        }
    }
}

/// A [`Style`] to fill in: `style().gap(8.0).pad(12.0)`.
pub const fn style() -> Style {
    Style::DEFAULT
}

/// A [`Look`] to fill in: `style().hover(look().bg(t.panel))`.
pub const fn look() -> Look {
    Look::DEFAULT
}

/// A [`Shadow`] to fill in.
pub const fn shadow() -> Shadow {
    Shadow::DEFAULT
}

/// A [`Span`] to fill in, for [`Ui::rich`].
pub const fn span() -> Span {
    Span::DEFAULT
}

/// What's said often.
impl Style {
    /// Takes all the room there is, both ways.
    #[must_use]
    pub fn fill(self) -> Self {
        self.w(Len::Fill).h(Len::Fill)
    }

    /// Puts what's inside in the middle, both ways.
    #[must_use]
    pub fn center(self) -> Self {
        self.align(Align::Center).justify(Justify::Center)
    }

    #[must_use]
    pub fn bold(self) -> Self {
        self.weight(Weight::Bold)
    }

    #[must_use]
    pub fn accent(self) -> Self {
        self.tone(Tone::Accent)
    }
}
