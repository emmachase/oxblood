//! Shapes painted in layers: any number of fills, gradients and shadows on one box, outline or drawing. The GPU puts them
//! together inside of the shape before its edge cuts them, so the edge is as clean as with one layer, and a shape that
//! fades does so as one.

use crate::*;

/// One layer of a shape, see [`Ui::paints`] and [`Painter::paint`]. What's inside of the shape and what's around it never
/// mix, so shadows can be anywhere among the others.
#[derive(Clone, Copy, Debug)]
pub enum Paint {
    /// The text color when it isn't set
    Fill(Color),
    /// Over the box, or for a drawing over the shape itself
    Gradient(Gradient),
    /// Around the shape and never under it, so one that's see-through doesn't show it
    Shadow(Shadow),
    /// Falls into the shape from its edges
    InnerShadow(Shadow),
    /// Inside, along the edge
    Border { width: f32, color: Color },
}

defaults! {
    /// From [`Ui::paints`], valid until the end of the frame.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct PaintsId {
        pub(crate) from: u32 = 0,
        pub(crate) to: u32 = 0,
    }
}

impl Ui {
    /// Makes layers for `paints:` in a style, for this frame. The first is at the bottom. They lie on `bg`, `gradient` and
    /// `image` and under `border`, and follow `radius`, `corners` or `outline`, whichever the box has:
    /// ```ignore
    /// let glass = ui.paints([
    ///     .Gradient(sp.linear(t.accent, t.accent.alpha(0.6))),
    ///     .InnerShadow(.{ color: sp.WHITE.alpha(0.5), y: 1.0, blur: 2.0 }),
    ///     .Shadow(.{ color: t.accent, blur: 40.0 }),
    ///     .Shadow(.{ color: sp.BLACK.alpha(0.4), y: 2.0, blur: 4.0 }),
    /// ])
    /// ui.block(w: .Px(200.0), h: .Px(60.0), radius: 14.0, paints: glass)
    /// ```
    /// They have the values of this frame. For ones that move take these from [`Ui::animate`] or [`Ui::animate_color`].
    pub fn paints(&mut self, list: &[Paint]) -> PaintsId {
        todo!()
    }
}

impl PaintsId {
    pub(crate) fn is_empty(self) -> bool {
        todo!()
    }
}

impl Ui {
    pub(crate) fn paints_of(&self, p: PaintsId) -> Vec<Paint> {
        todo!()
    }

    /// The layers of the last frame in this one.
    pub(crate) fn old_paints(&mut self, p: PaintsId) -> PaintsId {
        todo!()
    }
}

impl Paint {
    pub(crate) fn is_around(self) -> bool {
        todo!()
    }
}

/// How far shadows go beyond the shape, in points. 0 without any.
pub(crate) fn shadow_reach(paints: &[Paint]) -> f32 {
    todo!()
}

impl Shadow {
    pub(crate) fn reach(self) -> f32 {
        todo!()
    }
}

/// The kinds of [`Shape::Layers`]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayerKind {
    Fill,
    Shadow,
    InnerShadow,
    Border,
}

/// A layer in pixels, before it's written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layer {
    pub(crate) kind: LayerKind,
    pub(crate) color: Color,
    /// Instead of `color`, over `area`
    pub(crate) gradient: Gradient,
    pub(crate) area: Rect,
    pub(crate) by: Vec2,
    pub(crate) sigma: f32,
    pub(crate) spread: f32,
    /// Widths of a border. For a shadow inside, how far in the edge is that it falls from.
    pub(crate) sides: Edges,
    /// Where the gradient was written, 0 without one
    pub(crate) at: u32,
}

impl Layer {
    pub(crate) fn new(kind: LayerKind) -> Self {
        Self {
            kind,
            color: CLEAR,
            gradient: Gradient::DEFAULT,
            area: Rect::DEFAULT,
            by: Vec2::DEFAULT,
            sigma: 0.0,
            spread: 0.0,
            sides: Edges::DEFAULT,
            at: 0,
        }
    }
}

/// The shape that layers are painted in, in pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Form {
    /// Which operations it's made of. A rounded box when `count` is 0.
    pub(crate) first: u32,
    pub(crate) count: u32,
    /// The box, or what covers all of the operations
    pub(crate) reach: Rect,
    pub(crate) radii: Corners,
    pub(crate) smooth: f32,
}

impl Form {
    pub(crate) fn new(reach: Rect) -> Self {
        Self { first: 0, count: 0, reach, radii: Corners::DEFAULT, smooth: 0.0 }
    }
}

impl Brush {
    /// Operations that are written already. A single box or circle becomes a rounded box, whose shadows are exact.
    pub(crate) fn form_of(&self, first: u32, count: u32, reach: Rect) -> Form {
        todo!()
    }

    /// Puts a layer on [`Brush::stack`], which [`Brush::paint_stack`] paints. `k` is pixels per point.
    pub(crate) fn stack_shadow(&mut self, k: f32, s: Shadow, inside: bool, sides: Edges) {
        todo!()
    }

    pub(crate) fn stack_fill(&mut self, color: Color) {
        todo!()
    }

    pub(crate) fn stack_gradient(&mut self, gradient: Gradient, area: Rect) {
        todo!()
    }

    pub(crate) fn stack_border(&mut self, color: Color, sides: Edges) {
        todo!()
    }

    /// Those around the shape, or those inside of it. `area` is what gradients go over, `sides` a border that covers the edge.
    pub(crate) fn stack_paints(&mut self, s: Spot, paints: &[Paint], outside: bool, area: Rect, sides: Edges) {
        todo!()
    }

    /// What the layers on the stack can color of a shape in `reach`.
    pub(crate) fn stack_covers(&self, reach: Rect) -> Rect {
        todo!()
    }

    /// Paints what's on the stack as one quad, and empties it.
    pub(crate) fn paint_stack(&mut self, s: Spot, form: Form) {
        todo!()
    }
}
