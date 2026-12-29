//! Choosing colors: `ui.color_picker("Accent", mut app.accent)` with everything in view, or the same behind a button
//! with `ui.color_field`.

use crate::*;

options! {
    /// How a color picker works, after its label and color.
    #[derive(Clone, Debug)]
    pub struct Coloring {
        /// Lets the user make it see-through
        pub alpha: bool = false,
        /// Colors to choose from with one press
        pub swatches: Vec<Color> = Vec::new(),
        pub words: ColorWords = ColorWords::DEFAULT,
        pub style: Style = Style::DEFAULT,
    }
}

defaults! {
    /// For other languages.
    #[derive(Clone, Debug)]
    pub struct ColorWords {
        pub area: Str = Str::from_static("Saturation and brightness"),
        pub hue: Str = Str::from_static("Hue"),
        pub alpha: Str = Str::from_static("Opacity"),
        pub hex: Str = Str::from_static("Hex"),
    }
}

/// A color as people choose one. The hue is in turns, everything else 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

defaults! {
    /// Remembers what the color alone doesn't say: the hue of grey, and the saturation of black.
    #[derive(Clone, Debug)]
    pub(crate) struct ColorPlace {
        pub(crate) known: bool = false,
        pub(crate) h: f32 = 0.0,
        pub(crate) s: f32 = 0.0,
        pub(crate) v: f32 = 0.0,
        /// The color these are for
        pub(crate) r: f32 = 0.0,
        pub(crate) g: f32 = 0.0,
        pub(crate) b: f32 = 0.0,
        /// What's in the hex field while it has the focus
        pub(crate) text: Str = Str::EMPTY,
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct ColorOpen {
        pub(crate) open: bool = false,
    }
}

pub(crate) const COLOR_AREA_H: f32 = 160.0;

impl Ui {
    /// An area for saturation and brightness, a strip for the hue, and the color as hex to type or paste. True when the
    /// user changed it. 240 wide when nothing else is said.
    pub fn color_picker(&mut self, label: &str, color: &mut Color, how: Coloring) -> bool {
        todo!()
    }

    /// A button that shows the color and opens a [`Ui::color_picker`]. True when the user changed the color.
    pub fn color_field(&mut self, label: &str, color: &mut Color, how: Coloring) -> bool {
        todo!()
    }
}

impl Color {
    /// The hue is 0 for greys.
    pub fn to_hsv(self) -> Hsv {
        todo!()
    }
}

impl Hsv {
    pub fn color(self) -> Color {
        todo!()
    }
}

/// `#d11f3a`, and with `alpha` `#d11f3a80` when it isn't solid.
pub fn color_hex(c: Color, alpha: bool) -> String {
    todo!()
}

/// Reads `#d11f3a`, with or without the `#`, with alpha at the end, or short like `#d13`.
pub fn parse_color(text: &str) -> Option<Color> {
    todo!()
}

pub(crate) const COLOR_THUMB: f32 = 16.0;

/// Strips look half as high as they are, so they're easy to hit
pub(crate) const COLOR_STRIP_H: f32 = 24.0;
