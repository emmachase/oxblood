//! These need the libraries and DejaVu Sans, which nearly every Linux has.

use std::fs;

use oxblood_core::{MONO, SERIF};

use super::{
    choose::{Setting, settings, tag_of},
    raster::shrink_image,
    shape::is_emoji,
    *,
};

const DEJAVU: &str = "DejaVu Sans";
const ARABIC: &str = "\u{645}\u{631}\u{62d}\u{628}\u{627}";

fn open() -> SystemFonts {
    SystemFonts::open().expect("the libraries are installed")
}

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

fn image(fonts: &SystemFonts, text: &str, px: f32, sub: u32, spec: TextSpec) -> GlyphImage {
    let s = shaped(fonts, text, spec);
    let mut out = GlyphImage::DEFAULT;
    fonts.raster(s.runs[0].font, s.glyphs[0].id, px, sub, &mut out);
    out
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

#[test]
fn features_and_axes_are_read_like_css_and_like_fontconfig() {
    let s: Vec<Setting> = settings("tnum, 'ss01' 2,wdth 87.5, liga off, bad").collect();
    assert_eq!(s.len(), 4);
    assert_eq!(s[0], Setting { tag: 0x746e756d, value: 1.0 });
    assert_eq!(s[1].value, 2.0);
    assert_eq!(s[2], Setting { tag: tag_of(*b"wdth"), value: 87.5 });
    assert_eq!(s[3].value, 0.0);
    let f: Vec<Setting> = settings("wght=450,wdth=100").collect();
    assert_eq!(f.len(), 2);
    assert_eq!(f[0], Setting { tag: tag_of(*b"wght"), value: 450.0 });
}

#[test]
fn a_smaller_picture_has_the_average_of_its_pixels() {
    let pixels = vec![0, 200, 100, 100, 200, 0, 100, 100];
    let mut i = GlyphImage { w: 4, h: 2, left: 2, top: -2, pixels, ..GlyphImage::DEFAULT };
    shrink_image(&mut i, 0.5);
    assert_eq!((i.w, i.h, i.left, i.top), (2, 1, 1, -1));
    assert_eq!(i.pixels, [100, 100]);
    // Moved by half a pixel, half of the first pixel is outside
    let mut j = GlyphImage { w: 2, h: 1, left: 1, top: 0, pixels: vec![80, 40], ..GlyphImage::DEFAULT };
    shrink_image(&mut j, 0.5);
    // Left 0.5 to 1.5: 80 fills a quarter of the first pixel and 40 a quarter of the second
    assert_eq!((j.w, j.h, j.left), (2, 1, 0));
    assert_eq!(j.pixels, [20, 10]);
}

#[test]
fn emoji_are_told_from_symbols() {
    for c in [0x1f600, 0x231a, 0x1f1e9, 0x2b50] {
        assert!(is_emoji(c), "{c:x}");
    }
    for c in ['1'.into(), 0x2764, 0x2192, 0x4f60, 0xa9] {
        assert!(!is_emoji(c), "{c:x}");
    }
}

#[test]
fn lines_are_as_high_and_letters_as_wide_as_dejavu_says_on_linux() {
    let fonts = open();
    // In 2048ths: 1901 up, 483 down, H is 1540 wide, i 569
    let empty = shaped(&fonts, "", spec().font(DEJAVU).size(100.0));
    assert_eq!((empty.runs.len(), empty.glyphs.len()), (1, 0));
    assert_near(empty.runs[0].ascent, 92.822, 0.01);
    assert_near(empty.runs[0].descent, 23.584, 0.01);
    assert_near(width(&shaped(&fonts, "H", spec().font(DEJAVU).size(100.0))), 75.195, 0.01);
    assert_near(width(&shaped(&fonts, "i", spec().font(DEJAVU).size(14.0))), 3.89, 0.01);
    assert_eq!(fonts.failure(), "");
}

#[test]
fn runs_cover_the_text_on_linux() {
    let fonts = open();
    let texts = [
        "Hello, world",
        "a\u{301}e\u{308}x",
        ARABIC,
        &format!("abc {ARABIC} 12"),
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} (abc) 12",
        "\u{4f60}\u{597d}, a\tb\nc",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}x \u{2764}\u{fe0f}",
        "\u{10fffd}",
        "\u{301}",
    ];
    for text in texts {
        assert!(is_sound(&shaped(&fonts, text, spec()), text), "{text}");
    }
    let right = shaped(&fonts, &format!("{ARABIC} abc"), spec());
    assert_eq!(right.runs[0].level, 1);
    assert_eq!(right.runs[right.runs.len() - 1].level, 2);
    // The last letter is leftmost
    assert!(right.glyphs[0].cluster == 8 || right.runs[0].count == 6);
    let left = shaped(&fonts, &format!("abc {ARABIC}"), spec());
    assert_eq!(left.runs[0].level, 0);
    assert_eq!(left.runs[left.runs.len() - 1].level, 1);
    // Letters join, so in the middle they look different than alone
    let first = |text| shaped(&fonts, text, spec()).glyphs[0].id;
    assert_ne!(first("\u{628}"), first("\u{628}\u{628}"));
    // An accent is in its letter's cluster
    let accent = shaped(&fonts, "e\u{301}x", spec());
    assert_eq!(accent.glyphs[accent.glyphs.len() - 1].cluster, 3);
    assert_eq!(accent.glyphs[0].cluster, 0);
    assert_eq!(shaped(&fonts, "a\tb", spec()).glyphs[1].id, first(" "));
}

#[test]
fn families_weights_slants_and_features_matter_on_linux() {
    let fonts = open();
    let mono = shaped(&fonts, "iiimmm", spec().font(MONO));
    assert_near(mono.glyphs[0].advance, mono.glyphs[5].advance, 0.0001);
    let font = |spec| shaped(&fonts, "mmm", spec).runs[0].font;
    let usual = font(spec());
    assert_ne!(mono.runs[0].font, usual);
    assert_ne!(font(spec().font(SERIF)), usual);
    assert_eq!(font(spec()), usual);
    assert_ne!(font(spec().weight(700u32)), usual);
    assert_ne!(font(spec().italic(true)), usual);
    // Kerning can be turned off
    let dejavu = |text, spec: TextSpec| width(&shaped(&fonts, text, spec.font(DEJAVU)));
    assert!(dejavu("AV", spec()) < dejavu("AV", spec().features("kern off")) - 0.2);
    assert_near(dejavu("Hamburg", spec().size(110.0)), dejavu("Hamburg", spec().size(11.0)) * 10.0, 0.02);
}

#[test]
fn axes_of_a_variable_font_change_it_with_ubuntu_sans_on_linux() {
    if !fs::exists("/usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf").unwrap_or(false) {
        return;
    }
    let fonts = open();
    let ubuntu = || spec().font("Ubuntu Sans");
    let usual = shaped(&fonts, "mmm", ubuntu());
    assert!(width(&shaped(&fonts, "mmm", ubuntu().features("wdth 75"))) < width(&usual) - 1.0);
    // Its named weights are 400 and 500, and what's between has to work too
    let mut before = 0.0;
    for weight in [400u32, 450, 500, 700] {
        let pixels = image(&fonts, "m", 100.0, 0, ubuntu().weight(weight)).pixels;
        let ink: f32 = pixels.iter().map(|c| f32::from(*c)).sum();
        assert!(ink > before * 1.02, "{weight}");
        before = ink;
    }
    // An axis the app sets wins
    assert_ne!(shaped(&fonts, "m", ubuntu().features("wght 700")).runs[0].font, usual.runs[0].font);
}

#[test]
fn coverage_has_the_size_and_place_of_the_letter_on_linux() {
    let fonts = open();
    let h = image(&fonts, "H", 200.0, 0, spec().font(DEJAVU));
    // Capitals are 1493 of 2048 high: 145.8 of 200, and stand on the line
    assert_eq!((h.color, h.h, h.top, h.pixels.len()), (false, 146, -146, (h.w * h.h) as usize));
    assert_eq!(h.pixels[(h.h / 2 * h.w + h.w / 2) as usize], 255);
    assert!(image(&fonts, " ", 200.0, 0, spec()).pixels.is_empty());
    // Quarters of a pixel move the middle of the coverage by that much. A slanted line has edges everywhere in a pixel.
    let mut first = 0.0;
    for sub in 0..4 {
        let i = image(&fonts, "/", 20.0, sub, spec().font(DEJAVU));
        let (mut sum, mut moment) = (0.0, 0.0);
        for row in i.pixels.chunks_exact(i.w as usize) {
            for (x, c) in row.iter().enumerate() {
                sum += f32::from(*c);
                moment += f32::from(*c) * (i.left as f32 + x as f32);
            }
        }
        if sub == 0 {
            first = moment / sum;
        }
        assert_near(moment / sum - first, sub as f32 * 0.25, 0.02);
    }
    let mut nothing = GlyphImage::DEFAULT;
    fonts.raster(1000, 1, 20.0, 0, &mut nothing);
    assert_eq!(nothing.w, 0);
    assert_eq!(fonts.failure(), "There's no font 1000");
}

#[test]
fn fonts_come_from_bytes_on_linux() {
    let fonts = open();
    assert!(fonts.add(&[1, 2, 3]).is_empty());
    // One that isn't installed, where WSL shows it
    let Ok(bytes) = fs::read("/mnt/c/Windows/Fonts/SegoeIcons.ttf") else { return };
    let icons = || spec().font("Segoe Fluent Icons");
    let before = shaped(&fonts, "\u{e713}", icons());
    assert_eq!(fonts.add(&bytes), ["Segoe Fluent Icons"]);
    let s = shaped(&fonts, "\u{e713}", icons());
    assert_ne!(s.glyphs[0].id, 0);
    assert_ne!(s.runs[0].font, before.runs[0].font);
    assert!(image(&fonts, "\u{e713}", 40.0, 0, icons()).w > 20);
}

#[test]
fn a_family_from_one_file_for_each_weight_by_both_of_its_names_on_linux() {
    if !fs::exists("/mnt/c/Windows/Fonts/seguisb.ttf").unwrap_or(false) {
        return;
    }
    let fonts = open();
    assert!(shaped(&fonts, "H", spec().font("Segoe UI")).missing);
    let names = ["segoeui", "seguisb", "segoeuib"].map(|file| {
        fonts.add(&fs::read(format!("/mnt/c/Windows/Fonts/{file}.ttf")).expect("it's next to the one that exists"))
    });
    assert_eq!(names, [vec!["Segoe UI"], vec!["Segoe UI", "Segoe UI Semibold"], vec!["Segoe UI"]]);
    let text = "Hamburgefonts";
    let got = [400u32, 600, 700].map(|w| width(&shaped(&fonts, text, spec().font("Segoe UI").weight(w).size(100.0))));
    assert!(got[0] < got[1] - 5.0 && got[1] < got[2] - 5.0);
    let semibold = shaped(&fonts, text, spec().font("Segoe UI Semibold").size(100.0));
    assert_eq!(width(&semibold), got[1]);
    assert!(!semibold.missing);
}

#[test]
fn names_nobody_has_on_linux() {
    let fonts = open();
    for font in ["", MONO, SERIF, "dejavu sans"] {
        assert!(!shaped(&fonts, "H", spec().font(font)).missing, "{font}");
    }
    assert!(shaped(&fonts, "H", spec().font("DejaVu Snas")).missing);
}
