//! What all widgets share: laying the app's [`Style`] over a widget's own, colors by tone, focus rings, disabled looks,
//! heights that follow the text, and ranges of numbers. A widget usually starts with
//! ```ignore
//! let t = ui.theme
//! let c = t.colors(style.tone)
//! let s = ui.dress(Style { h: .Px(t.height(ui.text_size(style.size))), bg: c.bg, focus: t.ring_look() }, move style)
//! let _ = ui.start(move s)
//! ```

use crate::*;

/// The opacity of what's disabled
pub const OFF: f32 = 0.45;

impl Ui {
    /// A widget's own style with the app's over it, and faint when it or something around it is disabled.
    pub fn dress(&self, base: Style, over: Style) -> Style {
        todo!()
    }
}

impl Style {
    /// `over` where it says something, `base` elsewhere. A field of `over` that's as in `Style {}` counts as not said, so
    /// for no background over one of the widget's say `bg: t.bg.alpha(0.0)`, and for no gap a tiny one.
    ///
    /// What's said in general wins over what the widget says in detail: `pad` over its `pad_x`, `bg` over its `hover.bg`.
    pub fn under(self, over: Style) -> Style {
        todo!()
    }
}

pub(crate) fn same_paint(a: Color, b: Color) -> bool {
    todo!()
}

/// The colors of something in a tone: at rest, under the pointer and pressed. `fg` can be read on all three.
#[derive(Clone, Copy, Debug)]
pub struct ToneColors {
    pub bg: Color,
    pub hover: Color,
    pub press: Color,
    pub fg: Color,
    /// Its border, the same as `bg` where there shouldn't be one
    pub line: Color,
}

impl Theme {
    pub fn colors(self, tone: Tone) -> ToneColors {
        todo!()
    }
}

impl Color {
    /// A little darker under light text and lighter under dark text, so what's on it gets easier to read, not harder.
    pub fn away_from(self, text: Color, by: f32) -> Color {
        todo!()
    }

    /// A background under the pointer or pressed, when only the one at rest is known.
    pub fn pressed_by(self, by: f32) -> Color {
        todo!()
    }
}

impl Theme {
    /// A `focus` look: a ring around the node. It's only seen when the focus came from the keyboard.
    pub fn ring_look(self) -> Look {
        todo!()
    }

    /// The same with a gap, for things filled with a strong color, where the ring alone wouldn't stand out.
    pub fn ring_gap(self) -> Look {
        todo!()
    }

    /// A tone as text on the theme's backgrounds, moved toward the text color until it can be read there.
    pub fn ink(self, tone: Tone) -> Color {
        todo!()
    }

    /// Light text on dark?
    pub fn is_dark(self) -> bool {
        todo!()
    }
}

impl Ui {
    /// While the open node is held down its looks jump, so a press is seen at once, and spring back afterwards.
    pub fn press_at_once(&mut self) {
        todo!()
    }

    /// The focus is on the open node and came from the keyboard, for widgets that show the ring on something inside.
    pub fn shows_focus(&mut self) -> bool {
        todo!()
    }

    /// The id that a node with this key gets when it's declared right in the open one.
    pub fn id_inside(&self, key: &str) -> u64 {
        todo!()
    }

    /// The text size in the open node, or `own` when that's set.
    pub fn text_size(&self, own: f32) -> f32 {
        todo!()
    }
}

impl Theme {
    /// How high a control with text of this size is: `t.control` with the theme's size, and more or less in proportion.
    pub fn height(self, size: f32) -> f32 {
        todo!()
    }
}

defaults! {
    /// Numbers from `from` to `to`, which may be the smaller one, in steps when `step` is set. See [`range`].
    #[derive(Clone, Copy, Debug)]
    pub struct Range {
        pub from: f32 = 0.0,
        pub to: f32 = 1.0,
        pub step: f32 = UNSET,
    }
}

/// `range(0.0, 100.0, step: 5.0)`
pub fn range(from: f32, to: f32, how: Steps) -> Range {
    todo!()
}

options! {
    /// The labels of [`range`].
    #[derive(Clone, Copy, Debug)]
    pub struct Steps {
        pub step: f32 = UNSET,
    }
}

impl Range {
    pub fn low(self) -> f32 {
        todo!()
    }

    pub fn high(self) -> f32 {
        todo!()
    }

    /// The nearest value that's allowed. Both ends are, even if the last step is shorter.
    pub fn snap(self, value: f32) -> f32 {
        todo!()
    }

    /// Where a value is, 0 at `from` and 1 at `to`.
    pub fn part(self, value: f32) -> f32 {
        todo!()
    }

    /// The allowed value nearest to a part of the way, the other way around.
    pub fn at(self, part: f32) -> f32 {
        todo!()
    }

    /// How much an arrow key changes: a step, or a hundredth when there are none.
    pub fn stride(self) -> f32 {
        todo!()
    }

    /// `value` moved by `steps` strides toward `to`, or `from` when it's less than 0.
    pub fn moved(self, value: f32, steps: f32) -> f32 {
        todo!()
    }

    /// How many digits after the point it takes to tell two steps apart, and to show where they begin and end.
    pub fn decimals(self) -> usize {
        todo!()
    }
}

/// How many digits after the point `x` has, 6 at most.
pub(crate) fn digits_after(x: f32) -> usize {
    todo!()
}

impl Range {
    /// A value as text, always with the same number of digits after the point, so it doesn't jump.
    pub fn text(self, value: f32) -> String {
        todo!()
    }
}

/// `value` with this many digits after the point.
pub fn fixed(value: f32, digits: usize) -> String {
    todo!()
}
