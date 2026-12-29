//! Drawing by hand: `ui.canvas(w: .Fill, h: .Px(120.0)) { p => p.line(a, b, color: t.accent, width: 2.0) }`.
//! Also icons and images, which are nodes with one thing drawn in them.

mod paint;

use crate::*;

pub use paint::*;

/// The ends of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

options! {
    /// How something is drawn. Shapes are filled unless `width` is set, then their outline is drawn that wide, half of it
    /// on each side. Lines are 1 wide when it isn't set.
    #[derive(Clone, Copy, Debug)]
    pub struct Ink {
        /// The text color when it isn't set
        pub color: Color = NO_COLOR,
        /// Instead of `color`, across the whole shape
        pub gradient: Gradient = Gradient::DEFAULT,
        pub width: f32 = 0.0,
        /// Rounds the corners of a rectangle
        pub radius: f32 = 0.0,
        pub corners: Option<Corners> = None,
        pub cap: Cap = Cap::Butt,
        /// Length of the dashes of a line, 0 for none, and of the space between them, the same when it isn't set
        pub dash: f32 = 0.0,
        pub space: f32 = UNSET,
        /// Holes of a path are where it overlaps itself, whatever its direction
        pub even_odd: bool = false,
        /// Level and upright edges of rectangles and lines go on whole pixels. Turn it off for what moves slowly.
        pub snap: bool = true,
    }
}

options! {
    /// How [`Painter::text`] looks and which part of it is at its point.
    #[derive(Clone, Copy, Debug)]
    pub struct TextInk {
        pub color: Color = NO_COLOR,
        /// The size around the canvas when it isn't set
        pub size: f32 = UNSET,
        pub weight: Weight = Weight::Theme,
        pub italic: bool = false,
        /// `Start` has the point at the left, `Center` in the middle, `End` at the right
        pub align: Align = Align::Start,
        /// `Start` has the point at the top, `Center` in the middle, `End` at the bottom
        pub valign: Align = Align::Start,
    }
}

options! {
    /// How [`Painter::image`] shows a picture, as in [`Style`].
    #[derive(Clone, Copy, Debug)]
    pub struct ImageInk {
        pub fit: Fit = Fit::Cover,
        /// The point that stays visible when it's cut, 0 to 1
        pub at: Vec2 = Vec2 { x: 0.5, y: 0.5 },
        pub beyond: Beyond = Beyond::Clear,
        /// Where all of the picture is, instead of `fit` and `at`. It can be larger or smaller than the area and have another
        /// shape. What's in the area outside of it is up to `beyond`, so this moves, zooms and repeats it.
        pub whole: Rect = Rect::DEFAULT,
        /// Only its alpha counts, filled with `tint`, which is then the text color when it isn't set
        pub silhouette: bool = false,
        /// Multiplied with its colors
        pub tint: Color = NO_COLOR,
        pub radius: f32 = 0.0,
        pub corners: Option<Corners> = None,
    }
}

options! {
    #[derive(Clone, Copy, Debug)]
    pub struct IconInk {
        /// The `viewBox` it was made for
        pub view: Rect = ICON_VIEW,
        /// The text color when it isn't set
        pub color: Color = NO_COLOR,
    }
}

/// What most sets of icons use
pub const ICON_VIEW: Rect = Rect { w: 24.0, h: 24.0, ..Rect::DEFAULT };

options! {
    /// What an app's shader may read of what's painted already.
    #[derive(Clone, Copy, Debug)]
    pub struct ShaderInk {
        /// Its `behind(p, at)` works. That part is copied first, so it costs a little for every such box. In a layer, for
        /// example a node that is blurred, only what's in the layer counts.
        pub behind: bool = false,
        /// How far outside of the area it reads, in points. Beyond that it gets the color at the edge.
        pub reach: f32 = 0.0,
    }
}

options! {
    #[derive(Clone, Copy, Debug)]
    pub struct Rounding {
        pub radius: f32 = 0.0,
        pub corners: Option<Corners> = None,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Fill {
    pub(crate) color: Color,
    /// Index in [`MarkPool::gradients`] plus 1, 0 for none
    pub(crate) gradient: u32,
}

impl Fill {
    pub(crate) fn new(color: Color) -> Self {
        Self { color, gradient: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Stroke {
    pub(crate) width: f32,
    pub(crate) cap: Cap,
    pub(crate) dash: f32,
    pub(crate) space: f32,
}

/// One thing drawn by [`Ui::canvas`], in points from its node's top left. Ranges are in the lists of [`MarkPool`].
#[derive(Clone, Copy, Debug)]
pub enum Mark {
    Box {
        area: Rect,
        radii: Corners,
        width: f32,
        fill: Fill,
        snap: bool,
    },
    Shadow {
        area: Rect,
        radii: Corners,
        shadow: Shadow,
        inner: bool,
    },
    Line {
        from: Vec2,
        to: Vec2,
        stroke: Stroke,
        fill: Fill,
        snap: bool,
    },
    Polyline {
        from: u32,
        to: u32,
        closed: bool,
        stroke: Stroke,
        fill: Fill,
    },
    Arc {
        center: Vec2,
        radius: f32,
        width: f32,
        start: f32,
        sweep: f32,
        round: bool,
        fill: Fill,
    },
    Path {
        from: u32,
        to: u32,
        stroke: Stroke,
        even_odd: bool,
        fill: Fill,
    },
    Icon {
        icon: u32,
        area: Rect,
        view: Rect,
        color: Color,
    },
    /// Operations and what they're painted with. `area` has room for the melting, `swell` on every side.
    Sdf {
        from: u32,
        to: u32,
        area: Rect,
        swell: f32,
        paints_from: u32,
        paints_to: u32,
    },
    Text {
        from: u32,
        to: u32,
        at: Vec2,
        ink: TextInk,
    },
    Image {
        image: ImageId,
        area: Rect,
        ink: ImageInk,
    },
    /// `rows` entries of numbers, and right after them `count` values
    Shader {
        shader: ShaderId,
        area: Rect,
        numbers: u32,
        rows: u32,
        count: u32,
        ink: ShaderInk,
    },
    Translate {
        by: Vec2,
    },
    Scale {
        by: f32,
        middle: Vec2,
    },
    Rotate {
        turns: f32,
        middle: Vec2,
    },
    Clip {
        area: Rect,
        radii: Corners,
    },
    Fade {
        opacity: f32,
    },
    Pop,
}

defaults! {
    /// What doesn't fit into a [`Mark`].
    #[derive(Clone, Debug)]
    pub(crate) struct MarkPool {
        pub(crate) gradients: Vec<Gradient> = Vec::new(),
        pub(crate) points: Vec<Vec2> = Vec::new(),
        pub(crate) ops: Vec<PathOp> = Vec::new(),
        pub(crate) sdf: Vec<SdfOp> = Vec::new(),
        pub(crate) paints: Vec<Paint> = Vec::new(),
        pub(crate) numbers: Vec<[f32; 4]> = Vec::new(),
        pub(crate) text: Str = Str::EMPTY,
    }
}

impl MarkPool {
    pub(crate) fn clear(&mut self) {
        todo!()
    }
}

/// What [`Ui::canvas`] draws with. Everything is in points from the top left of the node.
#[derive(Clone, Debug)]
pub struct Painter {
    /// How big the canvas is
    pub size: Vec2,
    pub theme: Theme,
    /// Seconds, for things that move. Ask for more frames with `ui.awake = true`.
    pub now: f64,
    pub(crate) marks: Vec<Mark>,
    pub(crate) pool: MarkPool,
    pub(crate) icons: Icons,
}

impl Painter {
    pub fn new(size: Vec2, theme: Theme, now: f64, icons: Icons) -> Self {
        Self { size, theme, now, marks: Vec::new(), pool: MarkPool::DEFAULT, icons }
    }
}

impl Ui {
    /// A node with something drawn by hand in it. The body runs when the app declares, with the size from the last layout,
    /// and once more before anything is shown when that turns out to be different. With `keep: version` in the style it only
    /// runs when the version or the size changed, which saves time when there's a lot to draw.
    pub fn canvas(&mut self, style: Style, body: impl FnOnce(&mut Painter)) {
        todo!()
    }

    /// Draws an icon in the text color or `fg`: the text of an SVG path, its `d`, made for a `viewBox` of 24 x 24. It can
    /// have several parts, lines and colors too, see `icon.blood`. `sp svg file.svg` prints the text for a file. A little larger than the text around it when neither `w` nor `h` is set.
    pub fn icon(&mut self, svg: &str, style: Style) {
        todo!()
    }

    /// The same for another `viewBox`.
    pub fn icon_in(&mut self, svg: &str, view: Rect, style: Style) {
        todo!()
    }

    /// Shows a picture from [`Images::add`], see `fit`, `image_at` and `beyond` in [`Style`]. Without `w` and `h` a pixel of it
    /// is a point, and one of them is enough to keep its shape.
    pub fn image(&mut self, image: ImageId, style: Style) {
        todo!()
    }

    /// Copies some of [`Ui::old_marks`] to the end of this frame's, for a canvas that's kept and for nodes that play their exit.
    pub(crate) fn copy_marks(&mut self, from: u32, to: u32) {
        todo!()
    }
}

/// After layout: notes what canvases were drawn for, and asks for another pass when one got another size. What the
/// drawing says can change the size again, so after a few passes the rest waits for the next frame.
pub(crate) fn check_canvases(ui: &mut Ui) {
    todo!()
}

impl Painter {
    pub fn rect(&mut self, area: Rect, ink: Ink) {
        todo!()
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, ink: Ink) {
        todo!()
    }

    pub fn ellipse(&mut self, center: Vec2, radii: Vec2, ink: Ink) {
        todo!()
    }

    pub fn line(&mut self, from: Vec2, to: Vec2, ink: Ink) {
        todo!()
    }

    /// Lines from point to point, with round joints.
    pub fn polyline(&mut self, points: &[Vec2], ink: Ink) {
        todo!()
    }

    /// The same and back to the first point. Fills it when `width` isn't set.
    pub fn polygon(&mut self, points: &[Vec2], ink: Ink) {
        todo!()
    }

    /// A cubic Bezier curve as a line.
    pub fn bezier(&mut self, from: Vec2, control1: Vec2, control2: Vec2, to: Vec2, ink: Ink) {
        todo!()
    }

    /// A part of a circle as a line. `start` and `sweep` are in turns, clockwise from the right.
    pub fn arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, ink: Ink) {
        todo!()
    }

    /// A slice, filled to the middle.
    pub fn pie(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, ink: Ink) {
        todo!()
    }

    /// An outline made in the body, filled unless `width` is set.
    pub fn path(&mut self, ink: Ink, body: impl FnOnce(&mut Path)) {
        todo!()
    }

    /// An icon as in [`Ui::icon`], as large as fits into `area`.
    pub fn icon(&mut self, svg: &str, area: Rect, ink: IconInk) {
        todo!()
    }

    /// Text that only wraps at newlines, each line aligned to `at`.
    pub fn text(&mut self, at: Vec2, text: &str, ink: TextInk) {
        todo!()
    }

    /// A picture from [`Images::add`].
    pub fn image(&mut self, image: ImageId, area: Rect, ink: ImageInk) {
        todo!()
    }

    pub fn shadow(&mut self, area: Rect, radius: f32, shadow: Shadow) {
        todo!()
    }

    /// A shadow that falls into the box from its edges.
    pub fn inner_shadow(&mut self, area: Rect, radius: f32, shadow: Shadow) {
        todo!()
    }

    /// Shapes that melt into each other or cut each other, all in one color or gradient:
    /// `p.sdf(color: RED) { s => s.circle(a, 20.0) s.join_box(r, 4.0, smooth: 8.0) }`
    pub fn sdf(&mut self, ink: Ink, body: impl FnOnce(&mut Sdf)) {
        todo!()
    }

    /// Shapes as in [`Painter::sdf`] in any number of layers, the first at the bottom, with shadows around and inside of them:
    /// ```ignore
    /// p.paint([.Fill(t.accent), .InnerShadow(.{ color: sp.WHITE.alpha(0.4), y: 2.0, blur: 4.0 }), .Shadow(.{ color: t.accent, blur: 30.0 })]) { s =>
    ///     s.arc(middle, 60.0, -0.25, app.part, 14.0)
    /// }
    /// ```
    pub fn paint(&mut self, paints: &[Paint], body: impl FnOnce(&mut Sdf)) {
        todo!()
    }

    /// Fills a rectangle with an app's own shader. `numbers` are those of its `struct Params`, the missing ones are 0. It reads
    /// `values`, a list of any length, with `value(i)`, and with `behind: true` what's painted under it with `behind(p, at)`.
    pub fn shader(&mut self, shader: ShaderId, area: Rect, numbers: &[f32], values: &[f32], ink: ShaderInk) {
        todo!()
    }
}

pub(crate) const NO_VALUES: [f32; 0] = [];

/// How many entries of 4 it takes for as many numbers
pub(crate) fn entries(count: u32) -> u32 {
    todo!()
}

impl Painter {
    /// What the body draws is moved.
    pub fn translate(&mut self, by: Vec2, body: impl FnOnce(&mut Painter)) {
        todo!()
    }

    /// What the body draws is larger or smaller around `middle`. Lines and text too, and they stay sharp.
    pub fn scale(&mut self, by: f32, middle: Vec2, body: impl FnOnce(&mut Painter)) {
        todo!()
    }

    /// What the body draws is turned clockwise around `middle`.
    pub fn rotate(&mut self, turns: f32, middle: Vec2, body: impl FnOnce(&mut Painter)) {
        todo!()
    }

    /// What the body draws is cut off outside `area`.
    pub fn clip(&mut self, area: Rect, how: Rounding, body: impl FnOnce(&mut Painter)) {
        todo!()
    }

    /// The colors of what the body draws are fainter, each on its own.
    pub fn fade(&mut self, opacity: f32, body: impl FnOnce(&mut Painter)) {
        todo!()
    }
}

impl Path {
    /// A rectangle with round corners, clockwise from the top left.
    pub fn round_rect(&mut self, r: Rect, c: Corners) {
        todo!()
    }
}
