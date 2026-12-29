//! Draws lines of mixed text into a picture, in the fonts of Windows. `text_lines picture.ppm` writes it, `text_lines` alone measures.

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    windows::main()
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod windows {
    use std::{array, env, error::Error, fs, time::Instant};

    use oxblood_core::{Fonts, GlyphImage, Shaped, TextRun, TextSpec};
    use oxblood_win::dwrite::SystemFonts;

    const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    const ARABIC: &str = "\u{627}\u{644}\u{633}\u{64e}\u{651}\u{644}\u{627}\u{645} \u{639}\u{644}\u{64a}\u{643}\u{645}";
    const HEBREW: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd} (abc) 12";
    const CJK: &str = "\u{4f60}\u{597d}\u{4e16}\u{754c} \u{3053}\u{3093}\u{306b}\u{3061}\u{306f} \u{c548}\u{b155}";
    const HINDI: &str = "\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947} \u{915}\u{93f}";

    pub fn main() -> Result<(), Box<dyn Error>> {
        let fonts = SystemFonts::open()?;
        match env::args_os().nth(1) {
            Some(path) => fs::write(path, draw_samples(&fonts).ppm())?,
            None => measure(&fonts),
        }
        eprintln!("failure: '{}'", fonts.failure());
        Ok(())
    }

    struct Picture {
        w: usize,
        h: usize,
        rgb: Vec<u8>,
    }

    fn draw_samples(fonts: &SystemFonts) -> Picture {
        let (w, h) = (1000, 860);
        let mut p = Picture { w, h, rgb: vec![255; w * h * 3] };
        let mut draw = |text: &str, spec: TextSpec, x, y| p.draw_line(fonts, text, &spec, x, y);
        let spec = || TextSpec::DEFAULT;
        let lines = [
            "Hamburgefonstiv AVATAR Type 0123456789",
            &format!(
                "office nation a\u{301}e\u{308}o\u{302}\u{323} {FAMILY} \u{1f44d}\u{1f3fd} \u{1f1e9}\u{1f1ea} \u{2764}\u{fe0f}"
            ),
            &format!("abc {ARABIC} def"),
            &format!("{ARABIC} abc 123"),
            HEBREW,
            &format!("{CJK} {HINDI}"),
        ];
        let mut y = 50.0;
        for line in lines {
            draw(line, spec().size(36.0), 20.0, y);
            y += 54.0;
        }
        draw("ti ft office nation (Calibri)", spec().font("Calibri").size(36.0), 20.0, y);
        draw("Italic", spec().size(36.0).italic(true), 520.0, y);
        draw("Bold", spec().size(36.0).weight(700u32), 660.0, y);
        draw("Mono 0O", spec().font("Consolas").size(36.0), 780.0, y);
        y += 40.0;
        for line in lines {
            draw(line, spec(), 20.0, y);
            draw(line, spec().weight(600u32), 520.0, y);
            y += 22.0;
        }
        let mut x = 20.0;
        for weight in [300u32, 400, 450, 500, 600, 700] {
            draw(&format!("Weight {weight}"), spec().weight(weight), x, y);
            x += 100.0;
        }
        draw("Small twelve", spec().size(12.0), x, y);
        draw("\u{1f600}\u{643}\u{64e}\u{62a}\u{64e}\u{628}\u{64e}g", spec().size(200.0), 20.0, y + 220.0);
        p
    }

    /// Runs from left to right: rule L2 of the bidi algorithm.
    fn visual_order(runs: &[TextRun]) -> Vec<&TextRun> {
        let mut order: Vec<&TextRun> = runs.iter().collect();
        let top = runs.iter().map(|r| r.level).max().unwrap_or(0);
        for level in (1..=top).rev() {
            for part in order.chunk_by_mut(|a, b| (a.level >= level) == (b.level >= level)) {
                if part[0].level >= level {
                    part.reverse();
                }
            }
        }
        order
    }

    impl Picture {
        fn draw_line(&mut self, fonts: &SystemFonts, text: &str, spec: &TextSpec, x: f32, y: f32) {
            let mut s = Shaped::DEFAULT;
            fonts.shape(text, spec, &mut s);
            let mut image = GlyphImage::DEFAULT;
            let mut pen = x;
            for r in visual_order(&s.runs) {
                for glyph in &s.glyphs[r.first as usize..(r.first + r.count) as usize] {
                    let quarters = ((pen + glyph.dx) * 4.0 + 0.5).floor() as u32;
                    fonts.raster(r.font, glyph.id, spec.size, quarters & 3, &mut image);
                    self.blend(&image, (quarters >> 2) as i32, (y + glyph.dy + 0.5).floor() as i32);
                    pen += glyph.advance;
                }
            }
        }

        /// Black text on white, with the correction a shader makes for gamma 1.8 and contrast 1.
        fn blend(&mut self, image: &GlyphImage, x: i32, y: i32) {
            for row in 0..image.h {
                for column in 0..image.w {
                    let (x, y) = (x + image.left + column as i32, y + image.top + row as i32);
                    if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
                        continue;
                    }
                    let from = (row * image.w + column) as usize;
                    let to = (y as usize * self.w + x as usize) * 3;
                    let below = &mut self.rgb[to..to + 3];
                    if image.color {
                        let [b, g, r, a] = array::from_fn(|i| image.pixels[from * 4 + i]);
                        for (to, c) in below.iter_mut().zip([r, g, b]) {
                            *to = c + (f32::from(*to) * (1.0 - f32::from(a) / 255.0)) as u8;
                        }
                    } else {
                        let coverage = corrected(f32::from(image.pixels[from]) / 255.0);
                        for to in below {
                            *to = (f32::from(*to) * (1.0 - coverage) + 0.5) as u8;
                        }
                    }
                }
            }
        }

        fn ppm(&self) -> Vec<u8> {
            let mut out = format!("P6 {} {} 255\n", self.w, self.h).into_bytes();
            out.extend_from_slice(&self.rgb);
            out
        }
    }

    fn corrected(a: f32) -> f32 {
        let strong = a * 2.0 / (a + 1.0);
        strong + strong * (1.0 - strong) * (-0.894_594_55 * strong - 0.324_668_26)
    }

    /// Prints the best of some rounds, the first being without anything warm.
    fn measure(fonts: &SystemFonts) {
        let words = ["Save", "Open file", "Cancel", "Preferences", "Zoom in", "Undo typing", "Close tab", "New window"];
        let labels = |middle: &str| -> Vec<String> {
            words.iter().cycle().zip(0..1000).map(|(word, i)| format!("{word}{middle} {i}")).collect()
        };
        let plain = labels("");
        let mixed = labels(" \u{2192} \u{4f60}\u{597d} \u{1f600}");
        let spec = TextSpec::DEFAULT;
        time_shaping(fonts, "first 1000 labels", &plain, &spec, 1);
        time_shaping(fonts, "1000 labels", &plain, &spec, 20);
        time_shaping(fonts, "1000 labels with tnum", &plain, &TextSpec::DEFAULT.features("tnum"), 20);
        time_shaping(fonts, "1000 labels with CJK and emoji", &mixed, &spec, 20);
        let mut s = Shaped::DEFAULT;
        // Each is another optical size of the interface font.
        let sizes = best_of(1, || {
            for size in 15..45 {
                s = Shaped::DEFAULT;
                fonts.shape("Save", &TextSpec::DEFAULT.size(size as f32), &mut s);
            }
        });
        eprintln!("a label in 30 new sizes: {sizes} us");
        s = Shaped::DEFAULT;
        fonts.shape(&(33..127).map(char::from).collect::<String>(), &TextSpec::DEFAULT, &mut s);
        time_glyphs(fonts, "500 glyphs at 14 px", &s, 14.0);
        time_glyphs(fonts, "500 glyphs at 28 px", &s, 28.0);
        let mut faces = Shaped::DEFAULT;
        fonts.shape("\u{1f600}\u{1f601}\u{1f602}\u{1f603}\u{1f604}\u{1f605}", &TextSpec::DEFAULT, &mut faces);
        time_glyphs(fonts, "500 emoji at 28 px", &faces, 28.0);
    }

    fn best_of(rounds: u32, mut run: impl FnMut()) -> u128 {
        let once = |_| {
            let start = Instant::now();
            run();
            start.elapsed().as_micros()
        };
        (0..rounds).map(once).min().unwrap_or(0)
    }

    fn time_shaping(fonts: &SystemFonts, what: &str, labels: &[String], spec: &TextSpec, rounds: u32) {
        let mut glyphs = 0;
        let best = best_of(rounds, || {
            glyphs = 0;
            for label in labels {
                let mut s = Shaped::DEFAULT;
                fonts.shape(label, spec, &mut s);
                glyphs += s.glyphs.len();
            }
        });
        eprintln!("{what}: {best} us, {glyphs} glyphs");
    }

    fn time_glyphs(fonts: &SystemFonts, what: &str, s: &Shaped, px: f32) {
        let font = s.runs[0].font;
        let best = best_of(20, || {
            for (i, glyph) in (0..500).zip(s.glyphs.iter().cycle()) {
                let mut image = GlyphImage::DEFAULT;
                fonts.raster(font, glyph.id, px, i & 3, &mut image);
            }
        });
        eprintln!("{what}: {best} us");
    }
}
