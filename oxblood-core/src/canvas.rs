//! Drawing by hand: `ui.canvas(style().w(Len::Fill).h(120.0), |p| p.line(a, b, Ink::DEFAULT.color(t.accent).width(2.0)))`.
//! Also icons and images, which are nodes with one thing drawn in them.

mod paint;

use std::ops::Range;

use crate::*;

pub(crate) use paint::*;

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
pub struct Fill {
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
pub struct Stroke {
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
    // What follows is drawn moved, larger, turned or cut, until Pop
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
        pub(crate) text: String = String::new(),
    }
}

impl MarkPool {
    pub(crate) fn clear(&mut self) {
        self.gradients.clear();
        self.points.clear();
        self.ops.clear();
        self.sdf.clear();
        self.paints.clear();
        self.numbers.clear();
        self.text.clear();
    }

    /// Returns how many entries it took.
    fn put_numbers(&mut self, from: &[f32]) -> u32 {
        for four in from.chunks(4) {
            let mut v = [0.0; 4];
            v[..four.len()].copy_from_slice(four);
            self.numbers.push(v);
        }
        entries(from.len() as u32)
    }
}

/// How many entries of 4 it takes for as many numbers
pub(crate) fn entries(count: u32) -> u32 {
    count.div_ceil(4)
}

/// Where something is in the lists of a [`MarkPool`] or in [`Ui::marks`].
fn range_of(from: u32, to: u32) -> Range<usize> {
    from as usize..to as usize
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

/// A canvas whose body still has to run.
struct OpenCanvas {
    node: u32,
    size: Vec2,
    from: u32,
}

impl Ui {
    /// A node with something drawn by hand in it. The body runs when the app declares, with the size from the last layout,
    /// and once more before anything is shown when that turns out to be different. With [`Style::keep`] set to a version it
    /// only runs when the version or the size changed, which saves time when there's a lot to draw.
    pub fn canvas(&mut self, style: Style, body: impl FnOnce(&mut Painter)) {
        let (canvas, painter) = self.begin_canvas(style);
        if let Some(mut p) = painter {
            body(&mut p);
            self.marks = p.marks;
            self.brush.pool = p.pool;
            self.brush.icons = p.icons;
        }
        self.end_canvas(canvas);
    }

    /// No painter when the last drawing is still good. It holds the lists of the tree until the body is done.
    fn begin_canvas(&mut self, mut style: Style) -> (OpenCanvas, Option<Painter>) {
        if style.role == Role::None {
            style.role = Role::Canvas;
        }
        let points = |side: &Len| if let Len::Px(px) = *side { px } else { 0.0 };
        let guess = vec2(points(&style.w), points(&style.h));
        let keep = style.keep;
        let node = self.start(style);
        let last = self.kept[self.nodes[node as usize].kept as usize].drawn;
        let size = if last.size == Vec2::DEFAULT { guess } else { last.size };
        let canvas = OpenCanvas { node, size, from: self.marks.len() as u32 };
        if keep != 0 && last.keep == keep && last.size == size && last.frame == self.brush.old_frame {
            self.copy_marks(last.from, last.to);
            return (canvas, None);
        }
        let painter = Painter {
            size,
            theme: self.theme,
            now: self.now,
            marks: std::mem::take(&mut self.marks),
            pool: std::mem::take(&mut self.brush.pool),
            icons: std::mem::replace(&mut self.brush.icons, Icons::new()),
        };
        (canvas, Some(painter))
    }

    fn end_canvas(&mut self, canvas: OpenCanvas) {
        let node = &mut self.nodes[canvas.node as usize];
        node.marks_from = canvas.from;
        node.marks_to = self.marks.len() as u32;
        self.brush.canvases.push(DrawnCanvas { node: canvas.node, size: canvas.size });
        self.shut();
    }

    /// Draws an icon in the text color or `fg`: the text of an SVG path, its `d`, made for a `viewBox` of 24 x 24. It can
    /// have several parts, lines and colors too, see `icon.rs`. A little larger than the text around it when neither `w`
    /// nor `h` is set.
    pub fn icon(&mut self, svg: &str, style: Style) {
        self.icon_in(svg, ICON_VIEW, style);
    }

    /// The same for another `viewBox`.
    pub fn icon_in(&mut self, svg: &str, view: Rect, mut style: Style) {
        let side = (self.size_around(style.size) * 1.25).round();
        if matches!(style.w, Len::Fit) {
            style.w = Len::Px(if let Len::Px(h) = style.h { h * view.w / view.h } else { side });
        }
        if matches!(style.h, Len::Fit) {
            style.h = Len::Px(if let Len::Px(w) = style.w { w * view.h / view.w } else { side });
        }
        if style.role == Role::None {
            style.role = Role::Image;
        }
        let icon = self.brush.icons.find(svg);
        self.one_mark(style, Mark::Icon { icon, area: Rect::DEFAULT, view, color: NO_COLOR });
    }

    /// Shows a picture from [`Images::add`], see `fit`, `image_at` and `beyond` in [`Style`]. Without `w` and `h` a pixel of it
    /// is a point, and one of them is enough to keep its shape.
    pub fn image(&mut self, image: ImageId, mut style: Style) {
        let size = self.images.size(image);
        if size.x > 0.0 && size.y > 0.0 && !is_set(style.aspect) {
            match (&style.w, &style.h) {
                (Len::Fit, Len::Fit) => {
                    style.w = Len::Px(size.x);
                    style.h = Len::Px(size.y);
                }
                (Len::Fit, _) | (_, Len::Fit) => style.aspect = size.x / size.y,
                _ => {}
            }
        }
        if style.role == Role::None {
            style.role = Role::Image;
        }
        style.image = image;
        self.block(style);
    }

    fn one_mark(&mut self, style: Style, mark: Mark) {
        let n = self.start(style);
        let node = &mut self.nodes[n as usize];
        node.marks_from = self.marks.len() as u32;
        self.marks.push(mark);
        node.marks_to = self.marks.len() as u32;
        self.shut();
    }

    /// The text size where the next node goes.
    fn size_around(&self, own: f32) -> f32 {
        if is_set(own) {
            return own;
        }
        let mut sizes = self.open.iter().rev().map(|&i| self.nodes[i as usize].style.size);
        sizes.find(|&size| is_set(size)).unwrap_or(self.theme.size)
    }

    // Between frames

    /// Copies some of [`Ui::old_marks`] to the end of this frame's, for a canvas that's kept and for nodes that play their exit.
    pub(crate) fn copy_marks(&mut self, from: u32, to: u32) {
        let Brush { old_pool, pool, .. } = &mut self.brush;
        self.marks.extend(self.old_marks[range_of(from, to)].iter().map(|&mark| copied_mark(mark, old_pool, pool)));
    }
}

fn copied_fill(f: Fill, old: &MarkPool, new: &mut MarkPool) -> Fill {
    if f.gradient == 0 {
        return f;
    }
    new.gradients.push(old.gradients[f.gradient as usize - 1]);
    Fill { color: f.color, gradient: new.gradients.len() as u32 }
}

/// Appends a part of a list, and returns where it is now.
fn copied_range<T: Copy>(old: &[T], from: u32, to: u32, new: &mut Vec<T>) -> (u32, u32) {
    let at = new.len() as u32;
    new.extend_from_slice(&old[range_of(from, to)]);
    (at, new.len() as u32)
}

fn copied_mark(mut m: Mark, old: &MarkPool, new: &mut MarkPool) -> Mark {
    match &mut m {
        Mark::Box { fill, .. } | Mark::Line { fill, .. } | Mark::Arc { fill, .. } => {
            *fill = copied_fill(*fill, old, new)
        }
        Mark::Polyline { from, to, fill, .. } => {
            (*from, *to) = copied_range(&old.points, *from, *to, &mut new.points);
            *fill = copied_fill(*fill, old, new);
        }
        Mark::Path { from, to, fill, .. } => {
            (*from, *to) = copied_range(&old.ops, *from, *to, &mut new.ops);
            *fill = copied_fill(*fill, old, new);
        }
        Mark::Sdf { from, to, paints_from, paints_to, .. } => {
            (*from, *to) = copied_range(&old.sdf, *from, *to, &mut new.sdf);
            (*paints_from, *paints_to) = copied_range(&old.paints, *paints_from, *paints_to, &mut new.paints);
        }
        Mark::Text { from, to, .. } => {
            let start = new.text.len() as u32;
            new.text.push_str(&old.text[range_of(*from, *to)]);
            (*from, *to) = (start, new.text.len() as u32);
        }
        Mark::Shader { numbers, rows, count, .. } => {
            let end = *numbers + *rows + entries(*count);
            (*numbers, _) = copied_range(&old.numbers, *numbers, end, &mut new.numbers);
        }
        Mark::Shadow { .. }
        | Mark::Icon { .. }
        | Mark::Image { .. }
        | Mark::Translate { .. }
        | Mark::Scale { .. }
        | Mark::Rotate { .. }
        | Mark::Clip { .. }
        | Mark::Fade { .. }
        | Mark::Pop => {}
    }
    m
}

/// After layout: notes what canvases were drawn for, and asks for another pass when one got another size. What the
/// drawing says can change the size again, so after a few passes the rest waits for the next frame.
pub(crate) fn check_canvases(ui: &mut Ui) {
    let mut found = false;
    for c in &ui.brush.canvases {
        let node = &ui.nodes[c.node as usize];
        let size = vec2(node.rect.w, node.rect.h);
        let same = size == c.size;
        found |= !same;
        ui.kept[node.kept as usize].drawn = Drawn {
            size,
            // Marks for another size are no use
            keep: if same { node.style.keep } else { 0 },
            frame: ui.frame,
            from: node.marks_from,
            to: node.marks_to,
        };
    }
    if !found {
        return;
    }
    if ui.passes < MOST_PASSES {
        ui.again = true;
    } else {
        ui.awake = true;
    }
}

// What apps draw with

impl Ink {
    fn stroke(self) -> Stroke {
        Stroke {
            width: if self.width > 0.0 { self.width } else { 1.0 },
            cap: self.cap,
            dash: self.dash.max(0.0),
            space: or_else(self.space, self.dash).max(0.0),
        }
    }

    /// The border of a box has one color and no dashes, so any other outline is drawn as a path.
    fn needs_path(self) -> bool {
        self.width > 0.0 && (self.dash > 0.0 || self.gradient.kind != GradientKind::None)
    }
}

impl Painter {
    fn fill(&mut self, ink: Ink) -> Fill {
        if ink.gradient.kind == GradientKind::None {
            return Fill::new(ink.color);
        }
        self.pool.gradients.push(ink.gradient);
        Fill { color: ink.color, gradient: self.pool.gradients.len() as u32 }
    }

    pub fn rect(&mut self, area: Rect, ink: Ink) {
        let radii = fit_radii(ink.corners.unwrap_or_else(|| corners(ink.radius)), area.w, area.h);
        if ink.needs_path() {
            self.path(ink, |d| d.round_rect(area, radii));
            return;
        }
        let fill = self.fill(ink);
        self.marks.push(Mark::Box { area, radii, width: ink.width, fill, snap: ink.snap });
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, ink: Ink) {
        if ink.needs_path() {
            self.arc(center, radius, 0.0, 1.0, ink);
            return;
        }
        let fill = self.fill(ink);
        let area = around(center, radius, radius);
        self.marks.push(Mark::Box { area, radii: corners(radius), width: ink.width, fill, snap: false });
    }

    pub fn ellipse(&mut self, center: Vec2, radii: Vec2, ink: Ink) {
        self.path(ink, |d| {
            d.move_to(vec2(center.x + radii.x, center.y));
            push_arc(&mut d.ops, center, radii.x, radii.y, 0.0, 0.0, std::f32::consts::TAU);
            d.close();
        });
    }

    pub fn line(&mut self, from: Vec2, to: Vec2, ink: Ink) {
        let fill = self.fill(ink);
        self.marks.push(Mark::Line { from, to, stroke: ink.stroke(), fill, snap: ink.snap });
    }

    /// Lines from point to point, with round joints.
    pub fn polyline(&mut self, points: &[Vec2], ink: Ink) {
        self.push_polyline(points, false, ink);
    }

    /// The same and back to the first point. Fills it when `width` isn't set.
    pub fn polygon(&mut self, points: &[Vec2], ink: Ink) {
        if ink.width > 0.0 {
            self.push_polyline(points, true, ink);
            return;
        }
        self.path(ink, |d| {
            for (i, &at) in points.iter().enumerate() {
                if i == 0 {
                    d.move_to(at);
                } else {
                    d.line_to(at);
                }
            }
            d.close();
        });
    }

    fn push_polyline(&mut self, points: &[Vec2], closed: bool, ink: Ink) {
        if points.len() < 2 {
            return;
        }
        let from = self.pool.points.len() as u32;
        self.pool.points.extend_from_slice(points);
        let to = self.pool.points.len() as u32;
        let fill = self.fill(ink);
        self.marks.push(Mark::Polyline { from, to, closed, stroke: ink.stroke(), fill });
    }

    /// A cubic Bezier curve as a line.
    pub fn bezier(&mut self, from: Vec2, control1: Vec2, control2: Vec2, to: Vec2, ink: Ink) {
        self.path(Ink { width: ink.stroke().width, ..ink }, |d| {
            d.move_to(from);
            d.cubic_to(control1, control2, to);
        });
    }

    /// A part of a circle as a line. `start` and `sweep` are in turns, clockwise from the right.
    pub fn arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, ink: Ink) {
        let width = ink.stroke().width;
        if ink.dash > 0.0 {
            self.path(Ink { width, ..ink }, |d| d.arc(center, radius, start, sweep.clamp(-1.0, 1.0)));
            return;
        }
        let fill = self.fill(ink);
        self.push_arc_mark(center, radius, width, start, sweep, ink.cap == Cap::Round, fill);
    }

    /// A slice, filled to the middle.
    pub fn pie(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, ink: Ink) {
        let fill = self.fill(ink);
        self.push_arc_mark(center, radius, 0.0, start, sweep, false, fill);
    }

    /// The renderer wants a sweep from 0 to 1, so one that goes back starts at its other end.
    fn push_arc_mark(
        &mut self,
        center: Vec2,
        radius: f32,
        width: f32,
        start: f32,
        sweep: f32,
        round: bool,
        fill: Fill,
    ) {
        let start = if sweep < 0.0 { start + sweep } else { start };
        self.marks.push(Mark::Arc { center, radius, width, start, sweep: sweep.abs().min(1.0), round, fill });
    }

    /// An outline made in the body, filled unless `width` is set.
    pub fn path(&mut self, ink: Ink, body: impl FnOnce(&mut Path)) {
        let from = self.pool.ops.len() as u32;
        let mut d = Path { ops: std::mem::take(&mut self.pool.ops) };
        body(&mut d);
        self.pool.ops = d.ops;
        self.push_path(from, ink);
    }

    /// Draws the operations from `from` on.
    fn push_path(&mut self, from: u32, ink: Ink) {
        let to = self.pool.ops.len() as u32;
        if to == from {
            return;
        }
        let fill = self.fill(ink);
        let stroke = Stroke { width: ink.width, ..ink.stroke() };
        self.marks.push(Mark::Path { from, to, stroke, even_odd: ink.even_odd, fill });
    }

    /// An icon as in [`Ui::icon`], as large as fits into `area`.
    pub fn icon(&mut self, svg: &str, area: Rect, ink: IconInk) {
        let icon = self.icons.find(svg);
        self.marks.push(Mark::Icon { icon, area, view: ink.view, color: ink.color });
    }

    /// Text that only wraps at newlines, each line aligned to `at`.
    pub fn text(&mut self, at: Vec2, text: &str, ink: TextInk) {
        let from = self.pool.text.len() as u32;
        self.pool.text.push_str(text);
        self.marks.push(Mark::Text { from, to: self.pool.text.len() as u32, at, ink });
    }

    /// A picture from [`Images::add`].
    pub fn image(&mut self, image: ImageId, area: Rect, ink: ImageInk) {
        self.marks.push(Mark::Image { image, area, ink });
    }

    pub fn shadow(&mut self, area: Rect, radius: f32, shadow: Shadow) {
        let radii = fit_radii(corners(radius), area.w, area.h);
        self.marks.push(Mark::Shadow { area, radii, shadow, inner: false });
    }

    /// A shadow that falls into the box from its edges.
    pub fn inner_shadow(&mut self, area: Rect, radius: f32, shadow: Shadow) {
        let radii = fit_radii(corners(radius), area.w, area.h);
        self.marks.push(Mark::Shadow { area, radii, shadow, inner: true });
    }

    /// Shapes that melt into each other or cut each other, all in one color or gradient:
    /// ```ignore
    /// p.sdf(Ink::DEFAULT.color(t.accent), |s| {
    ///     s.circle(a, 20.0, SdfJoin::DEFAULT);
    ///     s.join_box(r, 4.0, SdfJoin::DEFAULT.smooth(8.0));
    /// });
    /// ```
    pub fn sdf(&mut self, ink: Ink, body: impl FnOnce(&mut Sdf)) {
        let paint = if ink.gradient.kind == GradientKind::None {
            Paint::Fill(ink.color)
        } else {
            Paint::Gradient(ink.gradient)
        };
        self.paint(&[paint], body);
    }

    /// Shapes as in [`Painter::sdf`] in any number of layers, the first at the bottom, with shadows around and inside of them:
    /// ```ignore
    /// let light = shadow().color(WHITE.alpha(0.4)).y(2.0).blur(4.0);
    /// let glow = shadow().color(t.accent).blur(30.0);
    /// p.paint(&[Paint::Fill(t.accent), Paint::InnerShadow(light), Paint::Shadow(glow)], |s| {
    ///     s.arc(middle, 60.0, -0.25, part, 14.0, SdfJoin::DEFAULT);
    /// });
    /// ```
    pub fn paint(&mut self, paints: &[Paint], body: impl FnOnce(&mut Sdf)) {
        let mut s = Sdf::DEFAULT;
        body(&mut s);
        self.push_sdf(paints, &s.ops);
    }

    fn push_sdf(&mut self, paints: &[Paint], ops: &[OutlineOp]) {
        if ops.is_empty() {
            return;
        }
        let from = self.pool.sdf.len() as u32;
        let mut area = Rect::DEFAULT;
        let swell = sdf_swell(ops);
        for &o in ops {
            let op = o.at(rect(0.0, 0.0, self.size.x, self.size.y));
            area = area.union(sdf_reach(op, swell));
            self.pool.sdf.push(op);
        }
        if area.is_empty() {
            return;
        }
        let to = self.pool.sdf.len() as u32;
        let paints_from = self.pool.paints.len() as u32;
        self.pool.paints.extend_from_slice(paints);
        let paints_to = self.pool.paints.len() as u32;
        self.marks.push(Mark::Sdf { from, to, area, swell, paints_from, paints_to });
    }

    /// Fills a rectangle with an app's own shader. `numbers` are those of its `struct Params`, the missing ones are 0. It reads
    /// `values`, a list of any length, with `value(i)`, and with [`ShaderInk::behind`] what's painted under it with
    /// `behind(p, at)`.
    pub fn shader(&mut self, shader: ShaderId, area: Rect, numbers: &[f32], values: &[f32], ink: ShaderInk) {
        let at = self.pool.numbers.len() as u32;
        let rows = self.pool.put_numbers(numbers);
        self.pool.put_numbers(values);
        self.marks.push(Mark::Shader { shader, area, numbers: at, rows, count: values.len() as u32, ink });
    }

    /// What the body draws is moved.
    pub fn translate(&mut self, by: Vec2, body: impl FnOnce(&mut Painter)) {
        self.scope(Mark::Translate { by }, body);
    }

    /// What the body draws is larger or smaller around `middle`. Lines and text too, and they stay sharp.
    pub fn scale(&mut self, by: f32, middle: Vec2, body: impl FnOnce(&mut Painter)) {
        self.scope(Mark::Scale { by, middle }, body);
    }

    /// What the body draws is turned clockwise around `middle`.
    pub fn rotate(&mut self, turns: f32, middle: Vec2, body: impl FnOnce(&mut Painter)) {
        self.scope(Mark::Rotate { turns, middle }, body);
    }

    /// What the body draws is cut off outside `area`.
    pub fn clip(&mut self, area: Rect, how: Rounding, body: impl FnOnce(&mut Painter)) {
        let radii = fit_radii(how.corners.unwrap_or_else(|| corners(how.radius)), area.w, area.h);
        self.scope(Mark::Clip { area, radii }, body);
    }

    /// The colors of what the body draws are fainter, each on its own.
    pub fn fade(&mut self, opacity: f32, body: impl FnOnce(&mut Painter)) {
        self.scope(Mark::Fade { opacity }, body);
    }

    fn scope(&mut self, start: Mark, body: impl FnOnce(&mut Painter)) {
        self.marks.push(start);
        body(self);
        self.marks.push(Mark::Pop);
    }
}

impl Path {
    /// A rectangle with round corners, clockwise from the top left.
    pub fn round_rect(&mut self, r: Rect, c: Corners) {
        // How far control points are from the corner to look like a circle
        let k = 1.0 - 0.5522848f32;
        let e = r.right();
        let b = r.bottom();
        self.move_to(vec2(r.x + c.tl, r.y));
        self.line_to(vec2(e - c.tr, r.y));
        if c.tr > 0.0 {
            self.cubic_to(vec2(e - c.tr * k, r.y), vec2(e, r.y + c.tr * k), vec2(e, r.y + c.tr));
        }
        self.line_to(vec2(e, b - c.br));
        if c.br > 0.0 {
            self.cubic_to(vec2(e, b - c.br * k), vec2(e - c.br * k, b), vec2(e - c.br, b));
        }
        self.line_to(vec2(r.x + c.bl, b));
        if c.bl > 0.0 {
            self.cubic_to(vec2(r.x + c.bl * k, b), vec2(r.x, b - c.bl * k), vec2(r.x, b - c.bl));
        }
        self.line_to(vec2(r.x, r.y + c.tl));
        if c.tl > 0.0 {
            self.cubic_to(vec2(r.x, r.y + c.tl * k), vec2(r.x + c.tl * k, r.y), vec2(r.x + c.tl, r.y));
        }
        self.close();
    }
}

#[cfg(test)]
mod tests;
