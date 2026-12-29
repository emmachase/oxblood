//! Scroll areas with bars: `ui.scroll(h: .Fill) { ui => .. }`.
//!
//! A node with `scroll_y` scrolls by itself, with the wheel, fingers, keys and [`Ui::scroll_to`]. The bars are asked for
//! with `ui.scroll`, for three reasons: they're nodes that have to stand still beside what scrolls, so there has to be a
//! box around both. Lists only know themselves where they are among millions of rows. And an app without bars doesn't
//! contain them.

use crate::*;

impl Ui {
    /// A scroll area with bars where there's more than fits. Scrolls up and down when the style doesn't say how. Size,
    /// place and looks of the style are for the box around it, and how things flow for what's inside.
    pub fn scroll(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }
}

/// The key of the node that scrolls inside of a widget
pub(crate) const AREA_KEY: &str = "area";

impl Ui {
    /// The id the area in the open node has or will have.
    pub(crate) fn area_id(&self) -> u64 {
        todo!()
    }
}

/// Takes what's about the inside out of a style.
pub(crate) fn take_area_style(s: &mut Style) -> Style {
    todo!()
}

/// Bars for the area `id`, which is declared after them in the same box. They come first so that rows are declared for
/// where the bar was dragged to, and are above it by `z`.
pub(crate) fn scroll_bars(ui: &mut Ui, id: u64, x: bool, y: bool) {
    todo!()
}

/// The bar at the bottom.
pub(crate) fn bar_across(ui: &mut Ui, id: u64, s: Scrolled, both: bool) {
    todo!()
}

/// What a bar shows, all in the same unit: where the start of what's seen is, how much is seen, and how much there is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarView {
    pub(crate) at: f64,
    pub(crate) room: f64,
    pub(crate) all: f64,
}

/// What the user did with a bar. `To` is in the unit of its [`BarView`] and `By` in points.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BarMove {
    Stay,
    To(f64),
    By(f32),
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct BarHold {
        pub(crate) from: f64 = 0.0,
        pub(crate) next: f64 = 0.0,
        pub(crate) down: bool = false,
    }
}

/// Seconds until a press on the track pages again, first and then
pub(crate) const PAGE_WAIT: f64 = 0.35;

pub(crate) const PAGE_AGAIN: f64 = 0.07;

/// One bar at the edge of the open node, `length` long. `both` leaves the corner free for the other one.
pub(crate) fn scroll_bar(ui: &mut Ui, sideways: bool, v: BarView, length: f32, both: bool, area: u64) -> BarMove {
    todo!()
}

/// Where the thumb is on its track and how far it can go, the length of what's seen, and how much isn't.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ThumbAt {
    pub(crate) start: f32,
    pub(crate) thumb: f32,
    pub(crate) way: f32,
    pub(crate) length: f32,
    pub(crate) hidden: f64,
}
