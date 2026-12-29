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
        vec2(p.x * self.k + self.tx, p.y * self.k + self.ty)
    }

    pub(crate) fn px_rect(self, r: Rect) -> Rect {
        rect(r.x * self.k + self.tx, r.y * self.k + self.ty, r.w * self.k, r.h * self.k)
    }

    /// Bigger or smaller around `middle`, in points.
    pub(crate) fn grown(self, by: f32, middle: Vec2) -> Spot {
        Spot {
            k: self.k * by,
            tx: self.tx + middle.x * self.k * (1.0 - by),
            ty: self.ty + middle.y * self.k * (1.0 - by),
            ..self
        }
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
    /// How much of the arrays in `scene` is written, the rest is from the last frame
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
    /// What canvases drew in this pass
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
        Brush {
            scene: Scene::DEFAULT,
            quads: 0,
            clips: 0,
            xforms: 0,
            data: 0,
            changed: false,
            old_steps: Vec::new(),
            run: 0,
            window: Rect::DEFAULT,
            layers: Vec::new(),
            reach: Rect::DEFAULT,
            last_box: 0,
            last_cut: 0,
            turned: false,
            next_keep: 1,
            atlas: Atlas::DEFAULT,
            open: Vec::new(),
            glyphs: Vec::new(),
            pieces: Vec::new(),
            boxes: Vec::new(),
            rects: Vec::new(),
            spots: Vec::new(),
            bands: Bands::DEFAULT,
            points: Vec::new(),
            parts: Vec::new(),
            dashed: Vec::new(),
            stack: Vec::new(),
            pool: MarkPool::DEFAULT,
            old_pool: MarkPool::DEFAULT,
            old_frame: 0,
            canvases: Vec::new(),
            labels: Labels::new(),
            icons: Icons::new(),
        }
    }

    pub(crate) fn start(&mut self, w: u32, h: u32) {
        if self.scene.w != w || self.scene.h != h {
            self.changed = true;
        }
        self.scene.w = w;
        self.scene.h = h;
        self.quads = 0;
        self.clips = 0;
        self.xforms = 0;
        self.data = 0;
        self.run = 0;
        self.layers.clear();
        self.open.clear();
        self.turned = false;
        self.reach = Rect::DEFAULT;
        self.last_box = 0;
        self.last_cut = 0;
        self.window = rect(0.0, 0.0, w as f32, h as f32);
        std::mem::swap(&mut self.old_steps, &mut self.scene.steps);
        self.scene.steps.clear();
        self.atlas.now += 1;
        self.atlas.patches.clear();
        // Entry 0 means none
        self.put([0.0; 4]);
        self.put_clip(Clip::new(Rect::DEFAULT));
        self.put_xform(Affine::DEFAULT);
    }

    pub(crate) fn end(&mut self) {
        self.flush();
        let (quads, clips) = (self.quads as usize, self.clips as usize);
        let (xforms, data) = (self.xforms as usize, self.data as usize);
        let scene = &mut self.scene;
        self.changed = self.changed
            || scene.quads.len() != quads
            || scene.clips.len() != clips
            || scene.xforms.len() != xforms
            || scene.data.len() != data
            || scene.steps != self.old_steps;
        scene.quads.truncate(quads);
        scene.clips.truncate(clips);
        scene.xforms.truncate(xforms);
        scene.data.truncate(data);
        // Those that weren't sent yet stay in front
        scene.atlas.append(&mut self.atlas.patches);
        scene.same = scene.same && !self.changed && scene.atlas.is_empty() && scene.images.is_empty();
        self.changed = false;
    }

    /// Appends an entry to [`Scene::data`].
    #[inline]
    pub(crate) fn put(&mut self, v: [f32; 4]) -> u32 {
        let i = self.data;
        self.data += 1;
        match self.scene.data.get_mut(i as usize) {
            Some(old) => {
                if *old != v {
                    *old = v;
                    self.changed = true;
                }
            }
            None => {
                self.scene.data.push(v);
                self.changed = true;
            }
        }
        i
    }

    pub(crate) fn put_clip(&mut self, c: Clip) -> u32 {
        let i = self.clips;
        self.clips += 1;
        match self.scene.clips.get_mut(i as usize) {
            Some(old) => {
                if old.rect != c.rect
                    || old.radii != c.radii
                    || old.parent != c.parent
                    || old.xform != c.xform
                    || old.kind != c.kind
                    || old.data != c.data
                {
                    *old = c;
                    self.changed = true;
                }
            }
            None => {
                self.scene.clips.push(c);
                self.changed = true;
            }
        }
        i
    }

    pub(crate) fn put_xform(&mut self, m: Affine) -> u32 {
        let i = self.xforms;
        self.xforms += 1;
        match self.scene.xforms.get_mut(i as usize) {
            Some(old) => {
                if old.a != m.a || old.b != m.b || old.c != m.c || old.d != m.d || old.tx != m.tx || old.ty != m.ty {
                    *old = m;
                    self.changed = true;
                    self.turned = true;
                }
            }
            None => {
                self.scene.xforms.push(m);
                self.changed = true;
                self.turned = true;
            }
        }
        i
    }

    #[inline]
    pub(crate) fn put_quad(&mut self, q: Quad) -> u32 {
        let i = self.quads;
        self.quads += 1;
        match self.scene.quads.get_mut(i as usize) {
            Some(old) => {
                if old.rect != q.rect
                    || old.color != q.color
                    || old.shape != q.shape
                    || old.clip != q.clip
                    || old.xform != q.xform
                    || old.a != q.a
                    || old.b != q.b
                    || old.c != q.c
                    || old.flags != q.flags
                {
                    *old = q;
                    self.changed = true;
                }
            }
            None => {
                self.scene.quads.push(q);
                self.changed = true;
            }
        }
        if !self.layers.is_empty() {
            self.reach = self.reach.union(self.on_window(q.rect, q.xform));
        }
        i
    }

    /// The box around a rectangle once it's turned.
    pub(crate) fn on_window(&self, r: Rect, xform: u32) -> Rect {
        if xform == 0 {
            return r;
        }
        let m = &self.scene.xforms[xform as usize];
        turned_box(r, m.a, m.b, m.c, m.d, m.tx, m.ty)
    }
}

pub(crate) fn turned_box(r: Rect, a: f32, b: f32, c: f32, d: f32, tx: f32, ty: f32) -> Rect {
    let w = r.w.abs() * 0.5;
    let h = r.h.abs() * 0.5;
    let mx = r.x + w;
    let my = r.y + h;
    let half_w = a.abs() * w + c.abs() * h;
    let half_h = b.abs() * w + d.abs() * h;
    rect(a * mx + c * my + tx - half_w, b * mx + d * my + ty - half_h, half_w * 2.0, half_h * 2.0)
}

impl Brush {
    /// Makes a step of the quads since the last one.
    pub(crate) fn flush(&mut self) {
        if self.quads > self.run {
            self.scene.steps.push(Step::Quads { first: self.run, count: self.quads - self.run });
        }
        self.run = self.quads;
    }

    /// Keeps the quads since the last [`Brush::flush`] out of every step, for steps that name a quad themselves.
    pub(crate) fn aside(&mut self, step: Step) {
        self.scene.steps.push(step);
        self.run = self.quads;
    }

    /// Opens a layer and returns where painting goes on inside it. The clips around it cut the finished layer, so nothing
    /// inside needs them, and a blur gets what's just outside too.
    pub(crate) fn begin_layer(&mut self, s: Spot, opacity: f32, blur: f32, by: u32) -> Spot {
        self.flush();
        self.layers.push(OpenLayer::new(self.scene.steps.len(), s, opacity, blur, by, self.reach, self.changed));
        self.scene.steps.push(Step::Begin { bounds: Rect::DEFAULT, opacity, blur, clip: 0, keep: 0, by: 0 });
        self.reach = Rect::DEFAULT;
        // To know whether what's inside differs, it can't share anything with what came before
        self.changed = false;
        self.last_box = 0;
        self.last_cut = 0;
        Spot { cut: s.cut.inset(-3.0 * blur), soft: true, clip: 0, depth: 0, opacity: 1.0, ..s }
    }

    pub(crate) fn end_layer(&mut self) {
        self.flush();
        let Some(l) = self.layers.pop() else { return };
        let s = l.spot;
        let room = 3.0 * l.blur;
        let mut bounds = whole_box(self.reach.inset(0.0 - room)).intersect(self.window);
        if s.xform == 0 {
            bounds = bounds.intersect(whole_box(s.cut.inset(0.0 - room)));
        }
        if let Some(r) = l.within {
            bounds = bounds.intersect(snap_rect(r));
        }
        if self.scene.steps.len() == l.at + 1 || bounds.is_empty() {
            self.scene.steps.truncate(l.at);
            self.changed = self.changed || l.changed;
            self.reach = l.around;
            return;
        }
        self.last_box = 0;
        self.last_cut = 0;
        self.scene.steps.push(Step::End);
        // The same as in the last frame, whatever happens to the layer as a whole
        let mut kept = 0;
        let count = self.scene.steps.len();
        if !self.changed
            && !(self.turned && s.xform != 0)
            && self.atlas.patches.is_empty()
            && self.scene.images.is_empty()
            && self.old_steps.len() >= count
            && self.scene.steps[l.at + 1..] == self.old_steps[l.at + 1..count]
            && let Step::Begin { bounds: before, keep, .. } = self.old_steps[l.at]
            && before == bounds
        {
            kept = keep;
        }
        if kept == 0 {
            kept = self.next_keep;
            self.next_keep += 1;
            self.changed = true;
        }
        self.changed = self.changed || l.changed;
        let mut clip = if s.xform == 0 && (s.soft || bounds.intersect(s.cut) == bounds) {
            self.clip_of(s, bounds)
        } else if s.soft {
            s.clip
        } else {
            self.cut_clip(s)
        };
        if let Some(c) = l.frame {
            clip = self.put_clip(Clip { parent: clip, ..c });
        }
        self.scene.steps[l.at] = Step::Begin { bounds, opacity: l.opacity, blur: l.blur, clip, keep: kept, by: l.by };
        self.reach = l.around.union(bounds);
    }
}

/// The whole pixels a rectangle touches.
pub(crate) fn whole_box(r: Rect) -> Rect {
    let x = r.x.floor();
    let y = r.y.floor();
    rect(x, y, r.right().ceil() - x, r.bottom().ceil() - y)
}

/// Edges on whole pixels, so that neighbors meet and lines are sharp. What's there at all keeps at least one pixel.
#[inline]
pub(crate) fn snap_rect(r: Rect) -> Rect {
    let x = r.x.round();
    let y = r.y.round();
    let w = (r.x + r.w).round() - x;
    let h = (r.y + r.h).round() - y;
    rect(x, y, if r.w > 0.0 { w.max(1.0) } else { 0.0 }, if r.h > 0.0 { h.max(1.0) } else { 0.0 })
}

impl Brush {
    /// Everything after this is cut to `r`, in pixels.
    pub(crate) fn clip_to(&mut self, s: Spot, r: Rect, radii: Corners) -> Spot {
        let mut out = Spot { cut: s.cut.intersect(r), soft: false, ..s };
        if s.depth < ROUND_CLIPS && !out.cut.is_empty() && largest(radii) > 0.0 {
            out.clip = self.put_clip(Clip { radii, parent: s.clip, xform: s.xform, ..Clip::new(r) });
            out.depth += 1;
        }
        out
    }

    /// Everything after this is multiplied by a [`Clip`] of another kind. Behind three others it's left out.
    pub(crate) fn clip_by(&mut self, s: Spot, c: Clip) -> Spot {
        if s.depth >= ROUND_CLIPS {
            return s;
        }
        let clip = self.put_clip(Clip { parent: s.clip, xform: s.xform, ..c });
        Spot { clip, depth: s.depth + 1, ..s }
    }

    /// The innermost clip that touches `r`, 0 if `r` is safely inside of all.
    #[inline]
    pub(crate) fn clip_of(&self, s: Spot, r: Rect) -> u32 {
        let mut i = s.clip;
        while i != 0 {
            let c = &self.scene.clips[i as usize];
            if c.xform != s.xform || !clip_spares(c, r) {
                return i;
            }
            i = c.parent;
        }
        0
    }

    /// `s.cut` as a clip on the GPU, for what can't be trimmed here.
    pub(crate) fn cut_clip(&mut self, s: Spot) -> u32 {
        if s.depth > ROUND_CLIPS {
            return s.clip;
        }
        if self.last_cut != 0 {
            let old = &self.scene.clips[self.last_cut as usize];
            if old.rect == s.cut && old.parent == s.clip && old.xform == s.xform {
                return self.last_cut;
            }
        }
        self.last_cut = self.put_clip(Clip { parent: s.clip, xform: s.xform, ..Clip::new(s.cut) });
        self.last_cut
    }

    /// Turns everything after this around a point in pixels, clockwise.
    pub(crate) fn turn(&mut self, s: Spot, turns: f32, middle: Vec2) -> Spot {
        let part = turns - turns.floor();
        if part == 0.0 {
            return s;
        }
        let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
        let mut out = s;
        if !s.soft {
            out.clip = self.cut_clip(s);
            out.depth = self.clip_depth(out.clip);
        }
        let tx = middle.x - cos * middle.x + sin * middle.y;
        let ty = middle.y - sin * middle.x - cos * middle.y;
        let p = &self.scene.xforms[s.xform as usize];
        let mut m = Affine {
            a: p.a * cos + p.c * sin,
            b: p.b * cos + p.d * sin,
            c: p.c * cos - p.a * sin,
            d: p.d * cos - p.b * sin,
            tx: p.a * tx + p.c * ty + p.tx,
            ty: p.b * tx + p.d * ty + p.ty,
            ..Affine::DEFAULT
        };
        let det = m.a * m.d - m.b * m.c;
        m.ia = m.d / det;
        m.ib = (0.0 - m.b) / det;
        m.ic = (0.0 - m.c) / det;
        m.id = m.a / det;
        out.xform = self.put_xform(m);
        // What can be seen, turned back: x = cos (x' - tx) + sin (y' - ty)
        out.cut = turned_box(s.cut, cos, 0.0 - sin, sin, cos, 0.0 - cos * tx - sin * ty, sin * tx - cos * ty);
        out.soft = true;
        out
    }

    pub(crate) fn clip_depth(&self, clip: u32) -> u32 {
        let mut n = 0;
        let mut i = clip;
        while i != 0 {
            n += 1;
            i = self.scene.clips[i as usize].parent;
        }
        n
    }
}

fn largest(c: Corners) -> f32 {
    c.tl.max(c.tr).max(c.br).max(c.bl)
}

/// The clip leaves `r` as it is.
fn clip_spares(c: &Clip, r: Rect) -> bool {
    match c.kind {
        ClipKind::Box => inside_rounded(c, r),
        ClipKind::Fade => {
            let e = c.radii;
            let clear = rect(c.rect.x + e.tl, c.rect.y + e.tr, c.rect.w - e.tl - e.br, c.rect.h - e.tr - e.bl);
            r.x >= clear.x && r.y >= clear.y && r.right() <= clear.right() && r.bottom() <= clear.bottom()
        }
        ClipKind::Mask | ClipKind::Sdf => false,
    }
}

fn inside_rounded(c: &Clip, r: Rect) -> bool {
    let l = r.x - c.rect.x;
    let t = r.y - c.rect.y;
    let e = c.rect.right() - r.right();
    let b = c.rect.bottom() - r.bottom();
    if l < 0.0 || t < 0.0 || e < 0.0 || b < 0.0 {
        return false;
    }
    let radius = largest(c.radii);
    // Clear of the corners in one direction, or inside the square that a round corner leaves
    let x = l.min(e);
    let y = t.min(b);
    x >= radius || y >= radius || x.min(y) >= radius * 0.29290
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
        let mut q = self.boxed(s, r, look);
        if q.rect.w <= 0.0 {
            return;
        }
        if q.a == 0 && look.gradient == 0 && look.fill.a <= 0.0 {
            return;
        }
        q.b = look.gradient;
        q.color = if look.gradient != 0 { 0xffff_ffff } else { look.fill.alpha(s.opacity).pack() };
        self.put_quad(q);
    }

    /// The rect, ext and clip of a box or image. Empty when nothing of it can be seen.
    pub(crate) fn boxed(&mut self, s: Spot, r: Rect, look: BoxLook) -> Quad {
        let shown = r.intersect(s.cut);
        if shown.is_empty() {
            return Quad::new(Rect::DEFAULT);
        }
        let mut e = if look.border_color.a > 0.0 { look.border } else { Edges::DEFAULT };
        let mut c = look.radii;
        let mut area = r;
        let mut clip = 0;
        if !s.soft && shown != r {
            // Corners reach further along the sides when they are smooth
            let far = 1.0 + look.smooth;
            let l = shown.x - r.x;
            let t = shown.y - r.y;
            let right = r.right() - shown.right();
            let bottom = r.bottom() - shown.bottom();
            let fits = (l <= 0.0 || l >= e.l.max(c.tl.max(c.bl) * far))
                && (t <= 0.0 || t >= e.t.max(c.tl.max(c.tr) * far))
                && (right <= 0.0 || right >= e.r.max(c.tr.max(c.br) * far))
                && (bottom <= 0.0 || bottom >= e.b.max(c.bl.max(c.br) * far));
            // And those that stay have to fit into the half of what's left where the GPU looks for them
            let kept_l = if l > 0.0 { 0.0 } else { c.tl.max(c.bl) };
            let kept_r = if right > 0.0 { 0.0 } else { c.tr.max(c.br) };
            let kept_t = if t > 0.0 { 0.0 } else { c.tl.max(c.tr) };
            let kept_b = if bottom > 0.0 { 0.0 } else { c.bl.max(c.br) };
            let whole = (shown.w == r.w || shown.w >= kept_l.max(kept_r) * far * 2.0)
                && (shown.h == r.h || shown.h >= kept_t.max(kept_b) * far * 2.0);
            if fits && whole {
                area = shown;
                if l > 0.0 {
                    e.l = 0.0;
                    c.tl = 0.0;
                    c.bl = 0.0;
                }
                if t > 0.0 {
                    e.t = 0.0;
                    c.tl = 0.0;
                    c.tr = 0.0;
                }
                if right > 0.0 {
                    e.r = 0.0;
                    c.tr = 0.0;
                    c.br = 0.0;
                }
                if bottom > 0.0 {
                    e.b = 0.0;
                    c.bl = 0.0;
                    c.br = 0.0;
                }
            } else {
                clip = self.cut_clip(s);
            }
        }
        if clip == 0 {
            clip = self.clip_of(s, area);
        }
        let a = if e == Edges::DEFAULT && c == Corners::DEFAULT {
            0
        } else {
            self.box_ext(c, e, look.border_color.alpha(s.opacity), look.smooth)
        };
        Quad { clip, xform: s.xform, a, ..Quad::new(area) }
    }

    pub(crate) fn box_ext(&mut self, c: Corners, e: Edges, color: Color, smooth: f32) -> u32 {
        let v = [
            [c.tl, c.tr, c.br, c.bl],
            [e.l, e.t, e.r, e.b],
            if e == Edges::DEFAULT { [0.0; 4] } else { [color.r, color.g, color.b, color.a] },
            [smooth, 0.0, 0.0, 0.0],
        ];
        let i = self.last_box as usize;
        if i != 0 && self.scene.data[i..i + 4].iter().zip(v).all(|(old, new)| same_entry(*old, new)) {
            return self.last_box;
        }
        self.last_box = self.put(v[0]);
        self.put(v[1]);
        self.put(v[2]);
        self.put(v[3]);
        self.last_box
    }
}

#[inline]
pub(crate) fn same_entry(a: [f32; 4], b: [f32; 4]) -> bool {
    a == b
}

/// Radii that fit, all made smaller by the same factor as CSS does it.
pub(crate) fn fit_radii(c: Corners, w: f32, h: f32) -> Corners {
    let most = largest(c);
    if most <= 0.0 {
        return Corners::DEFAULT;
    }
    if most * 2.0 <= w.min(h) {
        return c;
    }
    let mut f: f32 = 1.0;
    if c.tl + c.tr > w {
        f = f.min(w / (c.tl + c.tr));
    }
    if c.bl + c.br > w {
        f = f.min(w / (c.bl + c.br));
    }
    if c.tl + c.bl > h {
        f = f.min(h / (c.tl + c.bl));
    }
    if c.tr + c.br > h {
        f = f.min(h / (c.tr + c.br));
    }
    Corners { tl: c.tl * f, tr: c.tr * f, br: c.br * f, bl: c.bl * f }
}

/// The radii of a box `e` further in.
pub(crate) fn inner_radii(c: Corners, e: Edges) -> Corners {
    Corners {
        tl: (c.tl - e.l.max(e.t)).max(0.0),
        tr: (c.tr - e.r.max(e.t)).max(0.0),
        br: (c.br - e.r.max(e.b)).max(0.0),
        bl: (c.bl - e.l.max(e.b)).max(0.0),
    }
}

pub(crate) fn inner_rect(r: Rect, e: Edges) -> Rect {
    rect(r.x + e.l, r.y + e.t, (r.w - e.l - e.r).max(0.0), (r.h - e.t - e.b).max(0.0))
}

impl Brush {
    /// Something whose quad only covers it, so its rect can be trimmed freely.
    pub(crate) fn cover(&mut self, s: Spot, q: Quad) {
        let shown = q.rect.intersect(s.cut);
        if shown.is_empty() {
            return;
        }
        let area = if s.soft { q.rect } else { shown };
        self.put_quad(Quad { rect: area, clip: self.clip_of(s, area), xform: s.xform, ..q });
    }

    /// Something that depends on its quad's rect, so it needs a clip where it's cut.
    pub(crate) fn whole(&mut self, s: Spot, q: Quad) {
        let shown = q.rect.intersect(s.cut);
        if shown.is_empty() {
            return;
        }
        let clip = if !s.soft && shown != q.rect { self.cut_clip(s) } else { self.clip_of(s, q.rect) };
        self.put_quad(Quad { clip, xform: s.xform, ..q });
    }

    /// The shadow of the box `r`, in pixels. `inner` falls into the box instead of around it.
    pub(crate) fn shadow(&mut self, s: Spot, r: Rect, radii: Corners, shadow: Shadow, inner: bool) {
        let color = shadow.color.alpha(s.opacity);
        if color.a.is_nan() || color.a <= 0.0 {
            return;
        }
        let spread = (if inner { 0.0 - shadow.spread } else { shadow.spread }) * s.k;
        let sigma = (shadow.blur * 0.5 * s.k).max(0.0);
        let from = r.offset(vec2(shadow.x * s.k, shadow.y * s.k)).inset(0.0 - spread);
        let covers = if inner { r } else { from.inset(-3.0 * sigma - 1.0) };
        if from.is_empty() && !inner {
            return;
        }
        if covers.intersect(s.cut).is_empty() {
            return;
        }
        // Sharp corners stay sharp when the shadow is larger
        let grown = |radius: f32| if radius > 0.0 { (radius + spread).max(0.0) } else { 0.0 };
        let round = Corners { tl: grown(radii.tl), tr: grown(radii.tr), br: grown(radii.br), bl: grown(radii.bl) };
        let c = fit_radii(round, from.w, from.h);
        let a = self.put([from.x, from.y, from.w, from.h]);
        self.put([c.tl, c.tr, c.br, c.bl]);
        self.put([sigma, 0.0, 0.0, 0.0]);
        self.put([r.x, r.y, r.w, r.h]);
        self.put([radii.tl, radii.tr, radii.br, radii.bl]);
        let shape = if inner { Shape::InnerShadow } else { Shape::Shadow };
        self.cover(s, Quad { color: color.pack(), shape, a, ..Quad::new(covers) });
    }

    /// Writes a gradient over the box `r` in pixels and returns its place, 0 when it has no colors. `under` shows
    /// through where the gradient is clear, so one quad is enough for both.
    pub(crate) fn gradient(&mut self, g: Gradient, r: Rect, under: Color, opacity: f32) -> u32 {
        let kind = match g.kind {
            GradientKind::None => return 0,
            GradientKind::Linear => 1.0,
            GradientKind::Radial => 2.0,
            GradientKind::Conic => 3.0,
            GradientKind::Corners => 4.0,
        };
        let mut given = [g.c0, g.c1, g.c2, g.c3];
        // All four corners count
        if g.kind == GradientKind::Corners {
            given = given.map(|c| c.or_else(CLEAR));
        }
        let count = given.iter().filter(|c| c.is_set()).count();
        if count == 0 {
            return 0;
        }
        let at = vec2(r.x + g.at.x * r.w, r.y + g.at.y * r.h);
        let first = self.put([kind, count as f32, 0.0, 0.0]);
        self.put(match g.kind {
            GradientKind::Linear => {
                // As long as it takes for the corners to have the first and last color
                let (sin, cos) = (g.angle * std::f32::consts::TAU).sin_cos();
                let half = (r.w * cos).abs() * 0.5 + (r.h * sin).abs() * 0.5;
                let c = r.center();
                [c.x - cos * half, c.y - sin * half, c.x + cos * half, c.y + sin * half]
            }
            GradientKind::Radial => {
                // Without radii through the farthest corner, in the shape of the box
                let rx = (at.x - r.x).max(r.right() - at.x) * std::f32::consts::SQRT_2;
                let ry = (at.y - r.y).max(r.bottom() - at.y) * std::f32::consts::SQRT_2;
                [at.x, at.y, or_else(g.radius.x * r.w, rx), or_else(g.radius.y * r.h, ry)]
            }
            GradientKind::Corners => [r.x, r.y, r.w, r.h],
            _ => [at.x, at.y, g.angle, 0.0],
        });
        let mut places = [0.0; 4];
        let mut n = 0;
        let mut last: f32 = 0.0;
        for (c, place) in given.into_iter().zip([g.s0, g.s1, g.s2, g.s3]) {
            if !c.is_set() {
                continue;
            }
            self.put(over(c, under, opacity));
            let even = if count > 1 { n as f32 / (count - 1) as f32 } else { 0.0 };
            last = or_else(place, even).clamp(0.0, 1.0).max(last);
            places[n] = last;
            n += 1;
        }
        self.put(places);
        first
    }
}

/// `c` painted over `under`, not premultiplied.
fn over(c: Color, under: Color, opacity: f32) -> [f32; 4] {
    let rest = under.a * (1.0 - c.a);
    let a = c.a + rest;
    if rest <= 0.0 || a <= 0.0 {
        return [c.r, c.g, c.b, c.a * opacity];
    }
    [(c.r * c.a + under.r * rest) / a, (c.g * c.a + under.g * rest) / a, (c.b * c.a + under.b * rest) / a, a * opacity]
}
