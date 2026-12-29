//! Writes the arrays of a [`Scene`] over those of the last frame, and notices on the way whether anything differs.

use crate::*;

defaults! {
    /// Where painting is: how points become pixels, what cuts, and what's inherited.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Spot {
        /// Pixels per point and where point 0, 0 is, in the space of `xform`
        pub(crate) k: f32 = 1.0,
        pub(crate) tx: f32 = 0.0,
        pub(crate) ty: f32 = 0.0,
        pub(crate) xform: u32 = 0,
        /// Nothing outside this can be seen
        pub(crate) cut: Rect = Rect::DEFAULT,
        /// The GPU cuts there anyway, so `cut` only decides what to skip
        pub(crate) soft: bool = true,
        pub(crate) clip: u32 = 0,
        /// How many clips are behind `clip`, itself included
        pub(crate) depth: u32 = 0,
        /// Goes into the colors
        pub(crate) opacity: f32 = 1.0,
        /// Edges are where they are instead of on whole pixels
        pub(crate) moving: bool = false,
        /// The scale animates, so glyphs come in steps
        pub(crate) scaling: bool = false,
        pub(crate) fg: Color = WHITE,
        pub(crate) text_size: f32 = 14.0,
    }
}

impl Spot {
    #[inline]
    pub(crate) fn px(self, p: Vec2) -> Vec2 {
        todo!()
    }

    pub(crate) fn px_rect(self, r: Rect) -> Rect {
        todo!()
    }

    /// Bigger or smaller around `middle`, in points.
    pub(crate) fn grown(self, by: f32, middle: Vec2) -> Spot {
        todo!()
    }
}

/// A layer that's being written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenLayer {
    /// Its step
    pub(crate) at: usize,
    /// Where the layer itself goes
    pub(crate) spot: Spot,
    pub(crate) opacity: f32,
    pub(crate) blur: f32,
    /// How the blur grows, see [`Brush::growth`]
    pub(crate) by: u32,
    /// What the layer around it covers so far, and whether anything before differed
    pub(crate) around: Rect,
    pub(crate) changed: bool,
    /// Cut to this too, for pictures that are blurred up to their edge
    pub(crate) frame: Option<Clip>,
    /// Nothing outside of this is in it, so that a blur goes on past its edges as it is at them
    pub(crate) within: Option<Rect>,
}

impl OpenLayer {
    pub(crate) fn new(at: usize, spot: Spot, opacity: f32, blur: f32, by: u32, around: Rect, changed: bool) -> Self {
        Self { at, spot, opacity, blur, by, around, changed, frame: None, within: None }
    }
}

/// A canvas of this pass and the size it was drawn for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawnCanvas {
    pub(crate) node: u32,
    pub(crate) size: Vec2,
}

/// A node whose children are being painted.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenNode {
    pub(crate) node: u32,
    pub(crate) spot: Spot,
    pub(crate) hidden: bool,
    pub(crate) layered: bool,
}

/// Clips behind each other. The last of the 4 is kept for a plain rectangle.
pub(crate) const ROUND_CLIPS: u32 = 3;

/// What painting keeps from frame to frame, and the scene while it's written.
#[derive(Clone, Debug)]
pub struct Brush {
    pub(crate) scene: Scene,
    pub(crate) quads: u32,
    pub(crate) clips: u32,
    pub(crate) xforms: u32,
    pub(crate) data: u32,
    pub(crate) changed: bool,
    pub(crate) old_steps: Vec<Step>,
    /// The first quad that isn't in a step yet
    pub(crate) run: u32,
    pub(crate) window: Rect,
    /// The layers that are open, and what the last one covers
    pub(crate) layers: Vec<OpenLayer>,
    pub(crate) reach: Rect,
    /// The last ext of a box, since neighbors often look the same
    pub(crate) last_box: u32,
    pub(crate) last_cut: u32,
    /// Any transform differs from the last frame
    pub(crate) turned: bool,
    /// For [`Step::Begin`]
    pub(crate) next_keep: u64,
    pub(crate) atlas: Atlas,
    pub(crate) open: Vec<OpenNode>,
    pub(crate) glyphs: Vec<PlacedGlyph>,
    pub(crate) pieces: Vec<TextPiece>,
    pub(crate) boxes: Vec<Rect>,
    pub(crate) rects: Vec<Rect>,
    pub(crate) spots: Vec<Spot>,
    pub(crate) bands: Bands,
    pub(crate) points: Vec<Vec2>,
    pub(crate) parts: Vec<PathPart>,
    pub(crate) dashed: Vec<Vec2>,
    /// What [`Brush::paint_stack`] paints next, from the bottom
    pub(crate) stack: Vec<Layer>,
    pub(crate) pool: MarkPool,
    /// Goes with [`Ui::old_marks`], which are from the pass with this number
    pub(crate) old_pool: MarkPool,
    pub(crate) old_frame: u64,
    pub(crate) canvases: Vec<DrawnCanvas>,
    pub(crate) labels: Labels,
    pub(crate) icons: Icons,
}

impl Brush {
    pub(crate) fn new() -> Brush {
        todo!()
    }

    pub(crate) fn start(&mut self, w: u32, h: u32) {
        todo!()
    }

    pub(crate) fn end(&mut self) {
        todo!()
    }

    /// Appends an entry to [`Scene::data`].
    #[inline]
    pub(crate) fn put(&mut self, v: [f32; 4]) -> u32 {
        todo!()
    }

    pub(crate) fn put_clip(&mut self, c: Clip) -> u32 {
        todo!()
    }

    pub(crate) fn put_xform(&mut self, m: Affine) -> u32 {
        todo!()
    }

    #[inline]
    pub(crate) fn put_quad(&mut self, q: Quad) -> u32 {
        todo!()
    }

    /// The box around a rectangle once it's turned.
    pub(crate) fn on_window(&self, r: Rect, xform: u32) -> Rect {
        todo!()
    }
}

pub(crate) fn turned_box(r: Rect, a: f32, b: f32, c: f32, d: f32, tx: f32, ty: f32) -> Rect {
    todo!()
}

impl Brush {
    /// Makes a step of the quads since the last one.
    pub(crate) fn flush(&mut self) {
        todo!()
    }

    /// Keeps the quads since the last [`Brush::flush`] out of every step, for steps that name a quad themselves.
    pub(crate) fn aside(&mut self, step: Step) {
        todo!()
    }

    /// Opens a layer and returns where painting goes on inside it. The clips around it cut the finished layer, so nothing
    /// inside needs them, and a blur gets what's just outside too.
    pub(crate) fn begin_layer(&mut self, s: Spot, opacity: f32, blur: f32, by: u32) -> Spot {
        todo!()
    }

    pub(crate) fn end_layer(&mut self) {
        todo!()
    }
}

/// The whole pixels a rectangle touches.
pub(crate) fn whole_box(r: Rect) -> Rect {
    todo!()
}

/// Edges on whole pixels, so that neighbors meet and lines are sharp. What's there at all keeps at least one pixel.
#[inline]
pub(crate) fn snap_rect(r: Rect) -> Rect {
    todo!()
}

impl Brush {
    /// Everything after this is cut to `r`, in pixels.
    pub(crate) fn clip_to(&mut self, s: Spot, r: Rect, radii: Corners) -> Spot {
        todo!()
    }

    /// Everything after this is multiplied by a [`Clip`] of another kind. Behind three others it's left out.
    pub(crate) fn clip_by(&mut self, s: Spot, c: Clip) -> Spot {
        todo!()
    }

    /// The innermost clip that touches `r`, 0 if `r` is safely inside of all.
    #[inline]
    pub(crate) fn clip_of(&self, s: Spot, r: Rect) -> u32 {
        todo!()
    }

    /// `s.cut` as a clip on the GPU, for what can't be trimmed here.
    pub(crate) fn cut_clip(&mut self, s: Spot) -> u32 {
        todo!()
    }

    /// Turns everything after this around a point in pixels, clockwise.
    pub(crate) fn turn(&mut self, s: Spot, turns: f32, middle: Vec2) -> Spot {
        todo!()
    }

    pub(crate) fn clip_depth(&self, clip: u32) -> u32 {
        todo!()
    }
}

defaults! {
    /// How a box looks, in pixels.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct BoxLook {
        pub(crate) radii: Corners = Corners::DEFAULT,
        pub(crate) border: Edges = Edges::DEFAULT,
        pub(crate) border_color: Color = CLEAR,
        pub(crate) smooth: f32 = 0.0,
        pub(crate) fill: Color = CLEAR,
        /// Over `fill` when it isn't 0
        pub(crate) gradient: u32 = 0,
    }
}

impl Brush {
    /// A box, trimmed to what can be seen where that leaves its corners alone. Opacity is taken from `s`.
    pub(crate) fn rounded_box(&mut self, s: Spot, r: Rect, look: BoxLook) {
        todo!()
    }

    /// The rect, ext and clip of a box or image. Empty when nothing of it can be seen.
    pub(crate) fn boxed(&mut self, s: Spot, r: Rect, look: BoxLook) -> Quad {
        todo!()
    }

    pub(crate) fn box_ext(&mut self, c: Corners, e: Edges, color: Color, smooth: f32) -> u32 {
        todo!()
    }
}

#[inline]
pub(crate) fn same_entry(a: [f32; 4], b: [f32; 4]) -> bool {
    todo!()
}

/// Radii that fit, all made smaller by the same factor as CSS does it.
pub(crate) fn fit_radii(c: Corners, w: f32, h: f32) -> Corners {
    todo!()
}

/// The radii of a box `e` further in.
pub(crate) fn inner_radii(c: Corners, e: Edges) -> Corners {
    todo!()
}

pub(crate) fn inner_rect(r: Rect, e: Edges) -> Rect {
    todo!()
}

impl Brush {
    /// Something whose quad only covers it, so its rect can be trimmed freely.
    pub(crate) fn cover(&mut self, s: Spot, q: Quad) {
        todo!()
    }

    /// Something that depends on its quad's rect, so it needs a clip where it's cut.
    pub(crate) fn whole(&mut self, s: Spot, q: Quad) {
        todo!()
    }

    /// The shadow of the box `r`, in pixels. `inner` falls into the box instead of around it.
    pub(crate) fn shadow(&mut self, s: Spot, r: Rect, radii: Corners, shadow: Shadow, inner: bool) {
        todo!()
    }

    /// Writes a gradient over the box `r` in pixels and returns its place, 0 when it has no colors. `under` shows
    /// through where the gradient is clear, so one quad is enough for both.
    pub(crate) fn gradient(&mut self, g: Gradient, r: Rect, under: Color, opacity: f32) -> u32 {
        todo!()
    }
}
