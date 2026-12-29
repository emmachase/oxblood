//! What the platform tells the tree. Hosts, tests and the agent driver all speak this and nothing else.

use crate::*;

/// Keys by where they are and what they do, not by the letter they type: that comes as [`Event::Text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Key {
    Unknown,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    D0,
    D1,
    D2,
    D3,
    D4,
    D5,
    D6,
    D7,
    D8,
    D9,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Enter,
    Escape,
    Tab,
    Space,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    Comma,
    Period,
    Slash,
    Backquote,
    Menu,
}

defaults! {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Mods {
        pub shift: bool = false,
        pub ctrl: bool = false,
        pub alt: bool = false,
        /// The Windows key or Command
        pub super_key: bool = false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// Positions are in points from the window's top left.
#[derive(Clone, Debug)]
pub enum Event {
    /// The pointer moved to here
    Move(Vec2),
    /// The pointer left the window
    Leave,
    /// `clicks` is 2 for a double click
    Down {
        at: Vec2,
        button: MouseButton,
        clicks: u32,
        mods: Mods,
    },
    Up {
        at: Vec2,
        button: MouseButton,
        mods: Mods,
    },
    /// In points, positive scrolls down or right. `precise` is a touchpad, which has its own inertia.
    Wheel {
        at: Vec2,
        dx: f32,
        dy: f32,
        precise: bool,
        mods: Mods,
        phase: Phase,
    },
    /// Two fingers on a touchpad, or the wheel with Ctrl. `scale` is the change since the last one.
    Pinch {
        at: Vec2,
        scale: f32,
        phase: Phase,
    },
    KeyDown {
        key: Key,
        mods: Mods,
        repeat: bool,
    },
    KeyUp {
        key: Key,
        mods: Mods,
    },
    /// Typed or committed by an input method
    Text(String),
    /// What an input method is composing, with the caret in bytes. Empty ends it.
    Compose {
        text: String,
        caret: u32,
    },
    /// Pasted, asked for with [`Request::Paste`]
    Paste(String),
    /// The window's inner size in points and pixels per point
    Resize {
        w: f32,
        h: f32,
        scale: f32,
    },
    Focus(bool),
    /// Files dropped here
    Drop {
        at: Vec2,
        paths: Vec<String>,
    },
    /// The system's theme
    Dark(bool),
    ReducedMotion(bool),
    /// The user wants to close the window
    Close,
    /// Hidden, minimized or completely covered, and back
    Visible(bool),
    /// To a [`Request::Ask`] with this key
    Answer {
        key: String,
        answer: Answer,
    },
}

/// Where a gesture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// One click of a wheel, complete in itself
    Notch,
    Moving,
    /// The fingers are gone and it runs out
    Coasting,
    Ended,
}

/// Something only the system can ask the user. The answer comes some frames later.
#[derive(Clone, Debug)]
pub enum Question {
    OpenFile {
        title: String,
        kinds: Vec<FileKind>,
        many: bool,
        folder: String,
    },
    SaveFile {
        title: String,
        kinds: Vec<FileKind>,
        name: String,
        folder: String,
    },
    PickFolder {
        title: String,
        folder: String,
    },
    /// A menu of the system's at the pointer or the tray icon. An empty item is a line.
    Menu {
        items: Vec<String>,
    },
}

/// Files to choose from: "Pictures" with the endings "png" and "jpg".
#[derive(Clone, Debug)]
pub struct FileKind {
    pub name: String,
    pub endings: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Answer {
    Paths(Vec<String>),
    /// Which item of a menu
    Item(u32),
    Cancelled,
}

/// What the tree asks of the platform after a frame. Apps have functions for it: [`Ui::copy_text`], [`Ui::paste`], [`Ui::cursor`],
/// [`Ui::ime`], [`Ui::open_url`], [`Ui::set_title`] and [`Ui::ask`].
#[derive(Clone, Debug)]
pub enum Request {
    Copy(String),
    /// Answered with [`Event::Paste`]
    Paste,
    Cursor(Cursor),
    /// Where the caret is, for the input method's window. `None` when no text field has focus.
    Ime(Option<Rect>),
    OpenUrl(String),
    Title(String),
    Ask {
        key: String,
        question: Question,
    },
}
