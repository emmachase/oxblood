//! The buttons of an own title bar: `ui.window_buttons(WindowButtons::DEFAULT)` at the end of the row with [`BAR`] as its key.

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
enum BarSign {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Ui {
    /// Buttons that minimize, maximize and close the window by themselves, with the pictures people know.
    /// ```ignore
    /// ui.row(style().key(BAR).w(Len::Fill).h(32.0).align(Align::Center), |ui| {
    ///     ui.text("Notes", style().pad_l(12.0));
    ///     ui.block(style().w(Len::Fill));
    ///     ui.window_buttons(WindowButtons::DEFAULT);
    /// });
    /// ```
    /// On macOS there are none: the system has its own at the left, which take about 78 points there. [`own_window_buttons`]
    /// says which it is.
    pub fn window_buttons(&mut self, how: WindowButtons) {
        if own_window_buttons() {
            self.bar_buttons(how);
        }
    }
}

/// Whether [`Ui::window_buttons`] are the app's. Otherwise the system has its own at the left end of the bar.
pub fn own_window_buttons() -> bool {
    !cfg!(target_os = "macos")
}

/// How large the pictures are, as Windows has them
const SIGN: f32 = 10.0;

impl Ui {
    pub(crate) fn bar_buttons(&mut self, how: WindowButtons) {
        let WindowButtons { minimize, maximize, close, words, style } = how;
        let one_size = self.least_size != Vec2::DEFAULT && self.least_size == self.most_size;
        self.start(Style {
            key: Str::from_static("window:buttons"),
            self_align: Some(Align::Stretch),
            flow: Flow::Row,
            ..Style::DEFAULT
        });
        if minimize {
            self.bar_button(BAR_MINIMIZE, words.minimize, BarSign::Minimize, style.clone());
        }
        if maximize && !one_size {
            let (name, sign) =
                if self.maximized { (words.restore, BarSign::Restore) } else { (words.maximize, BarSign::Maximize) };
            self.bar_button(BAR_MAXIMIZE, name, sign, style.clone());
        }
        if close {
            self.bar_button(BAR_CLOSE, words.close, BarSign::Close, style);
        }
        self.shut();
    }

    fn bar_button(&mut self, key: &'static str, name: Str, sign: BarSign, style: Style) {
        let t = self.theme;
        let c = t.colors(Tone::Quiet);
        // Red with a white cross, everywhere
        let red = rgb(0xc42b1c);
        let (bg, hover, press, fg) = if sign == BarSign::Close {
            (red.alpha(0.0), red, red.darken(0.15), WHITE)
        } else {
            (c.bg, c.hover, c.press, t.text)
        };
        let base = Style {
            key: Str::from_static(key),
            label: name,
            role: Role::Button,
            pressable: true,
            keep_focus: true,
            w: Len::Px(46.0),
            h: Len::Fill,
            flow: Flow::Row,
            align: Align::Center,
            justify: Justify::Center,
            bg,
            fg: if self.active { t.text } else { t.muted },
            hover: Look { bg: hover, fg, ..Look::DEFAULT },
            press: Look { bg: press, fg, ..Look::DEFAULT },
            ..Style::DEFAULT
        };
        self.start(base.under(style));
        // Lines as thin as they can be, on whole pixels
        let thin = 1.0 / self.scale * (self.scale + 0.01).floor().max(1.0);
        let size = Len::Px(SIGN);
        self.canvas(Style { w: size, h: size, ghost: true, ..Style::DEFAULT }, |p| draw_sign(p, sign, thin));
        self.shut();
    }
}

fn draw_sign(p: &mut Painter, sign: BarSign, thin: f32) {
    let far = SIGN;
    let half = thin * 0.5;
    let line = Ink { width: thin, ..Ink::DEFAULT };
    let outline = Ink { radius: 1.0, ..line };
    match sign {
        BarSign::Minimize => p.rect(rect(0.0, (far * 0.5).floor(), far, thin), Ink::DEFAULT),
        BarSign::Maximize => p.rect(rect(0.0, 0.0, far, far), outline),
        BarSign::Restore => {
            p.rect(rect(0.0, 2.0, far - 2.0, far - 2.0), outline);
            let behind = [
                vec2(2.0 + half, 2.0),
                vec2(2.0 + half, half),
                vec2(far - half, half),
                vec2(far - half, far - 2.0 - half),
                vec2(far - 2.0, far - 2.0 - half),
            ];
            p.polyline(&behind, line);
        }
        BarSign::Close => {
            p.line(vec2(half, half), vec2(far - half, far - half), line);
            p.line(vec2(far - half, half), vec2(half, far - half), line);
        }
    }
}

#[cfg(test)]
mod tests;
