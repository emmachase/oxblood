use crate::Placement;

/// What a window is opened with, made by [`window`]. Sizes are of the inside, in points. 0 is no limit.
#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub title: String,
    pub w: f32,
    pub h: f32,
    pub min_w: f32,
    pub min_h: f32,
    pub max_w: f32,
    pub max_h: f32,
    pub fixed: bool,
    pub own_bar: bool,
    pub backdrop: Backdrop,
    pub dark: Option<bool>,
    pub quiet: bool,
    pub hidden: bool,
    pub placement: Option<Placement>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    #[default]
    None,
    Mica,
    Acrylic,
}

/// A window of this size, for [`open`](crate::open): `ox::open(ox::window("Notes", 800.0, 600.0).min_size(320.0, 200.0))`
pub fn window(title: &str, w: f32, h: f32) -> WindowOptions {
    WindowOptions { title: title.into(), w, h, ..WindowOptions::default() }
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            w: 800.0,
            h: 600.0,
            min_w: 0.0,
            min_h: 0.0,
            max_w: 0.0,
            max_h: 0.0,
            fixed: false,
            own_bar: false,
            backdrop: Backdrop::None,
            dark: None,
            quiet: false,
            hidden: false,
            placement: None,
        }
    }
}

impl WindowOptions {
    /// The smallest the user can make it.
    #[must_use]
    pub fn min_size(self, min_w: f32, min_h: f32) -> Self {
        Self { min_w, min_h, ..self }
    }

    /// The largest the user can make it.
    #[must_use]
    pub fn max_size(self, max_w: f32, max_h: f32) -> Self {
        Self { max_w, max_h, ..self }
    }

    /// The user can't resize it.
    #[must_use]
    pub fn fixed(self, fixed: bool) -> Self {
        Self { fixed, ..self }
    }

    /// The app draws the title bar itself, see [`BAR`](crate::BAR).
    #[must_use]
    pub fn own_bar(self, own_bar: bool) -> Self {
        Self { own_bar, ..self }
    }

    /// What's behind transparent parts.
    #[must_use]
    pub fn backdrop(self, backdrop: Backdrop) -> Self {
        Self { backdrop, ..self }
    }

    /// The title bar and [`Ui::theme`](crate::Ui::theme) are dark or light whatever the system is, see
    /// [`Window::set_dark`](crate::Window::set_dark). `None` is like the system.
    #[must_use]
    pub fn dark(self, dark: impl Into<Option<bool>>) -> Self {
        Self { dark: dark.into(), ..self }
    }

    /// Doesn't take the focus when it opens.
    #[must_use]
    pub fn quiet(self, quiet: bool) -> Self {
        Self { quiet, ..self }
    }

    /// Isn't seen until [`Window::show`](crate::Window::show).
    #[must_use]
    pub fn hidden(self, hidden: bool) -> Self {
        Self { hidden, ..self }
    }

    /// Where it was last time, from [`Window::placement`](crate::Window::placement). Goes before the size.
    #[must_use]
    pub fn placement(self, placement: impl Into<Option<Placement>>) -> Self {
        Self { placement: placement.into(), ..self }
    }
}
