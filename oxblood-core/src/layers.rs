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
    /// Makes layers for `paints` in a style, for this frame. The first is at the bottom. They lie on `bg`, `gradient` and
    /// `image` and under `border`, and follow `radius`, `corners` or `outline`, whichever the box has:
    /// ```ignore
    /// let glass = ui.paints(&[
    ///     Paint::Gradient(linear(t.accent, t.accent.alpha(0.6), 0.25)),
    ///     Paint::InnerShadow(shadow().color(WHITE.alpha(0.5)).y(1.0).blur(2.0)),
    ///     Paint::Shadow(shadow().color(t.accent).blur(40.0)),
    ///     Paint::Shadow(shadow().color(BLACK.alpha(0.4)).y(2.0).blur(4.0)),
    /// ]);
    /// ui.block(style().w(200.0).h(60.0).radius(14.0).paints(glass));
    /// ```
    /// They have the values of this frame. For ones that move take these from [`Ui::animate`] or [`Ui::animate_color`].
    pub fn paints(&mut self, list: &[Paint]) -> PaintsId {
        let from = self.paint_list.len() as u32;
        self.paint_list.extend_from_slice(list);
        PaintsId { from, to: self.paint_list.len() as u32 }
    }
}

impl PaintsId {
    pub(crate) fn is_empty(self) -> bool {
        self.from >= self.to
    }
}

impl Ui {
    pub(crate) fn paints_of(&self, p: PaintsId) -> &[Paint] {
        let end = (p.to as usize).min(self.paint_list.len());
        &self.paint_list[(p.from as usize).min(end)..end]
    }

    /// The layers of the last frame in this one.
    pub(crate) fn old_paints(&mut self, p: PaintsId) -> PaintsId {
        let from = self.paint_list.len() as u32;
        let end = (p.to as usize).min(self.old_paint_list.len());
        self.paint_list.extend_from_slice(&self.old_paint_list[(p.from as usize).min(end)..end]);
        PaintsId { from, to: self.paint_list.len() as u32 }
    }
}

impl Paint {
    pub(crate) fn is_around(self) -> bool {
        matches!(self, Paint::Shadow(_))
    }
}

/// How far shadows go beyond the shape, in points. 0 without any.
pub(crate) fn shadow_reach(paints: &[Paint]) -> f32 {
    let mut far = 0.0f32;
    for p in paints {
        if let Paint::Shadow(s) = p {
            far = far.max(s.reach());
        }
    }
    far
}

impl Shadow {
    pub(crate) fn reach(self) -> f32 {
        // A color that isn't set has no number there
        if self.color.a > 0.0 { (self.blur * 1.5 + self.spread + self.x.abs().max(self.y.abs())).max(0.0) } else { 0.0 }
    }
}

// How they're written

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
        if count == 1 {
            let first = first as usize;
            let [head, at, more] = [self.scene.data[first], self.scene.data[first + 1], self.scene.data[first + 2]];
            if head[1] == 0.0 && head[3] == 0.0 {
                if head[0] == SDF_BOX {
                    let radii = Corners { tl: more[0], tr: more[1], br: more[2], bl: more[3] };
                    return Form { radii, ..Form::new(around(vec2(at[0], at[1]), at[2], at[3])) };
                }
                if head[0] == SDF_CIRCLE || (head[0] == SDF_ELLIPSE && at[2] == at[3]) {
                    return Form { radii: corners(at[2]), ..Form::new(around(vec2(at[0], at[1]), at[2], at[2])) };
                }
            }
        }
        Form { first, count, ..Form::new(reach) }
    }

    /// Puts a layer on [`Brush::stack`], which [`Brush::paint_stack`] paints. `k` is pixels per point.
    pub(crate) fn stack_shadow(&mut self, k: f32, s: Shadow, inside: bool, sides: Edges) {
        if s.color.a > 0.0 {
            self.stack.push(Layer {
                color: s.color,
                by: vec2(s.x * k, s.y * k),
                sigma: (s.blur * 0.5 * k).max(0.0),
                spread: s.spread * k,
                sides,
                ..Layer::new(if inside { LayerKind::InnerShadow } else { LayerKind::Shadow })
            });
        }
    }

    pub(crate) fn stack_fill(&mut self, color: Color) {
        if color.a > 0.0 {
            self.stack.push(Layer { color, ..Layer::new(LayerKind::Fill) });
        }
    }

    pub(crate) fn stack_gradient(&mut self, gradient: Gradient, area: Rect) {
        if gradient.kind != GradientKind::None {
            self.stack.push(Layer { gradient, area, ..Layer::new(LayerKind::Fill) });
        }
    }

    pub(crate) fn stack_border(&mut self, color: Color, sides: Edges) {
        if color.a > 0.0 && sides != Edges::DEFAULT {
            self.stack.push(Layer { color, sides, ..Layer::new(LayerKind::Border) });
        }
    }

    /// Those around the shape, or those inside of it. `area` is what gradients go over, `sides` a border that covers the edge.
    pub(crate) fn stack_paints(&mut self, s: Spot, paints: &[Paint], outside: bool, area: Rect, sides: Edges) {
        for p in paints {
            if p.is_around() != outside {
                continue;
            }
            match *p {
                Paint::Fill(c) => self.stack_fill(c.or_else(s.fg)),
                Paint::Gradient(g) => self.stack_gradient(g, area),
                Paint::Shadow(shadow) => self.stack_shadow(s.k, shadow, false, Edges::DEFAULT),
                Paint::InnerShadow(shadow) => self.stack_shadow(s.k, shadow, true, sides),
                Paint::Border { width, color } => {
                    let w = width.max(0.0) * s.k;
                    self.stack_border(color.or_else(s.fg), Edges { l: w, t: w, r: w, b: w });
                }
            }
        }
    }

    /// What the layers on the stack can color of a shape in `reach`.
    pub(crate) fn stack_covers(&self, reach: Rect) -> Rect {
        let mut covers = Rect::DEFAULT;
        for l in &self.stack {
            let out = if l.kind == LayerKind::Shadow {
                reach.offset(l.by).inset(0.0 - l.spread - 3.0 * l.sigma - 1.0)
            } else {
                reach.inset(-1.0)
            };
            if out.w > 0.0 && out.h > 0.0 {
                covers = covers.union(out);
            }
        }
        covers
    }

    /// Paints what's on the stack as one quad, and empties it.
    pub(crate) fn paint_stack(&mut self, s: Spot, form: Form) {
        let covers = self.stack_covers(form.reach);
        if s.opacity < SEEN || !touches(covers, s.cut) {
            self.stack.clear();
            return;
        }
        // Gradients first, so that the layers are next to each other
        for i in 0..self.stack.len() {
            let Layer { gradient, area, .. } = self.stack[i];
            self.stack[i].at = self.gradient(gradient, area, CLEAR, 1.0);
        }
        let Rect { x, y, w, h } = form.reach;
        let c = form.radii;
        let at = self.put([form.smooth, form.first as f32, form.count as f32, 0.0]);
        self.put([x, y, w, h]);
        self.put([c.tl, c.tr, c.br, c.bl]);
        let first = self.data;
        for i in 0..self.stack.len() {
            let l = self.stack[i];
            let kind = match l.kind {
                LayerKind::Fill => 0.0,
                LayerKind::Shadow => 1.0,
                LayerKind::InnerShadow => 2.0,
                LayerKind::Border => 3.0,
            };
            self.put([kind, l.at as f32, 0.0, 0.0]);
            self.put([l.color.r, l.color.g, l.color.b, l.color.a]);
            self.put([l.by.x, l.by.y, l.sigma, l.spread]);
            self.put([l.sides.l, l.sides.t, l.sides.r, l.sides.b]);
        }
        let count = self.stack.len() as u32;
        self.stack.clear();
        let color = WHITE.alpha(s.opacity).pack();
        self.cover(s, Quad { color, shape: Shape::Layers, a: at, b: first, c: count, ..Quad::new(covers) });
    }
}

#[cfg(test)]
mod tests;
