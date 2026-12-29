//! The buttons of an own title bar: `ui.window_buttons()` at the end of the row with [`BAR`] as its key.

use crate::*;

/// Keys for the parts of an own title bar. The node with [`BAR`] moves the window, what can be pressed on it still can.
/// The buttons do what they say by themselves, so all the app gives them is a look: [`Ui::window_buttons`] have the usual one.
pub const BAR: &str = "window:bar";

pub const BAR_MINIMIZE: &str = "window:minimize";

pub const BAR_MAXIMIZE: &str = "window:maximize";

pub const BAR_CLOSE: &str = "window:close";

options! {
    /// Which buttons a title bar has, and what they're called.
    #[derive(Clone, Debug)]
    pub struct WindowButtons {
        pub minimize: bool = true,
        /// A window with one size has none anyway
        pub maximize: bool = true,
        pub close: bool = true,
        pub words: WindowWords = WindowWords::DEFAULT,
        /// Of each button. They are as high as the bar and 46 wide.
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    /// What screen readers say.
    #[derive(Clone, Debug)]
    pub struct WindowWords {
        pub minimize: Str = Str::from_static("Minimize"),
        pub maximize: Str = Str::from_static("Maximize"),
        pub restore: Str = Str::from_static("Restore"),
        pub close: Str = Str::from_static("Close"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BarSign {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Ui {
    /// Buttons that minimize, maximize and close the window by themselves, with the pictures people know.
    /// ```ignore
    /// ui.row(key: sp.BAR, w: .Fill, h: .Px(32.0), align: .Center) { ui =>
    ///     ui.text("Notes", pad_l: 12.0)
    ///     ui.block(w: .Fill)
    ///     ui.window_buttons()
    /// }
    /// ```
    /// On macOS there are none: the system has its own at the left, which take about 78 points there. [`own_window_buttons`]
    /// says which it is.
    pub fn window_buttons(&mut self, how: WindowButtons) {
        todo!()
    }
}

/// Whether [`Ui::window_buttons`] are the app's. Otherwise the system has its own at the left end of the bar.
pub fn own_window_buttons() -> bool {
    todo!()
}

impl Ui {
    pub(crate) fn bar_buttons(&mut self, how: WindowButtons) {
        todo!()
    }
}

/// How large the pictures are, as Windows has them
pub(crate) const SIGN: f32 = 10.0;
