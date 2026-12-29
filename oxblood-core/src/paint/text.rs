//! Text of a [`Para`] as glyphs from the atlas, with what lies under it and the lines through it.

use crate::*;

/// Glyphs larger than this many pixels don't get a copy for each quarter pixel, which nobody would see
pub(crate) const BIG_GLYPH: f32 = 96.0;

/// and larger than this they are rasterized at this size and drawn larger, so that a few can't fill the atlas.
pub(crate) const HUGE_GLYPH: f32 = 320.0;

/// How a run of glyphs is drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlyphInk {
    /// The size to rasterize, in sixteenths of a pixel
    pub(crate) px16: u32,
    /// How much larger it's drawn than rasterized
    pub(crate) grow: f32,
    pub(crate) quarters: bool,
    pub(crate) color: u32,
    /// All of it can be seen, with this clip
    pub(crate) inside: bool,
    pub(crate) clip: u32,
}

impl GlyphInk {
    pub(crate) fn new(px16: u32, color: u32) -> Self {
        Self { px16, grow: 1.0, quarters: true, color, inside: false, clip: 0 }
    }
}

/// Baselines are on whole pixels at rest and glyphs on quarters. While the scale animates, glyphs come in sizes a
/// quarter octave apart and are drawn a little larger or smaller, so not every frame makes new ones.
pub(crate) fn glyph_ink(s: Spot, size: f32, color: Color) -> GlyphInk {
    let px = size * s.k;
    let made = if s.scaling { ((px.max(1.0).log2() * 4.0).round() * 0.25).exp2() } else { px };
    let made = made.min(HUGE_GLYPH);
    let px16 = (made * GLYPH_STEPS + 0.5) as u32;
    GlyphInk {
        grow: if s.scaling || px > HUGE_GLYPH { px / (px16 as f32 / GLYPH_STEPS).max(0.01) } else { 1.0 },
        quarters: !s.scaling && px <= BIG_GLYPH,
        ..GlyphInk::new(px16, color.alpha(s.opacity).pack())
    }
}

/// Which lines of a text can be seen, and where it is in pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextView {
    pub(crate) origin: Vec2,
    pub(crate) inside: bool,
    pub(crate) clip: u32,
    pub(crate) from: usize,
    pub(crate) to: usize,
}

/// `at` is the text's box, in points.
fn text_view(b: &Brush, s: Spot, para: &Para, at: Rect) -> TextView {
    let origin = s.px(vec2(at.x, at.y));
    let size = para.sizes.iter().fold(para.spec.size, |most, own| most.max(*own));
    // Accents and slanted letters can stick out this far
    let room = size * s.k;
    let area = rect(origin.x, origin.y, at.w.max(para.w) * s.k, at.h.max(para.h) * s.k).inset(0.0 - room);
    if !touches(area, s.cut) {
        return TextView { origin, inside: false, clip: 0, from: 0, to: 0 };
    }
    // Lines go down, so the first and the last that can be seen are found by halving
    let y = (s.cut.y - origin.y - room) / s.k;
    let end = (s.cut.bottom() - origin.y + room) / s.k;
    let from = para.lines.partition_point(|line| line.y + line.h < y);
    let to = from + para.lines[from..].iter().take_while(|line| line.y <= end).count();
    TextView { origin, inside: area.intersect(s.cut) == area, clip: b.clip_of(s, area), from, to }
}

#[inline]
fn baseline(s: Spot, y: f32) -> f32 {
    if s.moving { y } else { y.round() }
}

/// The text of node `n`, with its spans and what's selected. `at` is the text's box, in points.
pub(crate) fn paint_text(ui: &Ui, b: &mut Brush, s: Spot, n: u32, para: &Para, at: Rect) {
    let node = &ui.nodes[n as usize];
    let spans = &ui.spans[node.spans_from as usize..node.spans_to as usize];
    for span in spans {
        if span.bg.is_set() {
            b.text_boxes(s, para, at, span.from - node.text_from, span.to - node.text_from, span.bg);
        }
    }
    let chosen = ui.selected_in(n);
    if !chosen.is_empty() {
        b.text_boxes(s, para, at, chosen.from as u32, chosen.to as u32, ui.theme.accent.alpha(SELECTION_ALPHA));
    }
    if spans.is_empty() {
        paint_lines(&*ui.fonts, b, s, para, at, 0, para.lines.len());
    } else {
        paint_spans(ui, b, s, n, para, at);
    }
}

/// How much of the accent color lies under selected text
pub(crate) const SELECTION_ALPHA: f32 = 0.35;

impl Brush {
    /// Fills the boxes of a range of bytes, as high as their lines.
    fn text_boxes(&mut self, s: Spot, para: &Para, at: Rect, from: u32, to: u32, color: Color) {
        let mut rects = std::mem::take(&mut self.boxes);
        rects.clear();
        para.rects(from, to, &mut rects);
        for r in &rects {
            let area = snap_unless(s, s.px_rect(r.offset(vec2(at.x, at.y))));
            self.rounded_box(s, area, BoxLook { fill: color, ..BoxLook::DEFAULT });
        }
        self.boxes = rects;
    }
}

/// Those of lines `first` to `end` that can be seen, in one color.
pub(crate) fn paint_lines(fonts: &dyn Fonts, b: &mut Brush, s: Spot, para: &Para, at: Rect, first: usize, end: usize) {
    if s.fg.a * s.opacity < SEEN {
        return;
    }
    let t = text_view(b, s, para, at);
    let mut glyphs = std::mem::take(&mut b.glyphs);
    for i in t.from.max(first)..t.to.min(end) {
        glyphs.clear();
        para.glyphs(i, &mut glyphs);
        paint_glyphs(fonts, b, s, t, s.fg, &glyphs, para.lines[i].base);
    }
    b.glyphs = glyphs;
}

/// Glyphs of one span next to each other on a line, in points from the left of the text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextPiece {
    pub(crate) span: u32,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) x: f32,
    pub(crate) end: f32,
}

fn paint_spans(ui: &Ui, b: &mut Brush, s: Spot, n: u32, para: &Para, at: Rect) {
    let t = text_view(b, s, para, at);
    let mut glyphs = std::mem::take(&mut b.glyphs);
    let mut pieces = std::mem::take(&mut b.pieces);
    for i in t.from..t.to {
        let line = &para.lines[i];
        glyphs.clear();
        pieces.clear();
        para.glyphs(i, &mut glyphs);
        // Where the glyphs come from left to right, each advance goes on where the last one ended
        let mut x = line.x;
        for (g, glyph) in glyphs.iter().enumerate() {
            let span = ui.span_at(n, glyph.cluster);
            let start = x;
            x += glyph.advance;
            match pieces.last_mut() {
                Some(last) if last.span == span => {
                    last.to = g + 1;
                    last.end = x;
                }
                _ => pieces.push(TextPiece { span, from: g, to: g + 1, x: start, end: x }),
            }
        }
        for p in &pieces {
            let all = &glyphs[p.from..p.to];
            let span = (p.span != NIL).then(|| &ui.spans[p.span as usize]);
            let color = span.map_or(s.fg, |span| span.fg.or_else(s.fg));
            if color.a * s.opacity < SEEN {
                continue;
            }
            paint_glyphs(&*ui.fonts, b, s, t, color, all, line.base);
            let Some(span) = span else { continue };
            if !span.underline && !span.strike {
                continue;
            }
            // The font's own places for these don't come through [`Fonts`]
            let size = all[0].size * s.k;
            let thick = (size / 14.0).round().max(1.0);
            let y = baseline(s, t.origin.y + line.base * s.k);
            let stroke = rect(t.origin.x + p.x * s.k, 0.0, (p.end - p.x) * s.k, thick);
            let look = BoxLook { fill: color, ..BoxLook::DEFAULT };
            if span.underline {
                let down = y + (size * 0.1).max(1.0);
                b.rounded_box(s, snap_unless(s, stroke.offset(vec2(0.0, down))), look);
            }
            if span.strike {
                let down = y - size * 0.28 - thick * 0.5;
                b.rounded_box(s, snap_unless(s, stroke.offset(vec2(0.0, down))), look);
            }
        }
    }
    b.pieces = pieces;
    b.glyphs = glyphs;
}

fn snap_unless(s: Spot, r: Rect) -> Rect {
    if s.moving { r } else { snap_rect(r) }
}

/// Glyphs of the line whose baseline is at `base`, in points.
fn paint_glyphs(
    fonts: &dyn Fonts,
    b: &mut Brush,
    s: Spot,
    t: TextView,
    color: Color,
    glyphs: &[PlacedGlyph],
    base: f32,
) {
    let y = baseline(s, t.origin.y + base * s.k);
    let mut size = -1.0;
    let mut look = GlyphInk::new(0, 0);
    for g in glyphs {
        if g.size != size {
            size = g.size;
            look = GlyphInk { inside: t.inside, clip: t.clip, ..glyph_ink(s, size, color) };
        }
        if look.px16 != 0 {
            b.glyph(fonts, s, look, g.font, g.id, vec2(t.origin.x + g.x * s.k, y + (g.y - base) * s.k));
        }
    }
}

impl Brush {
    /// `at` is its origin, in pixels.
    #[inline]
    fn glyph(&mut self, fonts: &dyn Fonts, s: Spot, look: GlyphInk, font: u32, id: u32, at: Vec2) {
        let mut sub = 0;
        let mut left = at.x;
        if look.quarters {
            let quarter = (at.x * 4.0 + 0.5).floor();
            left = (quarter * 0.25).floor();
            sub = (quarter - left * 4.0) as u32;
        } else if look.grow == 1.0 && !s.moving {
            left = at.x.round();
        }
        let slot = self.atlas.glyph(fonts, font, id, look.px16, sub);
        if slot == NIL {
            return;
        }
        let g = &self.atlas.slots[slot as usize];
        if g.shelf == NIL {
            return;
        }
        let grow = look.grow * g.grow;
        let q = Quad {
            rect: rect(left + g.left * grow, at.y + g.top * grow, g.w * grow, g.h * grow),
            color: if g.color { 0x00ff_ffff | (look.color & 0xff00_0000) } else { look.color },
            shape: if g.color { Shape::ColorGlyph } else { Shape::Glyph },
            clip: look.clip,
            xform: s.xform,
            a: g.at,
            b: g.page,
            c: g.size,
            flags: 0,
        };
        if look.inside {
            self.put_quad(q);
        } else {
            self.cut_glyph(s, q);
        }
    }

    /// Trims by whole texels where glyph and edge are on whole pixels, and clips on the GPU otherwise.
    #[inline(never)]
    fn cut_glyph(&mut self, s: Spot, q: Quad) {
        let shown = q.rect.intersect(s.cut);
        if shown.is_empty() {
            return;
        }
        if shown == q.rect || s.soft {
            self.put_quad(Quad { clip: self.clip_of(s, q.rect), ..q });
            return;
        }
        let x = shown.x - q.rect.x;
        let y = shown.y - q.rect.y;
        let w = q.c & 0xffff;
        let h = q.c >> 16;
        let whole = |v: f32| v.fract() == 0.0;
        let exact =
            q.rect.w == w as f32 && q.rect.h == h as f32 && whole(x) && whole(y) && whole(shown.w) && whole(shown.h);
        if exact {
            self.put_quad(Quad {
                rect: shown,
                clip: self.clip_of(s, shown),
                a: q.a + (x as u32 | ((y as u32) << 16)),
                c: shown.w as u32 | ((shown.h as u32) << 16),
                ..q
            });
        } else {
            let clip = self.cut_clip(s);
            self.put_quad(Quad { clip, ..q });
        }
    }
}
