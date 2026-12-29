//! Numbers chosen by moving something: sliders, ranges, steppers. All of them say `true` when the user changed the value,
//! take arrow keys, Page Up and Down, Home and End, and the wheel while they have the focus. See [`range`] for steps.

use crate::*;

/// How many strides Page Up and Page Down go
pub(crate) const PAGE_STRIDES: f32 = 10.0;

/// How far to scroll with a touchpad for one stride, in points
pub(crate) const STRIDE_SCROLL: f32 = 24.0;

/// The first repeat of a button that's held down, and the time between the ones after it, in seconds
pub(crate) const HOLD_FIRST: f64 = 0.4;

pub(crate) const HOLD_NEXT: f64 = 0.06;

defaults! {
    /// What's going on in a slider or the like while it's used.
    #[derive(Clone, Debug)]
    pub(crate) struct Sliding {
        /// How far from the middle of the thumb it was taken
        pub(crate) grab: f32 = 0.0,
        /// The value before it's rounded to a step, for dragging that isn't tied to a place
        pub(crate) exact: f32 = 0.0,
        /// What was scrolled and didn't make a stride yet
        pub(crate) scrolled: f32 = 0.0,
        /// Which of two thumbs is held, 0 for none
        pub(crate) held: u32 = 0,
    }
}

impl Ui {
    /// `ui.slider("Volume", mut app.volume, range(0.0, 100.0, step: 5.0))`. The label isn't shown, it's the name for screen
    /// readers. As wide as there's room.
    pub fn slider(&mut self, label: &str, value: &mut f32, r: Range, style: Style) -> bool {
        todo!()
    }

    /// A slider that goes up, as high as there's room.
    pub fn slider_up(&mut self, label: &str, value: &mut f32, r: Range, style: Style) -> bool {
        todo!()
    }

    /// Two values that stay in order: `ui.range_slider("Price", mut app.least, mut app.most, range(0.0, 500.0))`.
    pub fn range_slider(&mut self, label: &str, low: &mut f32, high: &mut f32, r: Range, style: Style) -> bool {
        todo!()
    }

    /// A number with a button on each side. Dragging the number sideways changes it too, ten times as fast with Shift.
    /// `ui.stepper("Copies", mut app.copies, range(1.0, 99.0, step: 1.0))`
    pub fn stepper(&mut self, label: &str, value: &mut f32, r: Range, style: Style) -> bool {
        todo!()
    }

    /// A dial: `ui.knob("Gain", mut app.gain, range(-24.0, 24.0))`. Dragging up or to the right turns it up, 200 points for all
    /// of it, and four times as fine with Shift. As high as two controls, `w` makes it another size.
    pub fn knob(&mut self, label: &str, value: &mut f32, r: Range, style: Style) -> bool {
        todo!()
    }
}

/// A dial begins at the lower left and ends at the lower right, in turns.
pub(crate) const KNOB_FROM: f32 = 0.375;

pub(crate) const KNOB_SWEEP: f32 = 0.75;

defaults! {
    /// When a button that's held down does it again.
    #[derive(Clone, Debug)]
    pub(crate) struct Holding {
        pub(crate) next: f64 = 0.0,
    }
}

/// The colors and sizes of a track with its thumb.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TrackLook {
    pub(crate) fill: Color,
    pub(crate) rest: Color,
    pub(crate) line: Color,
    pub(crate) thumb: f32,
    pub(crate) thick: f32,
    pub(crate) tall: bool,
    pub(crate) ring: Shadow,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ThumbState {
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    pub(crate) focused: bool,
}

/// NaN is the same as NaN here, or it would change all the time.
pub(crate) fn same_value(a: f32, b: f32) -> bool {
    todo!()
}

impl Ui {
    /// What screen readers and agents get to know.
    pub(crate) fn tell_value(&mut self, value: f32, r: Range, pos: u32, count: u32) {
        todo!()
    }

    /// Moves a value by the keys that sliders take, while the open node has the focus.
    pub fn slide_by_keys(&mut self, value: &mut f32, r: Range) -> bool {
        todo!()
    }

    /// Moves a value by the wheel. Only with the focus, otherwise scrolling a page would change what it passes.
    pub fn slide_by_wheel(&mut self, value: &mut f32, r: Range) -> bool {
        todo!()
    }
}
