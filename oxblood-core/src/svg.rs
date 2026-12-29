//! Turns SVG files into the text that [`Ui::icon`] and `icon:` take. Only apps that call [`svg`] carry this.

use crate::*;

defaults! {
    /// What's inherited from the elements around.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct SvgLook {
        pub(crate) fill: SvgPaint = SvgPaint::Own,
        pub(crate) stroke: SvgPaint = SvgPaint::None,
        pub(crate) width: f32 = 1.0,
        pub(crate) round: bool = false,
        pub(crate) even_odd: bool = false,
        pub(crate) map: SvgMap = SvgMap::DEFAULT,
    }
}

/// `Own` is the text color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SvgPaint {
    None,
    Own,
    Color(u32),
}

defaults! {
    /// x' = a x + c y + e, y' = b x + d y + f
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct SvgMap {
        pub(crate) a: f32 = 1.0,
        pub(crate) b: f32 = 0.0,
        pub(crate) c: f32 = 0.0,
        pub(crate) d: f32 = 1.0,
        pub(crate) e: f32 = 0.0,
        pub(crate) f: f32 = 0.0,
    }
}

/// A shape before it's written, in the view of the icon.
#[derive(Clone, Debug)]
pub(crate) struct SvgShape {
    pub(crate) ops: Vec<PathOp>,
    pub(crate) paint: SvgPaint,
    pub(crate) width: f32,
    pub(crate) round: bool,
    pub(crate) even_odd: bool,
}

/// The text of an SVG file as an icon in a view of 24 x 24, whatever its own is. Keep what it gives, it reads the file
/// each time. Paths and the simple shapes are drawn, filled or as lines, with their transforms. A file in one color
/// takes the text color, one with several keeps them. Text, pictures, gradients, masks and CSS rules are left out.
pub fn svg(file: &str) -> String {
    todo!()
}
