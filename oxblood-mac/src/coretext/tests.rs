//! These need Core Text and the fonts macOS comes with, so they only run there.

use std::fs;

use oxblood_core::{MONO, SERIF};

use super::*;

const ARABIC: &str = "\u{645}\u{631}\u{62d}\u{628}\u{627}";
const PEOPLE: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";

fn spec() -> TextSpec {
    TextSpec::DEFAULT
}

fn shaped(fonts: &SystemFonts, text: &str, spec: TextSpec) -> Shaped {
    let mut out = Shaped::DEFAULT;
    fonts.shape(text, &spec, &mut out);
    out
}

fn width(s: &Shaped) -> f32 {
    s.glyphs.iter().map(|g| g.advance).sum()
}

#[track_caller]
fn assert_near(a: f32, b: f32, by: f32) {
    assert!((a - b).abs() <= by, "{a} isn't near {b}");
}

/// Runs cover all bytes and glyphs in order, and clusters only go one way in each.
fn is_sound(s: &Shaped, text: &str) -> bool {
    let (mut byte, mut glyph) = (0, 0);
    for r in &s.runs {
        if r.start != byte || r.first != glyph {
            return false;
        }
        let glyphs = &s.glyphs[r.first as usize..(r.first + r.count) as usize];
        if glyphs
            .iter()
            .any(|g| g.cluster < r.start || g.cluster >= r.end || !text.is_char_boundary(g.cluster as usize))
        {
            return false;
        }
        let one_way = |a: u32, b: u32| if r.level % 2 == 0 { a <= b } else { a >= b };
        if !glyphs.is_sorted_by(|a, b| one_way(a.cluster, b.cluster)) {
            return false;
        }
        byte = r.end;
        glyph += r.count;
    }
    byte as usize == text.len() && glyph as usize == s.glyphs.len()
}

fn image(fonts: &SystemFonts, text: &str, px: f32, sub: u32, spec: TextSpec) -> GlyphImage {
    let s = shaped(fonts, text, spec);
    let mut out = GlyphImage::DEFAULT;
    fonts.raster(s.runs[0].font, s.glyphs[0].id, px, sub, &mut out);
    out
}

#[test]
fn every_text_is_covered_by_runs_with_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    let texts = [
        "Hello, world",
        "AVATAR Type To. Wa 1234",
        "a\u{301}e\u{308}",
        PEOPLE,
        "ok \u{1f44d}\u{1f3fd} fine",
        ARABIC,
        "\u{4f60}\u{597d}, world",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} (abc) 12",
        "\u{915}\u{93f}\u{924}\u{93e}\u{92c}",
        "a\tb",
        &format!("{ARABIC} "),
        &format!("abc {ARABIC} 12 {ARABIC} def"),
        "\u{10fffd}",
        "\u{200d}",
    ];
    for text in texts {
        for size in [14.0, 33.5] {
            let s = shaped(&fonts, text, spec().size(size).weight(600u32));
            assert_eq!(fonts.failure(), "");
            assert!(is_sound(&s, text), "{text}");
            // Glyphs are near the pen, or the pens of `give_runs` start somewhere else than Core Text's
            assert!(s.glyphs.iter().all(|g| g.dx.abs() < size && g.dy.abs() < size), "{text}");
        }
    }
}

#[test]
fn ligatures_and_combined_characters_are_one_cluster_with_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    let plain = shaped(&fonts, "abc", spec());
    assert_eq!((plain.glyphs.len(), plain.runs.len()), (3, 1));
    let accent = shaped(&fonts, "e\u{301}x", spec());
    let (last, others) = accent.glyphs.split_last().expect("there are glyphs");
    assert_eq!(last.cluster, 3);
    assert!(others.iter().all(|g| g.cluster == 0));
    // Three people and two joiners, 18 bytes
    let people = shaped(&fonts, &format!("{PEOPLE}x"), spec());
    assert_eq!((people.runs.len(), people.runs[1].start), (2, 18));
    assert!(people.glyphs[..people.runs[0].count as usize].iter().all(|g| g.cluster == 0));
    let hindi = shaped(&fonts, "\u{915}\u{93f}", spec());
    assert!(hindi.glyphs.iter().all(|g| g.cluster == 0));
}

#[test]
fn pairs_are_kerned_and_sizes_scale_with_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    let helvetica = |text, size: f32| width(&shaped(&fonts, text, spec().font("Helvetica").size(size)));
    assert!(helvetica("AV", 20.0) < helvetica("A", 20.0) + helvetica("V", 20.0) - 0.2);
    assert_near(helvetica("Hamburgefons", 110.0), helvetica("Hamburgefons", 11.0) * 10.0, 0.05);
}

#[test]
fn right_to_left_text_has_odd_levels_and_glyphs_from_the_left_with_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    let s = shaped(&fonts, &format!("{ARABIC} abc"), spec());
    assert_eq!((s.runs[0].level, s.runs[s.runs.len() - 1].level), (1, 2));
    // The last letter is leftmost of the word
    assert_eq!(s.glyphs[s.runs[0].count as usize - 1].cluster, 0);
    let other = shaped(&fonts, &format!("abc {ARABIC}"), spec());
    assert_eq!((other.runs[0].level, other.runs[other.runs.len() - 1].level), (0, 1));
    let first = |text| shaped(&fonts, text, spec()).glyphs[0].id;
    assert_ne!(first("\u{628}"), first("\u{628}\u{628}"));
}

#[test]
fn other_fonts_help_out_and_keep_their_numbers_with_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    let text = "a\u{4f60}\u{1f600}b";
    let s = shaped(&fonts, text, spec());
    assert_eq!(s.runs.len(), 4);
    assert_eq!(s.runs[0].font, s.runs[3].font);
    assert_ne!(s.runs[1].font, s.runs[0].font);
    assert_ne!(s.runs[2].font, s.runs[1].font);
    assert!(s.glyphs.iter().all(|g| g.id != 0));
    // The same ones for other sizes, or the atlas would have every glyph for each
    for size in [14.0, 15.0, 40.0] {
        let again = shaped(&fonts, text, spec().size(size));
        for i in 1..3 {
            assert_eq!(again.runs[i].font, s.runs[i].font);
        }
    }
    let arial = |size: f32| shaped(&fonts, "a", spec().font("Arial").size(size)).runs[0].font;
    assert_eq!(arial(10.0), arial(50.0));
}

#[test]
fn families_weights_and_slants_are_found_among_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    let font = |spec| shaped(&fonts, "mmm", spec).runs[0].font;
    let usual = font(spec());
    assert_eq!(font(spec().font("No Such Family")), usual);
    assert_ne!(font(spec().font("Menlo")), usual);
    assert_eq!(font(spec().font("menlo")), font(spec().font("Menlo")));
    assert_ne!(font(spec().italic(true)), usual);
    let wide = |text, spec| width(&shaped(&fonts, text, spec));
    let [w400, w450, w500] = [400u32, 450, 500].map(|w| wide("mmm", spec().weight(w)));
    assert!(w400 < w450 && w450 < w500);
    assert_near(wide("iii", spec().font(MONO)), wide("mmm", spec().font(MONO)), 0.001);
    assert_eq!(font(spec().font(SERIF)), font(spec().font("Georgia")));
    // Bold is wider in Helvetica
    let helvetica = || spec().font("Helvetica");
    assert!(wide("Hamburg", helvetica().weight(700u32)) > wide("Hamburg", helvetica()));
}

#[test]
fn empty_text_still_has_a_lines_height_with_the_fonts_of_macos() {
    let s = shaped(&SystemFonts::new(), "", spec().font("Helvetica").size(100.0));
    assert_eq!((s.runs.len(), s.glyphs.len()), (1, 0));
    // Helvetica's hhea table has 1577 and 471 of 2048
    assert_near(s.runs[0].ascent, 77.0, 0.1);
    assert_near(s.runs[0].descent, 23.0, 0.1);
}

#[test]
fn a_letter_is_as_tall_as_the_fonts_of_macos_say() {
    let fonts = SystemFonts::new();
    let h = image(&fonts, "H", 200.0, 0, spec().font("Arial"));
    // Capitals are 1466 of 2048 high: 143.2 of 200
    assert!(!h.color);
    assert_eq!(h.pixels.len(), (h.w * h.h) as usize);
    assert!((143..=145).contains(&h.h), "{}", h.h);
    assert!((0..=1).contains(&(h.top + h.h as i32)), "{}", h.top);
    assert_eq!(h.pixels[(h.h / 2 * h.w + h.w / 2) as usize], 255);
    let space = image(&fonts, " ", 200.0, 0, spec());
    assert_eq!((space.w, space.h, space.pixels.len()), (0, 0, 0));
    let huge = image(&fonts, "H", 6000.0, 0, spec().font("Arial"));
    assert!(huge.scale > 1.0);
    assert_near(huge.h as f32 * huge.scale, 6000.0 * 1466.0 / 2048.0, huge.scale * 2.0);
}

#[test]
fn quarters_of_a_pixel_move_the_coverage_with_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    // Of a font drawn at its size and of one drawn larger than it is
    for family in ["Arial", ""] {
        let mut before = 0.0;
        for sub in 0..4 {
            let i = image(&fonts, "l", 20.0, sub, spec().font(family));
            let (mut sum, mut moment) = (0.0, 0.0);
            for row in i.pixels.chunks_exact(i.w as usize) {
                for (x, c) in row.iter().enumerate() {
                    sum += f32::from(*c);
                    moment += f32::from(*c) * (i.left as f32 + x as f32);
                }
            }
            assert!(sum > 0.0);
            if sub > 0 {
                assert_near(moment / sum - before, 0.25, 0.05);
            }
            before = moment / sum;
        }
    }
}

#[test]
fn emoji_have_premultiplied_colors_with_the_fonts_of_macos() {
    let i = image(&SystemFonts::new(), "\u{1f600}", 40.0, 0, spec());
    assert!(i.color && i.w > 30 && i.h > 30);
    assert_eq!(i.pixels.len(), (i.w * i.h * 4) as usize);
    let mut yellow = false;
    for &[b, g, r, a] in i.pixels.as_chunks::<4>().0 {
        assert!(b <= a && g <= a && r <= a);
        yellow |= a == 255 && r > 200 && g > 150 && b < 100;
    }
    assert!(yellow);
}

#[test]
fn features_and_axes_change_glyphs_of_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    let wide = |text, features: &str| width(&shaped(&fonts, text, spec().features(features)));
    assert!(wide("111", "") < wide("000", "") - 1.0);
    assert_near(wide("111", "tnum"), wide("000", "tnum"), 0.001);
    assert!(wide("Hamburg", "wdth 60") < wide("Hamburg", "") * 0.95);
    let font = |features: &str| shaped(&fonts, "H", spec().features(features)).runs[0].font;
    assert_ne!(font("wght 700"), font(""));
}

#[test]
fn a_font_from_bytes_works_next_to_the_fonts_of_macos() {
    let fonts = SystemFonts::new();
    assert!(fonts.add(&[1, 2, 3]).is_empty());
    // Under its own name, which finds the app's before the system's
    let before = shaped(&fonts, "m", spec().font("Courier New")).runs[0].font;
    let bytes = fs::read("/System/Library/Fonts/Supplemental/Courier New.ttf").expect("macOS comes with it");
    assert_eq!(fonts.add(&bytes), ["Courier New"]);
    let s = shaped(&fonts, "m", spec().font("courier new"));
    assert_ne!(s.glyphs[0].id, 0);
    assert_ne!(s.runs[0].font, before);
    assert!(!s.missing);
    assert!(shaped(&fonts, "m", spec().font("Courier Nwe")).missing);
}
