//! Turns [`Mark`]s into the records of a [`Scene`].

use super::range_of;
use crate::*;

/// How far curves may be off, in pixels
pub(crate) const CURVE_OFF: f32 = 0.05;

/// Paints a range of [`Ui::marks`]. Point 0, 0 is where `base` says, and `inside` is the node inside its border, in pixels.
pub(crate) fn paint_marks(ui: &Ui, b: &mut Brush, first: u32, end: u32, base: Spot, inside: Rect) {
    let mut s = base;
    let depth = b.spots.len();
    let pool = &ui.brush.pool;
    for mark in &ui.marks[range_of(first, end)] {
        match *mark {
            Mark::Box { area, radii, width, fill, snap } => {
                // Off screen is common in long charts
                if touches(s.px_rect(area).inset(-1.0 - width * s.k), s.cut) {
                    paint_box_mark(b, pool, s, area, radii, width, fill, snap);
                }
            }
            Mark::Shadow { area, radii, shadow, inner } => {
                b.shadow(s, s.px_rect(area), times(radii, s.k), shadow, inner);
            }
            Mark::Line { from, to, stroke, fill, snap } => paint_line_mark(b, pool, s, from, to, stroke, fill, snap),
            Mark::Polyline { from, to, closed, stroke, fill } => {
                b.points.clear();
                b.points.extend(pool.points[range_of(from, to)].iter().map(|&p| s.px(p)));
                b.parts.clear();
                b.parts.push(PathPart { from: 0, to: to - from, closed });
                b.strokes(pool, s, stroke, fill);
            }
            Mark::Arc { center, radius, width, start, sweep, round, fill } => {
                let c = s.px(center);
                let mut half = width * 0.5 * s.k;
                let thin = if width > 0.0 { (half * 2.0).min(1.0) } else { 1.0 };
                if width > 0.0 {
                    half = half.max(0.5);
                }
                let r = radius * s.k;
                let area = around(c, r + half + 1.0, r + half + 1.0);
                if !touches(area, s.cut) {
                    continue;
                }
                let (color, gradient) = b.ink(pool, s, fill, area.inset(1.0), thin);
                if color == 0 {
                    continue;
                }
                let a = b.put([r, half, start, sweep]);
                b.put([if round { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]);
                b.whole(s, Quad { color, shape: Shape::Arc, a, b: gradient, ..Quad::new(area) });
            }
            Mark::Path { from, to, stroke, even_odd, fill } => {
                let map = PathMap { k: s.k, at: vec2(s.tx, s.ty) };
                let ops = &pool.ops[range_of(from, to)];
                if stroke.width > 0.0 {
                    b.points.clear();
                    b.parts.clear();
                    outline_points(ops, map, CURVE_OFF, &mut b.points, &mut b.parts);
                    b.strokes(pool, s, stroke, fill);
                } else {
                    b.outline(pool, s, ops, map, even_odd, fill);
                }
            }
            Mark::Icon { icon, area, view, color } => {
                let goal = if area.is_empty() { inside } else { s.px_rect(area) };
                if view.is_empty() || !touches(goal, s.cut) {
                    continue;
                }
                // Keeps its shape, in the middle
                let k = (goal.w / view.w).min(goal.h / view.h);
                let c = goal.center();
                let at = vec2(c.x - (view.x + view.w * 0.5) * k, c.y - (view.y + view.h * 0.5) * k);
                let map = PathMap { k, at };
                for part in &ui.brush.icons.read[icon as usize] {
                    let fill = Fill::new(part.color.or_else(color));
                    if part.width > 0.0 {
                        b.points.clear();
                        b.parts.clear();
                        outline_points(&part.ops, map, CURVE_OFF, &mut b.points, &mut b.parts);
                        let stroke = Stroke { width: part.width, cap: part.cap, dash: 0.0, space: 0.0 };
                        b.strokes(pool, Spot { k, ..s }, stroke, fill);
                    } else {
                        b.outline(pool, s, &part.ops, map, part.even_odd, fill);
                    }
                }
            }
            Mark::Sdf { from, to, area, swell, paints_from, paints_to } => {
                let reach = s.px_rect(area);
                // A gradient goes over the shapes themselves
                let over = s.px_rect(area.inset(swell));
                for outside in [true, false] {
                    b.stack_paints(s, &pool.paints[range_of(paints_from, paints_to)], outside, over, Edges::DEFAULT);
                }
                if !touches(b.stack_covers(reach), s.cut) {
                    b.stack.clear();
                    continue;
                }
                let first = b.data;
                for &op in &pool.sdf[range_of(from, to)] {
                    b.put_sdf_op(op, s);
                }
                let form = b.form_of(first, to - from, reach);
                b.paint_stack(s, form);
            }
            Mark::Text { from, to, at, ink } => paint_label(&*ui.fonts, b, s, &pool.text[range_of(from, to)], at, ink),
            Mark::Image { image, area, ink } => {
                let r = box_at(s, area);
                let c = fit_radii(times(ink.corners.unwrap_or_else(|| corners(ink.radius)), s.k), r.w, r.h);
                let shown = Shown {
                    image,
                    size: ui.images.size(image),
                    fit: ink.fit,
                    at: ink.at,
                    beyond: ink.beyond,
                    silhouette: ink.silhouette,
                    tint: ink.tint.or_else(if ink.silhouette { s.fg } else { WHITE }),
                    whole: if ink.whole.is_empty() { Rect::DEFAULT } else { s.px_rect(ink.whole) },
                };
                b.picture(s, r, c, shown, 0.0);
            }
            Mark::Shader { shader, area, numbers, rows, count, ink } => {
                let mut q = b.boxed(s, box_at(s, area), BoxLook::DEFAULT);
                if q.rect.is_empty() {
                    continue;
                }
                let data = b.data;
                for &entry in &pool.numbers[range_of(numbers, numbers + rows + entries(count))] {
                    b.put(entry);
                }
                q.color = WHITE.alpha(s.opacity).pack();
                b.flush();
                let quad = b.put_quad(q);
                let reach = ink.reach.max(0.0) * s.k;
                b.aside(Step::Custom { quad, shader, data, rows, count, behind: ink.behind, reach });
            }
            Mark::Translate { by } => {
                b.spots.push(s);
                s.tx += by.x * s.k;
                s.ty += by.y * s.k;
            }
            Mark::Scale { by, middle } => {
                b.spots.push(s);
                s = s.grown(by, middle);
            }
            Mark::Rotate { turns, middle } => {
                b.spots.push(s);
                s = b.turn(s, turns, s.px(middle));
            }
            Mark::Clip { area, radii } => {
                b.spots.push(s);
                s = b.clip_to(s, box_at(s, area), times(radii, s.k));
            }
            Mark::Fade { opacity } => {
                b.spots.push(s);
                s.opacity *= opacity.clamp(0.0, 1.0);
            }
            Mark::Pop => s = b.spots.pop().expect("every scope of a painter ends once"),
        }
    }
    b.spots.truncate(depth);
}

/// `area` in pixels, on whole ones unless it moves.
fn box_at(s: Spot, area: Rect) -> Rect {
    let r = s.px_rect(area);
    if s.moving { r } else { snap_rect(r) }
}

pub(crate) fn times(c: Corners, k: f32) -> Corners {
    Corners { tl: c.tl * k, tr: c.tr * k, br: c.br * k, bl: c.bl * k }
}

fn paint_box_mark(
    b: &mut Brush,
    pool: &MarkPool,
    s: Spot,
    area: Rect,
    radii: Corners,
    width: f32,
    fill: Fill,
    snap: bool,
) {
    let mut r = s.px_rect(area);
    let mut color = fill.color.or_else(s.fg);
    let whole = snap && !s.moving;
    if width <= 0.0 {
        if whole {
            r = snap_rect(r);
        }
        let gradient = match fill.gradient {
            0 => 0,
            n => b.gradient(pool.gradients[n as usize - 1], r, CLEAR, s.opacity),
        };
        let fill = if gradient != 0 { CLEAR } else { color };
        b.rounded_box(s, r, BoxLook { radii: times(radii, s.k), fill, gradient, ..BoxLook::DEFAULT });
        return;
    }
    let w = width * s.k;
    let line = if whole { w.round().max(1.0) } else { w.max(1.0) };
    r = r.inset(0.0 - line * 0.5);
    if whole {
        r = snap_rect(r);
    }
    let c = Corners {
        tl: outer_radius(radii.tl, s.k, line),
        tr: outer_radius(radii.tr, s.k, line),
        br: outer_radius(radii.br, s.k, line),
        bl: outer_radius(radii.bl, s.k, line),
    };
    if !whole {
        color = color.alpha(w.min(1.0));
    }
    let look = BoxLook {
        radii: fit_radii(c, r.w, r.h),
        border: Edges { l: line, t: line, r: line, b: line },
        border_color: color,
        ..BoxLook::DEFAULT
    };
    b.rounded_box(s, r, look);
}

fn outer_radius(r: f32, k: f32, line: f32) -> f32 {
    if r > 0.0 { r * k + line * 0.5 } else { 0.0 }
}

fn paint_line_mark(
    b: &mut Brush,
    pool: &MarkPool,
    s: Spot,
    from: Vec2,
    to: Vec2,
    stroke: Stroke,
    fill: Fill,
    snap: bool,
) {
    let p = s.px(from);
    let q = s.px(to);
    let plain = stroke.dash <= 0.0 && stroke.cap == Cap::Butt && fill.gradient == 0;
    if plain && snap && !s.moving && (p.x == q.x || p.y == q.y) {
        // Level and upright lines are rectangles, whole pixels wide
        let w = (stroke.width * s.k).round().max(1.0);
        let along = span_of(p, q);
        let r = if p.y == q.y {
            rect(along.x, (p.y - w * 0.5).round(), along.w, w)
        } else {
            rect((p.x - w * 0.5).round(), along.y, w, along.h)
        };
        b.rounded_box(s, snap_rect(r), BoxLook { fill: fill.color.or_else(s.fg), ..BoxLook::DEFAULT });
        return;
    }
    b.points.clear();
    b.points.extend([p, q]);
    b.parts.clear();
    b.parts.push(PathPart { from: 0, to: 2, closed: false });
    b.strokes(pool, s, stroke, fill);
}

#[derive(Clone, Copy, Debug)]
struct StrokeLook {
    half: f32,
    cap: Cap,
    dash: f32,
    color: u32,
    gradient: u32,
}

/// Closer than this, points are one.
const SAME_POINT: f32 = 0.02;

fn same_point(a: Vec2, b: Vec2) -> bool {
    (a.x - b.x).abs() < SAME_POINT && (a.y - b.y).abs() < SAME_POINT
}

impl Brush {
    /// The color and gradient for a shape that covers `area`. The color is 0 when there's nothing to see. `part` is for
    /// lines thinner than a pixel, which are drawn a pixel wide but fainter.
    fn ink(&mut self, pool: &MarkPool, s: Spot, fill: Fill, area: Rect, part: f32) -> (u32, u32) {
        if fill.gradient != 0 {
            let g = self.gradient(pool.gradients[fill.gradient as usize - 1], area, CLEAR, s.opacity * part);
            return (if g == 0 { 0 } else { 0xffff_ffff }, g);
        }
        let color = fill.color.or_else(s.fg).alpha(s.opacity * part);
        (if color.a < SEEN { 0 } else { color.pack() }, 0)
    }

    /// Draws the lines in `points` and `parts`, which are in pixels.
    fn strokes(&mut self, pool: &MarkPool, s: Spot, stroke: Stroke, fill: Fill) {
        let w = stroke.width * s.k;
        let half = (w * 0.5).max(0.5);
        let mut x0 = f32::INFINITY;
        let mut y0 = f32::INFINITY;
        let mut x1 = f32::NEG_INFINITY;
        let mut y1 = f32::NEG_INFINITY;
        for p in &self.points {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let area = rect(x0, y0, x1 - x0, y1 - y0).inset(0.0 - half);
        if self.points.is_empty() || !touches(area.inset(-1.0), s.cut) {
            return;
        }
        let (color, gradient) = self.ink(pool, s, fill, area, w.min(1.0));
        if color == 0 {
            return;
        }
        let look = StrokeLook { half, cap: stroke.cap, dash: stroke.dash * s.k, color, gradient };
        let points = std::mem::take(&mut self.points);
        let parts = std::mem::take(&mut self.parts);
        let uneven = stroke.dash > 0.0 && stroke.space != stroke.dash;
        for part in &parts {
            let line = &points[range_of(part.from, part.to)];
            if uneven {
                self.dashes(s, look, line, part.closed, stroke.space * s.k);
            } else {
                self.segments(s, look, line, part.closed);
            }
        }
        self.points = points;
        self.parts = parts;
    }

    fn segments(&mut self, s: Spot, look: StrokeLook, points: &[Vec2], closed: bool) {
        // The last one that isn't the same as the first, for closed ones
        let mut last = points.len() - 1;
        while closed && last > 0 && same_point(points[last], points[0]) {
            last -= 1;
        }
        let first = points[0];
        if last == 0 {
            // A dot is only seen with caps
            if look.cap != Cap::Butt {
                self.segment(s, look, first, first, first, first, 0.0);
            }
            return;
        }
        let closed = closed && last > 1;
        let mut from = first;
        let mut before = if closed { points[last] } else { from };
        let mut distance = 0.0;
        let mut i = 0;
        loop {
            // The next point that's somewhere else
            let mut j = i + 1;
            while j <= last && same_point(points[j], from) {
                j += 1;
            }
            let to = if j <= last {
                points[j]
            } else if closed {
                first
            } else {
                break;
            };
            let mut k = j + 1;
            while k <= last && same_point(points[k], to) {
                k += 1;
            }
            let after = if j > last {
                // Closing: what follows is the second point
                points[next_apart(points, last)]
            } else if k <= last {
                points[k]
            } else if closed {
                first
            } else {
                to
            };
            self.segment(s, look, from, to, before, after, distance);
            distance += to.sub(from).length();
            if j > last {
                break;
            }
            before = from;
            from = to;
            i = j;
        }
    }

    fn segment(&mut self, s: Spot, look: StrokeLook, from: Vec2, to: Vec2, before: Vec2, after: Vec2, distance: f32) {
        // A square cap reaches its corner, half times the root of 2
        let reach = if look.cap == Cap::Square { look.half * std::f32::consts::SQRT_2 } else { look.half } + 1.0;
        let r = span_of(from, to).inset(0.0 - reach);
        if !touches(r, s.cut) {
            return;
        }
        let cap = match look.cap {
            Cap::Butt => 0.0,
            Cap::Round => 1.0,
            Cap::Square => 2.0,
        };
        let a = self.put([from.x, from.y, to.x, to.y]);
        self.put([before.x, before.y, after.x, after.y]);
        self.put([look.half, cap, look.dash, distance]);
        self.cover(s, Quad { color: look.color, shape: Shape::Segment, a, b: look.gradient, ..Quad::new(r) });
    }

    /// Dashes with another space between them than they are long, each a line of its own.
    fn dashes(&mut self, s: Spot, look: StrokeLook, points: &[Vec2], closed: bool, space: f32) {
        let solid = StrokeLook { dash: 0.0, ..look };
        if look.dash + space < 0.5 {
            self.segments(s, solid, points, closed);
            return;
        }
        let mut piece = std::mem::take(&mut self.dashed);
        piece.clear();
        let mut on = true;
        let mut left = look.dash;
        let mut from = points[0];
        piece.push(from);
        let back = if closed { &points[..1] } else { &[] };
        for &to in points[1..].iter().chain(back) {
            let length = to.sub(from).length();
            let mut at = 0.0;
            while length - at > left {
                at += left;
                piece.push(toward(from, to, at / length));
                if on {
                    self.segments(s, solid, &piece, false);
                    piece.clear();
                }
                on = !on;
                left = if on { look.dash } else { space };
            }
            left -= length - at;
            if on {
                piece.push(to);
            }
            from = to;
        }
        if on && piece.len() > 1 {
            self.segments(s, solid, &piece, false);
        }
        self.dashed = piece;
    }

    /// A filled outline as curves in bands.
    pub(crate) fn outline(
        &mut self,
        pool: &MarkPool,
        s: Spot,
        ops: &[PathOp],
        map: PathMap,
        even_odd: bool,
        fill: Fill,
    ) {
        let mut bands = std::mem::take(&mut self.bands);
        bands.curves.clear();
        outline_curves(ops, map, CURVE_OFF, &mut bands.curves);
        bands.sort();
        let area = bands.boxed.inset(-1.0);
        if !bands.curves.is_empty() && touches(area, s.cut) {
            let (color, gradient) = self.ink(pool, s, fill, bands.boxed, 1.0);
            if color != 0 {
                let a = put_bands(self, &bands);
                let c = even_odd as u32;
                self.cover(s, Quad { color, shape: Shape::Path, a, b: gradient, c, ..Quad::new(area) });
            }
        }
        self.bands = bands;
    }
}

/// The first point after the first one that's somewhere else.
fn next_apart(points: &[Vec2], last: usize) -> usize {
    let mut j = 1;
    while j < last && same_point(points[j], points[0]) {
        j += 1;
    }
    j
}

pub(crate) fn put_bands(b: &mut Brush, bands: &Bands) -> u32 {
    let n = bands.first.len() - 1;
    let a = b.put([bands.boxed.y, bands.step, n as f32, bands.curves.len() as f32]);
    for ends in bands.first.windows(2) {
        b.put([ends[0] as f32, (ends[1] - ends[0]) as f32, 0.0, 0.0]);
    }
    for four in bands.list.chunks(4) {
        let mut v = [0.0; 4];
        for (to, &from) in v.iter_mut().zip(four) {
            *to = from as f32;
        }
        b.put(v);
    }
    for c in &bands.curves {
        b.put([c.p0.x, c.p0.y, c.p1.x, c.p1.y]);
        b.put([c.p2.x, c.p2.y, 0.0, 0.0]);
    }
    a
}

// Text

/// One line of shaped text of a canvas.
#[derive(Clone, Debug)]
pub(crate) struct Label {
    pub(crate) key: u64,
    pub(crate) para: Para,
    pub(crate) used: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Labels {
    pub(crate) index: IdMap<u32>,
    pub(crate) items: Vec<Label>,
    pub(crate) font: String,
}

/// More than this many are looked through for ones that aren't used anymore
const LABELS_KEPT: usize = 512;

impl Labels {
    pub(crate) fn new() -> Labels {
        Labels { index: IdMap::default(), items: Vec::new(), font: String::new() }
    }

    pub(crate) fn tidy(&mut self, now: u64) {
        if self.items.len() <= LABELS_KEPT || !now.is_multiple_of(60) {
            return;
        }
        self.items.retain(|item| item.used + 60 > now);
        self.index.clear();
        self.index.extend(self.items.iter().enumerate().map(|(i, item)| (item.key, i as u32)));
    }

    pub(crate) fn find(
        &mut self,
        fonts: &dyn Fonts,
        text: &str,
        size: f32,
        weight: u32,
        italic: bool,
        now: u64,
    ) -> u32 {
        let more = ((size.to_bits() as u64) << 16) | ((weight as u64) << 1) | italic as u64;
        let key = id_of(more, text.as_bytes());
        if let Some(&i) = self.index.get(&key) {
            self.items[i as usize].used = now;
            return i;
        }
        let spec = TextSpec { font: self.font.as_str().into(), size, weight, italic, ..TextSpec::DEFAULT };
        let mut para = Para { text: text.into(), spec, ..Para::DEFAULT };
        shape_para(fonts, &mut para, &[]);
        wrap_para(fonts, &mut para, ParaFit { w: f32::INFINITY, lines: 0, nowrap: false, align: Align::Start });
        let i = self.items.len() as u32;
        self.items.push(Label { key, para, used: now });
        self.index.insert(key, i);
        i
    }
}

fn paint_label(fonts: &dyn Fonts, b: &mut Brush, s: Spot, text: &str, at: Vec2, ink: TextInk) {
    let size = or_else(ink.size, s.text_size);
    let color = ink.color.or_else(s.fg);
    if text.is_empty() || size * s.k < 0.5 || color.a * s.opacity < SEEN {
        return;
    }
    let weight = match ink.weight {
        Weight::Light => 300,
        Weight::Medium => 500,
        Weight::Semibold => 600,
        Weight::Bold => 700,
        Weight::Exact(n) => n,
        _ => 400,
    };
    let now = b.atlas.now;
    let i = b.labels.find(fonts, text, size, weight, ink.italic, now);
    let labels = std::mem::take(&mut b.labels.items);
    paint_lines_label(fonts, b, Spot { fg: color, ..s }, &labels[i as usize].para, at, ink);
    b.labels.items = labels;
}

fn paint_lines_label(fonts: &dyn Fonts, b: &mut Brush, s: Spot, para: &Para, at: Vec2, ink: TextInk) {
    let part = part_before(ink.align);
    let y = at.y - para.h * part_before(ink.valign);
    for (i, line) in para.lines.iter().enumerate() {
        let shift = line.w * part;
        paint_lines(fonts, b, s, para, rect(at.x - shift, y, para.w, para.h), i, i + 1);
    }
}

/// How much of a text is before the point it's aligned to.
fn part_before(align: Align) -> f32 {
    match align {
        Align::Center => 0.5,
        Align::End => 1.0,
        _ => 0.0,
    }
}
