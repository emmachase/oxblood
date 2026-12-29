//! Text as the core sends it: one patch of the atlas and one quad for each glyph.

use oxblood_core::{AtlasPatch, Fonts, GlyphImage, Quad, Scene, Shape, Shaped, TextSpec, rect};

use crate::book::{around, blank, draw, hex, hexa};

/// Where the next glyph goes in an atlas.
#[derive(Clone, Copy, Default)]
struct Shelf {
    x: u32,
    y: u32,
    h: u32,
}

#[derive(Default)]
struct Shelves {
    gray: Shelf,
    color: Shelf,
}

/// Writes lines into a scene.
struct Writer<'a> {
    s: Scene,
    on: Shelves,
    fonts: &'a dyn Fonts,
}

impl Writer<'_> {
    fn line(&mut self, text: &str, spec: &TextSpec, x: f32, y: f32, color: u32, xform: u32) {
        let mut shaped = Shaped::DEFAULT;
        self.fonts.shape(text, spec, &mut shaped);
        let mut pen = x;
        for r in &shaped.runs {
            for g in &shaped.glyphs[r.first as usize..(r.first + r.count) as usize] {
                let quarters = ((pen + g.dx) * 4.0 + 0.5).floor() as u32;
                let mut image = GlyphImage::DEFAULT;
                self.fonts.raster(r.font, g.id, spec.size, quarters & 3, &mut image);
                pen += g.advance;
                if image.w == 0 || image.h == 0 {
                    continue;
                }
                let at = if image.color { &mut self.on.color } else { &mut self.on.gray };
                if at.x + image.w + 1 > 2048 {
                    *at = Shelf { x: 0, y: at.y + at.h + 1, h: 0 };
                }
                let left = (quarters >> 2) as f32 + image.left as f32;
                let top = y + g.dy + image.top as f32;
                let q = Quad {
                    color,
                    shape: if image.color { Shape::ColorGlyph } else { Shape::Glyph },
                    xform,
                    a: at.x | (at.y << 16),
                    c: image.w | (image.h << 16),
                    ..Quad::new(rect(left, top, image.w as f32, image.h as f32))
                };
                let GlyphImage { w, h, color, pixels, .. } = image;
                self.s.atlas.push(AtlasPatch { color, page: 0, x: at.x, y: at.y, w, h, pixels });
                at.x += w + 1;
                at.h = at.h.max(h);
                draw(&mut self.s, q);
            }
        }
    }
}

pub(crate) fn text(fonts: &dyn Fonts) -> Scene {
    let mut s = blank(640, 300, 0xffffff);
    draw(&mut s, Quad { color: hex(0x1e1e1e), ..Quad::new(rect(0.0, 150.0, 640.0, 150.0)) });
    let turned = around(&mut s, 540.0, 85.0, 0.03, 1.0, 1.0);
    let mut out = Writer { s, on: Shelves::default(), fonts };
    let line = "The quick brown fox jumps over the lazy dog 0123456789";
    let (dark, light) = (hex(0x000000), hex(0xffffff));
    let of_size = |size| TextSpec { size, ..TextSpec::DEFAULT };
    let mut y = 20.0;
    for size in [11.0, 12.0, 14.0, 16.0, 20.0] {
        out.line(line, &of_size(size), 10.0, y, dark, 0);
        out.line(line, &of_size(size), 10.0, y + 150.0, light, 0);
        y += size + 8.0;
    }
    let bold = TextSpec { weight: 600, ..of_size(28.0) };
    out.line("Color \u{1f600}\u{1f44d}", &bold, 480.0, 35.0, hex(0x3366ff), 0);
    out.line("Half", &of_size(28.0), 480.0, 185.0, hexa(0xffffff, 0.5), 0);
    out.line("Turned text", &of_size(16.0), 490.0, 90.0, dark, turned);
    out.s
}
