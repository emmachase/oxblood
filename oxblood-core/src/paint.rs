//! Writes the [`Scene`] from the tree, node by node as [`Ui::order`] has them.
//!
//! [`Kept::shown`] is taken as where a node is in the window with scrolling and `x`/`y`, but without any `scale` or
//! `rotate`, its own or those around it. Those are put on top here, around the middle of the node that has them.

mod brush;
mod picture;
mod text;

use crate::*;

pub use brush::*;
pub(crate) use picture::*;
pub(crate) use text::*;

// Where the looks are in Channels.now, in the order of `Channel`
pub(crate) const NOW_SCALE: usize = 6;
pub(crate) const NOW_ROTATE: usize = 7;
pub(crate) const NOW_OPACITY: usize = 8;
pub(crate) const NOW_BLUR: usize = 9;
pub(crate) const NOW_BG: usize = 10;
pub(crate) const NOW_FG: usize = 14;
pub(crate) const NOW_BORDER_COLOR: usize = 18;
pub(crate) const NOW_BORDER: usize = 22;
pub(crate) const NOW_RADIUS: usize = 23;
pub(crate) const NOW_SHADOW: usize = 24;

/// Less than half a step of 8 bits
pub(crate) const SEEN: f32 = 0.002;

impl Ui {
    /// Every glyph has to be sent again. Hosts call [`Ui::resend`].
    pub(crate) fn forget_atlas(&mut self) {
        self.brush.atlas.forget();
        self.scene.atlas.clear();
        self.brush.changed = true;
    }
}

pub(crate) fn paint(ui: &mut Ui) {
    // The brush holds the scene meanwhile and leaves what the app drew in the tree, so the tree can be read freely
    let mut b = std::mem::replace(&mut ui.brush, Brush::new());
    std::mem::swap(&mut b.scene, &mut ui.scene);
    std::mem::swap(&mut b.pool, &mut ui.brush.pool);
    std::mem::swap(&mut b.icons, &mut ui.brush.icons);
    b.scene.images.append(&mut ui.images.changes);
    b.start((ui.size.x * ui.scale).round() as u32, (ui.size.y * ui.scale).round() as u32);
    if b.scene.scale != ui.scale || b.scene.clear.pack() != ui.theme.bg.pack() {
        b.changed = true;
    }
    b.scene.scale = ui.scale;
    b.scene.clear = ui.theme.bg;
    if b.labels.font != ui.font {
        b.labels = Labels { font: ui.font.clone(), ..Labels::new() };
    }
    paint_nodes(ui, &mut b);
    b.end();
    b.labels.tidy(b.atlas.now);
    std::mem::swap(&mut b.scene, &mut ui.scene);
    std::mem::swap(&mut b.pool, &mut ui.brush.pool);
    std::mem::swap(&mut b.icons, &mut ui.brush.icons);
    ui.brush = b;
}

/// `b.open` has the nodes around the one being painted. In the order a node is followed by all that's inside it, except
/// for floats, which start over from the window.
fn paint_nodes(ui: &Ui, b: &mut Brush) {
    for &n in &ui.order {
        let node = &ui.nodes[n as usize];
        let parent = node.parent;
        let floats = parent != NIL && node.style.place.floats();
        while b.open.last().is_some_and(|open| floats || open.node != parent) {
            b.close_node();
        }
        let (above, hidden) = match b.open.last() {
            Some(open) => (open.spot, open.hidden),
            None => {
                let s = float_spot(ui, b, parent);
                (s, s.opacity < SEEN)
            }
        };
        if hidden {
            b.hide_node(ui, n, above);
        } else {
            paint_node(ui, b, n, above);
        }
    }
    while !b.open.is_empty() {
        b.close_node();
    }
}

impl Brush {
    fn close_node(&mut self) {
        if let Some(open) = self.open.pop()
            && open.layered
        {
            self.end_layer();
        }
    }

    /// Nothing in this node can be seen, so what's inside is passed over.
    fn hide_node(&mut self, ui: &Ui, n: u32, s: Spot) {
        if ui.nodes[n as usize].first != NIL {
            self.open.push(OpenNode { node: n, spot: s, hidden: true, layered: false });
        }
    }
}

/// Floats aren't cut or turned by what they're declared in, but they fade with it and take its text color and size.
fn float_spot(ui: &Ui, b: &Brush, parent: u32) -> Spot {
    let mut s = Spot { k: ui.scale, cut: b.window, fg: NO_COLOR, text_size: UNSET, ..Spot::DEFAULT };
    let mut at = parent;
    while at != NIL {
        let node = &ui.nodes[at as usize];
        let kept = &ui.kept[node.kept as usize];
        s.opacity *= or_else(kept.channels.now[NOW_OPACITY], 1.0).clamp(0.0, 1.0);
        if !s.fg.is_set() {
            s.fg = color_now(&kept.channels.now, NOW_FG);
        }
        if !is_set(s.text_size) {
            s.text_size = node.style.size;
        }
        s.moving = s.moving || (kept.moving && on_its_way(kept));
        at = node.parent;
    }
    s.fg = s.fg.or_else(ui.theme.text);
    s.text_size = or_else(s.text_size, ui.theme.size);
    s
}

#[inline]
fn color_now(now: &[f32; CHANNELS], at: usize) -> Color {
    Color { r: now[at], g: now[at + 1], b: now[at + 2], a: now[at + 3] }
}

/// Position, size, scale or angle are on their way. Colors may change on whole pixels.
fn on_its_way(k: &Kept) -> bool {
    k.channels.now[..8] != k.channels.to[..8]
}

/// A canvas that keeps its drawing and has this many marks gets a layer, so the GPU can keep it too
pub(crate) const KEPT_MARKS: u32 = 256;

/// A shader of the canvas wants what's painted under it, which isn't in a layer of the canvas' own.
fn reads_behind(ui: &Ui, node: &Node) -> bool {
    ui.marks[node.marks_from as usize..node.marks_to as usize]
        .iter()
        .any(|mark| matches!(mark, Mark::Shader { ink, .. } if ink.behind))
}

fn paint_node(ui: &Ui, b: &mut Brush, n: u32, above: Spot) {
    let node = &ui.nodes[n as usize];
    let style = &node.style;
    let kept = &ui.kept[node.kept as usize];
    let now = &kept.channels.now;
    let opacity = or_else(now[NOW_OPACITY], 1.0).min(1.0);
    let scale = or_else(now[NOW_SCALE], 1.0);
    if opacity * above.opacity < SEEN || scale <= 0.0 {
        b.hide_node(ui, n, above);
        return;
    }
    let mut s = above;
    let shown = kept.shown;
    if scale != 1.0 {
        s = s.grown(scale, shown.center());
    }
    if kept.moving {
        s.moving = s.moving || on_its_way(kept);
        s.scaling = s.scaling || scale != kept.channels.to[NOW_SCALE];
    }
    let real = s.px_rect(shown);
    let turn = or_else(now[NOW_ROTATE], 0.0);
    let paints = ui.paints_of(style.paints);
    let shadowed = now[NOW_SHADOW + 3] > 0.0 || shadow_reach(paints) > 0.0;
    let outline = match style.outline.n {
        0 => None,
        at => ui.outlines.get(at as usize - 1),
    };
    let mut shaped = style.outline.n != 0;
    let cuts = style.clip || style.scroll_x || style.scroll_y;
    // Most of what's off screen ends here. A shadow, an outline or something turned can still reach in.
    let mut out = !shaped && !touches(real, s.cut);
    let empty = node.first == NIL && node.para == NIL && node.marks_from == node.marks_to;
    if out && turn == 0.0 && !shadowed && (cuts || empty) {
        b.hide_node(ui, n, s);
        return;
    }

    if turn != 0.0 {
        s = b.turn(s, turn, real.center());
        out = !shaped && !touches(real, s.cut);
    }
    let r = if s.moving { real } else { snap_rect(real) };
    let fade = fade_now(style, kept);
    if fade != Edges::DEFAULT {
        let radii = times(Corners { tl: fade.l, tr: fade.t, br: fade.r, bl: fade.b }, s.k);
        s = b.clip_by(s, Clip { radii, kind: ClipKind::Fade, ..Clip::new(r) });
        s.cut = s.cut.intersect(r);
    }
    if style.mask.kind != GradientKind::None {
        let data = b.gradient(style.mask, r, CLEAR, 1.0);
        if data != 0 {
            s = b.clip_by(s, Clip { kind: ClipKind::Mask, data, ..Clip::new(r) });
        }
    }

    let border_color = color_now(now, NOW_BORDER_COLOR).or_else(ui.theme.line);
    let border = border_px(style, now[NOW_BORDER], s, now[NOW_BORDER] != kept.channels.to[NOW_BORDER]);
    let mut radii = box_radii(style, or_else(now[NOW_RADIUS], 0.0), s.k, r);
    let mut look = BoxLook {
        radii,
        border,
        border_color,
        smooth: style.smooth,
        fill: color_now(now, NOW_BG).or_else(CLEAR),
        gradient: 0,
    };
    let shadow = Shadow {
        color: color_now(now, NOW_SHADOW),
        x: now[NOW_SHADOW + 4],
        y: now[NOW_SHADOW + 5],
        blur: now[NOW_SHADOW + 6],
        spread: now[NOW_SHADOW + 7],
    };

    s.fg = color_now(now, NOW_FG).or_else(s.fg);
    let within = inner_rect(r, border);
    let picture = Shown {
        image: style.image,
        size: ui.images.size(style.image),
        fit: style.fit,
        at: style.image_at,
        beyond: style.beyond,
        silhouette: style.silhouette,
        tint: if style.silhouette { s.fg } else { WHITE },
        whole: Rect::DEFAULT,
    };
    let blur = or_else(now[NOW_BLUR], 0.0).max(0.0) * s.k;
    let blurs = blur > 0.05;
    let kept_drawing =
        style.keep != 0 && node.marks_to - node.marks_from > KEPT_MARKS && !s.moving && !reads_behind(ui, node);
    let mut faint = Faint::DEFAULT;
    let mut thins = opacity < 1.0;
    if !thins && (fade != Edges::DEFAULT || style.mask.kind != GradientKind::None) && !looks_behind(ui, n) {
        thins = true;
        faint = faint_of(style, fade, shown);
    }
    let layered = blurs || kept_drawing || (thins && paints_twice(ui, b, n, faint));
    // A blurred picture keeps a sharp edge: it goes on outside, and the layer is cut
    let mut spill = 0.0;
    // Its shadows are still to be painted
    let mut casts = true;
    if layered {
        let mut frame = None;
        let by = if blurs { b.growth(ui, n, s, r, radii) } else { 0 };
        // The same for everything in it: the layer ends where the box does
        let inside = blurs && style.blur_inside && s.xform == 0;
        if inside || (blurs && picture.size.x > 0.0 && turn == 0.0) {
            if !inside {
                spill = 3.0 * blur + 1.0;
            }
            let s = Spot { opacity: s.opacity * opacity, ..s };
            let form;
            if let Some(outline) = outline {
                let o = b.place_outline(ui, n, s, outline, r);
                form = b.form_of(o.first, o.count, o.reach);
                frame = Some(Clip {
                    radii: Corners { tl: o.count as f32, ..Corners::DEFAULT },
                    kind: ClipKind::Sdf,
                    data: o.first,
                    xform: s.xform,
                    ..Clip::new(o.reach)
                });
            } else {
                form = Form { radii, smooth: style.smooth, ..Form::new(r) };
                let edge = if inside { r } else { picture.area(within, s.k) };
                let radii = if inside {
                    radii
                } else if edge == within {
                    inner_radii(radii, border)
                } else {
                    Corners::DEFAULT
                };
                frame = Some(Clip { radii, xform: s.xform, ..Clip::new(edge) });
            }
            b.stack_shadow(s.k, shadow, false, Edges::DEFAULT);
            b.stack_paints(s, paints, true, r, Edges::DEFAULT);
            b.paint_stack(s, form);
            casts = false;
        }
        s = b.begin_layer(s, s.opacity * opacity, blur, by);
        if let Some(layer) = b.layers.last_mut() {
            layer.frame = frame;
            layer.within = inside.then_some(r);
        }
        if inside {
            // The frame gives it its shape
            shaped = false;
            radii = Corners::DEFAULT;
            look.radii = radii;
        }
    } else {
        s.opacity *= opacity;
    }

    let mut inner = s;
    let inner_corners = inner_radii(radii, border);
    let outline = if shaped { outline } else { None };
    if outline.is_some() || !paints.is_empty() {
        let mut form = Form { radii, smooth: style.smooth, ..Form::new(r) };
        let mut sides = border;
        let line = border.l.max(border.t).max(border.r).max(border.b);
        let placed = outline.map(|outline| b.place_outline(ui, n, s, outline, r));
        if let Some(o) = placed {
            form = b.form_of(o.first, o.count, o.reach);
            // It has no left or right
            sides = Edges { l: line, t: line, r: line, b: line };
        }
        // Nothing is left of an outline that is all about nodes that aren't there
        if placed.is_none_or(|o| o.count > 0) {
            if style.backdrop > 0.0 && (placed.is_some() || touches(r, s.cut)) {
                // The step takes a box, so an outline comes in as a clip
                let q = if let Some(o) = placed {
                    let cut = b.clip_to_outline(s, o, 0.0);
                    b.boxed(cut, o.reach, BoxLook::DEFAULT)
                } else {
                    b.boxed(s, r, BoxLook { border: Edges::DEFAULT, ..look })
                };
                let by = b.growth(ui, n, s, r, radii);
                b.backdrop(s, q, style.backdrop, by);
            }
            if casts {
                b.stack_shadow(s.k, shadow, false, Edges::DEFAULT);
                b.stack_paints(s, paints, true, r, Edges::DEFAULT);
            }
            b.stack_fill(look.fill);
            b.stack_gradient(style.gradient, r);
            if picture.size.x > 0.0 {
                b.paint_stack(s, form);
                match placed {
                    None => b.picture(s, within, inner_corners, picture, spill),
                    // A blurred picture is cut with its layer
                    Some(_) if spill > 0.0 => b.picture(s, r, Corners::DEFAULT, picture, spill),
                    Some(o) => {
                        let cut = b.clip_to_outline(s, o, line);
                        b.picture(cut, r, Corners::DEFAULT, picture, 0.0);
                    }
                }
            }
            b.stack_paints(s, paints, false, r, sides);
            b.stack_border(border_color, sides);
            b.paint_stack(s, form);
        }
        if cuts {
            inner = match placed {
                Some(o) => b.clip_to_outline(s, o, line),
                None => b.clip_to(s, within, inner_corners),
            };
        }
    } else {
        if style.backdrop > 0.0 && touches(r, s.cut) {
            let q = b.boxed(s, r, BoxLook { border: Edges::DEFAULT, ..look });
            let by = b.growth(ui, n, s, r, radii);
            b.backdrop(s, q, style.backdrop, by);
        }
        if casts {
            b.shadow(s, r, radii, shadow, false);
        }
        if !out {
            if style.gradient.kind != GradientKind::None {
                look.gradient = b.gradient(style.gradient, r, look.fill, s.opacity);
            }
            if look.fill.a > 0.0 || look.gradient != 0 || (border != Edges::DEFAULT && border_color.a > 0.0) {
                b.rounded_box(s, r, look);
            }
            if picture.size.x > 0.0 {
                b.picture(s, within, inner_corners, picture, spill);
            }
        }
        if cuts {
            inner = b.clip_to(s, within, inner_corners);
        }
    }

    // What's inside
    inner.text_size = or_else(style.size, s.text_size);
    let hidden = inner.cut.is_empty();
    if !hidden {
        if node.para != NIL {
            let pad = style.padding();
            let at = shown.offset(vec2(pad.l, pad.t));
            paint_text(ui, b, inner, n, &ui.texts.paras[node.para as usize], at);
        }
        if node.marks_to > node.marks_from {
            paint_marks(ui, b, node.marks_from, node.marks_to, Spot { tx: r.x, ty: r.y, ..inner }, within);
        }
    }
    if node.first != NIL {
        b.open.push(OpenNode { node: n, spot: inner, hidden, layered });
    } else if layered {
        b.end_layer();
    }
}

impl Brush {
    fn backdrop(&mut self, s: Spot, q: Quad, blur: f32, by: u32) {
        if q.rect.is_empty() {
            return;
        }
        self.flush();
        let quad = self.put_quad(Quad { color: WHITE.alpha(s.opacity).pack(), ..q });
        self.aside(Step::Backdrop { quad, blur: blur * s.k, by });
    }
}

#[inline]
pub(crate) fn touches(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// Border widths in pixels: at rest whole ones, and at least 1.
fn border_px(style: &Style, now: f32, s: Spot, animates: bool) -> Edges {
    let e = style.borders.unwrap_or_else(|| edges(or_else(now, 0.0)));
    let whole = !animates && !s.scaling;
    let px = |w: f32| {
        if w <= 0.0 {
            0.0
        } else if whole {
            (w * s.k + 0.01).floor().max(1.0)
        } else {
            w * s.k
        }
    };
    Edges { l: px(e.l), t: px(e.t), r: px(e.r), b: px(e.b) }
}

fn box_radii(style: &Style, all: f32, k: f32, r: Rect) -> Corners {
    let c = style.corners.unwrap_or_else(|| corners(all));
    if c == Corners::DEFAULT {
        return c;
    }
    fit_radii(Corners { tl: c.tl * k, tr: c.tr * k, br: c.br * k, bl: c.bl * k }, r.w, r.h)
}

// Whether opacity can go into the colors

defaults! {
    /// Where a node can be seen through: in `all`, but not in `clear`. Everywhere if nothing is said.
    #[derive(Clone, Copy, Debug)]
    struct Faint {
        all: Rect = Rect { x: -1000000.0, y: -1000000.0, w: 2000000.0, h: 2000000.0 },
        clear: Rect = Rect::DEFAULT,
    }
}

impl Faint {
    fn has(self, r: Rect) -> bool {
        let seen = r.intersect(self.all);
        if seen.w <= 0.0 || seen.h <= 0.0 {
            return false;
        }
        let c = self.clear;
        if c.w <= 0.0 || c.h <= 0.0 {
            return true;
        }
        seen.x < c.x || seen.y < c.y || seen.right() > c.right() || seen.bottom() > c.bottom()
    }
}

/// How far each side fades out with it scrolled to where it is.
fn fade_now(style: &Style, kept: &Kept) -> Edges {
    let mut f = style.fade;
    let most = style.fade_ends;
    if most <= 0.0 {
        return f;
    }
    let (at, max) = (kept.scroll, kept.scroll_max);
    if style.scroll_x {
        f.l = f.l.max(at.x.clamp(0.0, most));
        f.r = f.r.max((max.x - at.x).clamp(0.0, most));
    }
    if style.scroll_y {
        f.t = f.t.max(at.y.clamp(0.0, most));
        f.b = f.b.max((max.y - at.y).clamp(0.0, most));
    }
    f
}

/// Where `fade` and `mask` leave less than all of a node at `r`.
fn faint_of(style: &Style, f: Edges, r: Rect) -> Faint {
    if style.mask.kind != GradientKind::None {
        return Faint { all: r, ..Faint::DEFAULT };
    }
    Faint { all: r, clear: rect(r.x + f.l, r.y + f.t, r.w - f.l - f.r, r.h - f.t - f.b) }
}

/// The nodes in this one that are painted with it, so without floats.
fn painted_inside<'a>(ui: &'a Ui, node: &Node) -> impl Iterator<Item = u32> + use<'a> {
    let from = |n: u32| (n != NIL).then_some(n);
    std::iter::successors(from(node.first), move |&n| from(ui.nodes[n as usize].next))
        .filter(|&n| !ui.nodes[n as usize].style.place.floats())
}

/// Something in it blurs or reads what's painted behind the node, which it couldn't in a layer.
fn looks_behind(ui: &Ui, n: u32) -> bool {
    let node = &ui.nodes[n as usize];
    node.style.backdrop > 0.0 || reads_behind(ui, node) || painted_inside(ui, node).any(|child| looks_behind(ui, child))
}

/// Something in this node covers something else in it where it's faint, so thinning each would let the lower one shine
/// through.
fn paints_twice(ui: &Ui, b: &mut Brush, n: u32, faint: Faint) -> bool {
    b.rects.clear();
    collect_painted(ui, b, n, faint)
}

/// Enough to say yes without looking further
const FADE_CHECKS: usize = 24;

fn collect_painted(ui: &Ui, b: &mut Brush, n: u32, faint: Faint) -> bool {
    let node = &ui.nodes[n as usize];
    let kept = &ui.kept[node.kept as usize];
    let now = &kept.channels.now;
    let style = &node.style;
    let edge = now[NOW_BORDER] > 0.0 || style.borders.is_some();
    let paints = ui.paints_of(style.paints);
    let mut far = shadow_reach(paints);
    if now[NOW_SHADOW + 3] > 0.0 {
        far = far.max(
            now[NOW_SHADOW + 6] * 1.5
                + now[NOW_SHADOW + 7].max(0.0)
                + now[NOW_SHADOW + 4].abs().max(now[NOW_SHADOW + 5].abs()),
        );
    }
    // A picture over a background or under layers, and text over its own. Layers fade as one.
    let here = faint.has(kept.shown);
    let filled = now[NOW_BG + 3] > 0.0;
    let pictured = style.image.n != 0;
    if here && pictured && (filled || !paints.is_empty()) {
        return true;
    }
    if here && (node.spans_to > node.spans_from || !ui.selected_in(n).is_empty()) {
        return true;
    }
    if (filled
        || edge
        || pictured
        || style.gradient.kind != GradientKind::None
        || style.backdrop > 0.0
        || far > 0.0
        || !paints.is_empty())
        && b.covers_painted(kept.shown.inset(0.0 - far), faint)
    {
        return true;
    }
    if here && node.marks_to > node.marks_from + 1 {
        return true;
    }
    if (node.para != NIL || node.marks_to > node.marks_from) && b.covers_painted(kept.shown, faint) {
        return true;
    }
    painted_inside(ui, node).any(|child| collect_painted(ui, b, child, faint))
}

impl Brush {
    fn covers_painted(&mut self, r: Rect, faint: Faint) -> bool {
        if !faint.has(r) {
            return false;
        }
        if self.rects.len() >= FADE_CHECKS {
            return true;
        }
        if self.rects.iter().any(|&other| touches(r, other) && faint.has(r.intersect(other))) {
            return true;
        }
        self.rects.push(r);
        false
    }
}

#[cfg(test)]
mod tests;
