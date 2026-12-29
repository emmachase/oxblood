//! These need DirectWrite and the fonts Windows 11 comes with.

use std::{ffi::c_void, fs, ptr, slice};

use oxblood_core::{MONO, SERIF};

use crate::com::{check, interface};

use super::{
    api::{AxisValue, FontFace, GlyphRun, Offset},
    choose::{WEIGHT_AXIS, wide},
    engine::Choice,
    *,
};

interface! {
    /// `IDWriteFactory5` again, with what makes an `IDWriteTextLayout`, only to compare with
    Layouts(0x958db99a_be2a_4f09_af7d_65189803d1d3) {
        15 unsafe fn format(
            family: *const u16, collection: *const c_void, weight: u32, style: u32, stretch: u32, size: f32,
            locale: *const u16, out: &mut Option<Com<Format>>,
        ) -> i32;
        18 unsafe fn layout(
            text: *const u16, length: u32, format: *const c_void, w: f32, h: f32, out: &mut Option<Com<Layout>>,
        ) -> i32;
        42 unsafe fn glyph_origins(
            run: &GlyphRun, measuring: u32, at: Offset, transform: *const c_void, out: *mut Offset,
        ) -> i32;
    }

    /// `IDWriteFactory6`
    VariableLayouts(0xf3744d80_21f7_42eb_b35d_995bc72fc223) {
        54 unsafe fn format(
            family: *const u16, collection: *const c_void, axes: *const AxisValue, count: u32, size: f32,
            locale: *const u16, out: &mut Option<Com<VariableFormat>>,
        ) -> i32;
    }

    /// `IDWriteTextFormat`
    Format(0x9c906818_31d7_4fd3_a151_7c5e225db55a) {}

    /// `IDWriteTextFormat3`
    VariableFormat(0x6d3b5641_e550_430d_a85b_b7bf48a93427) {
        42 safe fn set_automatic_axes(which: u32) -> i32;
    }

    /// `IDWriteTextLayout`
    Layout(0x53737037_6d14_410b_9bfe_0b182bb70961) {
        60 safe fn metrics(out: &mut LayoutMetrics) -> i32;
    }
}

/// `DWRITE_TEXT_METRICS`
#[derive(Default)]
#[repr(C)]
struct LayoutMetrics {
    left: f32,
    top: f32,
    width: f32,
    full_width: f32,
    height: f32,
    layout_w: f32,
    layout_h: f32,
    depth: u32,
    lines: u32,
}

const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
const ARABIC: &str = "\u{645}\u{631}\u{62d}\u{628}\u{627}";
const FONTS: &str = "C:/Windows/Fonts";

fn open() -> SystemFonts {
    SystemFonts::open().unwrap()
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

fn layout_width(e: &Engine, text: &str, family: &str, size: f32, weight: u32) -> f32 {
    let layouts: Com<Layouts> = e.factory.query("IDWriteFactory5").unwrap();
    let name = wide(family);
    // SAFETY: both texts end with a zero, and there needn't be a collection
    let format = Com::get("CreateTextFormat", |out| unsafe {
        layouts.format(name.as_ptr(), ptr::null(), weight, 0, 5, size, e.locale.as_ptr(), out)
    });
    width_in(&layouts, text, format.unwrap().as_raw())
}

/// `format` is any `IDWriteTextFormat`.
fn width_in(layouts: &Layouts, text: &str, format: *const c_void) -> f32 {
    let units: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the text has this length, and the callers have the format
    let layout = Com::get("CreateTextLayout", |out| unsafe {
        layouts.layout(units.as_ptr(), units.len() as u32, format, 100000.0, 1000.0, out)
    });
    let mut m = LayoutMetrics::default();
    check(layout.unwrap().metrics(&mut m), "GetMetrics").unwrap();
    m.full_width
}

/// With the optical size DirectWrite chooses by itself
fn variable_width(e: &Engine, text: &str, size: f32) -> f32 {
    let layouts: Com<VariableLayouts> = e.factory.query("IDWriteFactory6").unwrap();
    let name = wide("Segoe UI Variable");
    let axes = [AxisValue { tag: WEIGHT_AXIS, value: 400.0 }];
    // SAFETY: both texts end with a zero, there is one axis, and there needn't be a collection
    let format = Com::get("CreateTextFormat", |out| unsafe {
        layouts.format(name.as_ptr(), ptr::null(), axes.as_ptr(), 1, size, e.locale.as_ptr(), out)
    })
    .unwrap();
    check(format.set_automatic_axes(1), "SetAutomaticFontAxes").unwrap();
    width_in(&e.factory.query::<Layouts>("IDWriteFactory5").unwrap(), text, format.as_raw())
}

#[test]
fn text_is_as_wide_as_directwrites_own_layout() {
    let mut e = Engine::open().unwrap();
    let texts = [
        "Hello, world",
        "AVATAR Type To. Wa 1234",
        "The quick brown fox jumps over the lazy dog ",
        "a\u{301}e\u{308}",
        FAMILY,
        "ok \u{1f44d}\u{1f3fd} fine",
        ARABIC,
        "\u{4f60}\u{597d}, world",
        "123",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} (abc) 12",
        "\u{915}\u{93f}\u{924}\u{93e}\u{92c}",
    ];
    for text in texts {
        for size in [14.0, 33.5] {
            let mut out = Shaped::DEFAULT;
            e.shape(text, &spec().font("Segoe UI").size(size).weight(600u32), &mut out).unwrap();
            assert!(is_sound(&out, text), "{text}");
            assert_near(width(&out), layout_width(&e, text, "Segoe UI", size, 600), 0.02);
        }
    }
}

#[test]
fn marks_right_to_left_are_where_directwrite_draws_them() {
    let mut e = Engine::open().unwrap();
    // Two vowel signs, which sit on letters with an offset
    let text = "\u{643}\u{64e}\u{62a}\u{64e}\u{628}";
    let mut out = Shaped::DEFAULT;
    e.shape(text, &spec().font("Segoe UI").size(40.0), &mut out).unwrap();
    assert_eq!(out.runs.len(), 1);
    assert_eq!(out.runs[0].level, 1);
    assert_eq!(out.glyphs.len(), 5);
    // The same run as DirectWrite has it, first letter first. The memory still has it from shaping.
    let face: &FontFace = &e.faces[out.runs[0].font as usize].face;
    let run = GlyphRun {
        face,
        size: 40.0,
        count: 5,
        ids: e.glyphs.ids.as_ptr(),
        advances: e.glyphs.advances.as_ptr(),
        offsets: e.glyphs.offsets.as_ptr(),
        sideways: 0,
        level: 1,
    };
    let layouts: Com<Layouts> = e.factory.query("IDWriteFactory5").unwrap();
    let mut theirs = [Offset::default(); 5];
    // SAFETY: the run has five glyphs and there is room for five places, and there needn't be a transform
    let code = unsafe { layouts.glyph_origins(&run, 0, Offset::default(), ptr::null(), theirs.as_mut_ptr()) };
    check(code, "ComputeGlyphOrigins").unwrap();
    let mut pen = 0.0 - width(&out);
    for (g, theirs) in out.glyphs.iter().zip(theirs.iter().rev()) {
        assert_near(pen + g.dx, theirs.along, 0.01);
        assert_near(g.dy, theirs.up, 0.01);
        pen += g.advance;
    }
    assert!(out.glyphs.iter().any(|g| g.dx != 0.0 || g.dy != 0.0));
}

#[test]
fn ligatures_and_combined_characters_are_one_cluster() {
    let fonts = open();
    let plain = shaped(&fonts, "abc", spec());
    assert_eq!((plain.glyphs.len(), plain.runs.len()), (3, 1));
    // Calibri joins "ti".
    let joined = shaped(&fonts, "nation", spec().font("Calibri"));
    assert_eq!(joined.glyphs.len(), 5);
    assert_eq!((joined.glyphs[2].cluster, joined.glyphs[3].cluster), (2, 4));
    // A letter and an accent of two bytes
    let accent = shaped(&fonts, "e\u{301}x", spec());
    let (last, before) = accent.glyphs.split_last().unwrap();
    assert_eq!(last.cluster, 3);
    assert!(before.iter().all(|g| g.cluster == 0));
    // Three people and two joiners, 18 bytes
    let family = shaped(&fonts, &format!("{FAMILY}x"), spec());
    assert_eq!(family.runs.len(), 2);
    assert_eq!(family.runs[1].start, 18);
    assert!(family.glyphs[..family.runs[0].count as usize].iter().all(|g| g.cluster == 0));
    // Devanagari's short i is drawn before the letter it follows.
    let hindi = shaped(&fonts, "\u{915}\u{93f}", spec());
    assert_eq!(hindi.glyphs.iter().map(|g| g.cluster).collect::<Vec<_>>(), [0, 0]);
}

#[test]
fn pairs_are_kerned() {
    let fonts = open();
    let apart = width(&shaped(&fonts, "A", spec())) + width(&shaped(&fonts, "V", spec()));
    assert!(width(&shaped(&fonts, "AV", spec())) < apart - 0.2);
}

#[test]
fn advances_grow_with_the_size() {
    let fonts = open();
    let at = |size: f32| width(&shaped(&fonts, "Hamburgefons", spec().font("Segoe UI").size(size)));
    assert_near(at(110.0), at(11.0) * 10.0, 0.05);
}

#[test]
fn right_to_left_text_has_odd_levels_and_glyphs_from_the_left() {
    let fonts = open();
    let text = format!("{ARABIC} abc");
    let s = shaped(&fonts, &text, spec());
    assert_eq!(fonts.failure(), "");
    assert!(is_sound(&s, &text));
    assert_eq!(s.runs[0].level, 1);
    assert_eq!(s.runs.last().unwrap().level, 2);
    // The last letter is leftmost.
    assert_eq!((s.glyphs[0].cluster, s.glyphs[4].cluster), (8, 0));
    // In text that starts with Latin the Arabic is level 1 too, but the rest stays 0.
    let other = shaped(&fonts, &format!("abc {ARABIC}"), spec());
    assert_eq!((other.runs[0].level, other.runs.last().unwrap().level), (0, 1));
    // Letters join, so in the middle they look different than alone.
    let first = |text| shaped(&fonts, text, spec()).glyphs[0].id;
    assert_ne!(first("\u{628}"), first("\u{628}\u{628}"));
}

#[test]
fn other_fonts_help_out() {
    let fonts = open();
    let runs = |text| shaped(&fonts, text, spec()).runs.iter().map(|r| r.font).collect::<Vec<_>>();
    let s = shaped(&fonts, "a\u{4f60}\u{1f600}b", spec());
    let of = runs("a\u{4f60}\u{1f600}b");
    assert_eq!(of.len(), 4);
    assert_eq!(of[0], of[3]);
    assert_ne!(of[1], of[0]);
    assert_ne!(of[2], of[1]);
    assert!(s.glyphs.iter().all(|g| g.id != 0));
    // The same faces again keep their numbers.
    assert_eq!(s.runs.iter().map(|r| r.font).collect::<Vec<_>>(), of);
    // Nobody has this one.
    assert_eq!(runs("\u{10fffd}"), [of[0]]);
}

#[test]
fn families_weights_and_slants_are_found() {
    let fonts = open();
    let font = |spec| shaped(&fonts, "mmm", spec).runs[0].font;
    let usual = font(spec());
    assert_eq!(font(spec().font("No Such Family")), usual);
    assert_ne!(font(spec().font("Consolas")), usual);
    assert_eq!(font(spec().font("consolas")), font(spec().font("Consolas")));
    assert_ne!(font(spec().italic(true)), usual);
    // The interface font is variable, so weights without a name of their own exist too.
    let wide = |weight: u32| width(&shaped(&fonts, "mmm", spec().weight(weight)));
    assert!(wide(400) < wide(450) && wide(450) < wide(500));
    let mono = |text| width(&shaped(&fonts, text, spec().font("Consolas")));
    assert_eq!(mono("iii"), mono("mmm"));
}

#[test]
fn empty_text_still_has_a_lines_height() {
    let s = shaped(&open(), "", spec().font("Segoe UI").size(100.0));
    assert_eq!((s.runs.len(), s.glyphs.len()), (1, 0));
    // 2210 and 514 of 2048
    assert_near(s.runs[0].ascent, 107.91, 0.01);
    assert_near(s.runs[0].descent, 25.10, 0.01);
}

#[test]
fn control_characters_are_spaces() {
    let fonts = open();
    let s = shaped(&fonts, "a\tb", spec());
    assert_eq!(s.glyphs.len(), 3);
    assert_eq!(s.glyphs[1].id, shaped(&fonts, " ", spec()).glyphs[0].id);
}

#[test]
fn long_text_is_cut_into_runs() {
    let fonts = open();
    let long = "abcd".repeat(10000);
    let s = shaped(&fonts, &long, spec());
    assert!(is_sound(&s, &long));
    assert_eq!((s.runs.len(), s.glyphs.len()), (3, 40000));
    for text in ["abc\u{1f600}".repeat(9000), "\u{1f600}".repeat(9000)] {
        assert!(is_sound(&shaped(&fonts, &text, spec()), &text));
    }
}

#[test]
fn a_letter_is_as_tall_as_the_font_says() {
    let fonts = open();
    let h = image(&fonts, "H", 200.0, 0, spec().font("Segoe UI"));
    assert!(!h.color);
    assert_eq!(h.pixels.len(), (h.w * h.h) as usize);
    // Capitals are 1434 of 2048 high: 140 of 200
    assert!((140..=142).contains(&h.h), "{}", h.h);
    assert!((0..=1).contains(&(h.top + h.h as i32)));
    assert_eq!(h.pixels[(h.h / 2 * h.w + h.w / 2) as usize], 255);
    let space = image(&fonts, " ", 200.0, 0, spec());
    assert_eq!((space.w, space.h, space.pixels.len()), (0, 0, 0));
    let huge = image(&fonts, "H", 1000.0, 0, spec().font("Segoe UI"));
    assert!((700..=702).contains(&huge.h), "{}", huge.h);
    assert_eq!(huge.scale, 1.0);
}

#[test]
fn quarters_of_a_pixel_move_the_coverage() {
    let fonts = open();
    let centers = [0, 1, 2, 3].map(|sub| {
        let i = image(&fonts, "l", 20.0, sub, spec().font("Segoe UI"));
        let (mut sum, mut moment) = (0.0, 0.0);
        for row in i.pixels.chunks_exact(i.w as usize) {
            for (x, c) in row.iter().enumerate() {
                sum += f32::from(*c);
                moment += f32::from(*c) * (i.left as f32 + x as f32);
            }
        }
        assert!(sum > 0.0);
        moment / sum
    });
    // DirectWrite has a grid of its own of about a seventh of a pixel, so steps aren't quite the same.
    for pair in centers.windows(2) {
        assert_near(pair[1] - pair[0], 0.25, 0.12);
    }
    assert_near(centers[3] - centers[0], 0.75, 0.06);
}

#[test]
fn emoji_have_premultiplied_colors() {
    let i = image(&open(), "\u{1f600}", 40.0, 0, spec());
    assert!(i.color && i.w > 30 && i.h > 30);
    assert_eq!(i.pixels.len(), (i.w * i.h * 4) as usize);
    let (pixels, _) = i.pixels.as_chunks::<4>();
    assert!(pixels.iter().all(|&[b, g, r, a]| b <= a && g <= a && r <= a));
    // Yellow
    assert!(pixels.iter().any(|&[b, g, r, a]| a == 255 && r > 200 && g > 150 && b < 100));
}

#[test]
fn an_icon_font_from_a_file_or_bytes_works() {
    let fonts = open();
    let path = format!("{FONTS}/SegoeIcons.ttf");
    let icons = || spec().font("Segoe Fluent Icons");
    assert_eq!(fonts.add_file(&path).unwrap(), "Segoe Fluent Icons");
    let s = shaped(&fonts, "\u{e713}", icons());
    assert_eq!(s.glyphs.len(), 1);
    assert_ne!(s.glyphs[0].id, 0);
    assert_eq!(fonts.add_bytes(&fs::read(path).unwrap()).unwrap(), "Segoe Fluent Icons");
    let t = shaped(&fonts, "\u{e713}", icons());
    assert_ne!(t.runs[0].font, s.runs[0].font);
    assert_eq!(t.glyphs[0].id, s.glyphs[0].id);
    // Letters an icon font doesn't have come from another.
    let mixed = shaped(&fonts, "\u{e713} a", icons());
    assert_ne!(mixed.glyphs.last().unwrap().id, 0);
}

#[test]
fn a_file_that_isnt_there_fails() {
    assert_eq!(open().add_file("C:/no/such.ttf").unwrap_err().what, "CreateFontFileReference");
}

#[test]
fn a_family_from_one_file_for_each_weight_by_both_of_its_names() {
    let fonts = open();
    // What Windows itself makes of them, before the app has its own
    let text = "Hamburgefonts";
    let weights =
        || [300u32, 400, 600, 700].map(|weight| width(&shaped(&fonts, text, spec().font("Segoe UI").weight(weight))));
    let want = weights();
    assert!(want.windows(2).all(|w| w[0] != w[1]));
    let add = |file: &str| fonts.add(&fs::read(format!("{FONTS}/{file}.ttf")).unwrap());
    assert_eq!(add("segoeui"), ["Segoe UI"]);
    assert_eq!(add("seguisb"), ["Segoe UI", "Segoe UI Semibold"]);
    assert_eq!(add("segoeuib"), ["Segoe UI"]);
    assert_eq!(add("segoeuil"), ["Segoe UI", "Segoe UI Light"]);
    // Nothing is made bold: these are the fonts for it
    assert_eq!(weights(), want);
    let named = |name: &'static str| shaped(&fonts, text, spec().font(name));
    assert_eq!(width(&named("Segoe UI Semibold")), want[2]);
    assert_eq!(width(&named("Segoe UI Light")), want[0]);
    assert!(!named("Segoe UI Light").missing);
    assert!(fonts.add(&[1, 2, 3]).is_empty());
    assert_eq!(width(&named("Segoe UI Semibold")), want[2]);
}

/// The font with every `Segoe UI` in its names replaced by `name`, which has as many letters.
fn renamed(mut file: Vec<u8>, name: &str) -> Vec<u8> {
    let big_endian = |text: &str| text.bytes().flat_map(|b| [0, b]).collect::<Vec<u8>>();
    let (old, new) = (big_endian("Segoe UI"), big_endian(name));
    for i in 0..file.len() - old.len() {
        if file[i..].starts_with(&old) {
            file[i..i + new.len()].copy_from_slice(&new);
        }
    }
    file
}

#[test]
fn a_family_has_its_regular_weight_too_when_only_that_font_lacks_the_typographic_name() {
    let fonts = open();
    let weights = |font: &'static str| {
        [400u32, 600].map(|weight| width(&shaped(&fonts, "Hamburgefonts", spec().font(font).weight(weight))))
    };
    let want = weights("Segoe UI");
    // `Narrow` is a width for DirectWrite, so the family is called something else there
    for file in ["segoeui", "seguisb"] {
        let bytes = renamed(fs::read(format!("{FONTS}/{file}.ttf")).unwrap(), "X Narrow");
        assert_eq!(fonts.add(&bytes)[0], "X Narrow");
    }
    assert!(!shaped(&fonts, "Hamburgefonts", spec().font("X Narrow")).missing);
    assert_eq!(weights("X Narrow"), want);
}

#[test]
fn names_nobody_has_are_told() {
    let fonts = open();
    let no = shaped(&fonts, "Hamburg", spec().font("Segoe UI Semibald"));
    assert!(no.missing);
    assert_eq!(width(&no), width(&shaped(&fonts, "Hamburg", spec())));
    // Also when it's found in the list of those seen before
    assert!(shaped(&fonts, "H", spec().font("Segoe UI Semibald")).missing);
    for font in ["", MONO, SERIF, "Segoe UI Variable", "Calibri"] {
        assert!(!shaped(&fonts, "H", spec().font(font)).missing, "{font}");
    }
}

#[test]
fn the_users_gamma_and_contrast_come_from_windows() {
    let (gamma, grayscale) = open().contrast().unwrap();
    assert!((1.0..=2.2).contains(&gamma), "{gamma}");
    assert!(grayscale >= 0.0, "{grayscale}");
}

#[test]
fn glyphs_too_large_for_directwrite_come_smaller_with_a_scale() {
    let fonts = open();
    for px in [1500.0, 4000.0] {
        let h = image(&fonts, "H", px, 0, spec().font("Segoe UI"));
        assert!(h.scale > 1.0 && h.w * h.h > 450000 && h.w * h.h <= 524288, "{} x {} x {}", h.w, h.h, h.scale);
        assert_near(h.h as f32 * h.scale, px * 1434.0 / 2048.0, h.scale * 2.0);
        assert_near(h.top as f32 * h.scale, px * -1434.0 / 2048.0, h.scale * 2.0);
    }
    // All layers of an emoji are there, so it looks like the small one.
    let small = image(&fonts, "\u{1f600}", 500.0, 0, spec());
    let large = image(&fonts, "\u{1f600}", 1600.0, 0, spec());
    assert!(small.scale == 1.0 && large.scale > 1.0);
    assert_near(large.w as f32 * large.scale / small.w as f32, 3.2, 0.03);
    assert_eq!(large.pixels[((large.h / 2 * large.w + large.w / 2) * 4 + 3) as usize], 255);
    assert_eq!(image(&fonts, " ", 4000.0, 0, spec()).scale, 1.0);
    assert_eq!(fonts.failure(), "");
}

#[test]
fn features_change_glyphs() {
    let fonts = open();
    let tabular = || spec().features("tnum");
    assert!(width(&shaped(&fonts, "111", spec())) < width(&shaped(&fonts, "000", spec())) - 1.0);
    assert_near(width(&shaped(&fonts, "111", tabular())), width(&shaped(&fonts, "000", tabular())), 0.001);
    let calibri = || spec().font("Calibri");
    assert_eq!(shaped(&fonts, "nation", calibri()).glyphs.len(), 5);
    assert_eq!(shaped(&fonts, "nation", calibri().features("liga 0")).glyphs.len(), 6);
    // They reach every run, and other fonts don't mind them.
    let mixed = shaped(&fonts, "111 \u{4f60} 111", tabular());
    let one = shaped(&fonts, "0", tabular()).glyphs[0].advance;
    assert_near(mixed.glyphs[0].advance, one, 0.001);
    assert_near(mixed.glyphs.last().unwrap().advance, one, 0.001);
}

#[test]
fn axes_in_features_set_those_of_variable_fonts() {
    let fonts = open();
    let hamburg = |spec| shaped(&fonts, "Hamburg", spec);
    let usual = width(&hamburg(spec().font("Bahnschrift")));
    assert!(width(&hamburg(spec().font("Bahnschrift").features("wdth 75"))) < usual * 0.9);
    // The same as asking for the weight
    let heavy = hamburg(spec().features("wght 700")).runs[0].font;
    assert_eq!(heavy, hamburg(spec().weight(700u32)).runs[0].font);
    assert_ne!(heavy, hamburg(spec()).runs[0].font);
    // The font for large sizes is narrower.
    assert!(width(&hamburg(spec().features("opsz 36"))) < width(&hamburg(spec().features("opsz 5"))));
}

#[test]
fn generic_families_are_windows_fonts() {
    let fonts = open();
    let mono = |text| width(&shaped(&fonts, text, spec().font(MONO)));
    assert_near(mono("iii"), mono("mmm"), 0.001);
    let font = |name: &'static str| shaped(&fonts, "m", spec().font(name)).runs[0].font;
    assert_eq!(font(MONO), font("Cascadia Mono"));
    assert_eq!(font(SERIF), font("Georgia"));
}

#[test]
fn the_interface_font_has_the_optical_size_directwrite_would_choose() {
    let mut e = Engine::open().unwrap();
    for size in [8.0, 11.0, 12.0, 13.0, 14.0, 19.0, 20.0, 21.0, 32.0, 48.0, 100.0] {
        let mut out = Shaped::DEFAULT;
        e.shape("Hamburgefonstiv 123", &spec().size(size), &mut out).unwrap();
        assert_near(width(&out), variable_width(&e, "Hamburgefonstiv 123", size), size * 0.002);
    }
}

#[test]
fn widths_dont_jump_between_sizes_of_the_interface_font() {
    let fonts = open();
    let em = |size: f32| width(&shaped(&fonts, "Hamburgefons", spec().size(size))) / size;
    let mut before = em(10.0);
    for i in 41..130 {
        let now = em(i as f32 * 0.25);
        assert_near(now, before, 0.04);
        before = now;
    }
    // Beyond the ends of the axis it is one face.
    let font = |size: f32| shaped(&fonts, "a", spec().size(size)).runs[0].font;
    assert_eq!(font(60.0), font(90.0));
}

/// The font of every unit, as DirectWrite says for the whole text
fn asked_fonts(e: &mut Engine, c: &Choice) -> Vec<u32> {
    let mut out = Vec::new();
    while out.len() < e.text.units.len() {
        let (count, font) = e.map_font(out.len(), c).unwrap();
        out.resize(out.len() + count, font);
    }
    out
}

#[test]
fn remembered_fallbacks_are_what_directwrite_says_for_whole_texts() {
    let mut e = Engine::open().unwrap();
    // Joiners and the like by themselves aren't here: which font they get depends on the text around them.
    #[rustfmt::skip]
    let parts = [
        "a", " ", "1", "#", ".", "(", "abc 12 ", "1\u{20e3}", "#\u{fe0f}\u{20e3}", "\u{2764}\u{fe0f}", "\u{2603}\u{fe0e}", "\u{301}",
        "\u{2764}", "\u{1f44d}", "\u{1f3fd}", "\u{1f1e9}", "\u{1f1ea}", FAMILY, ARABIC, "\u{64e}", "\u{5e9}\u{5dc}",
        "\u{4f60}\u{597d}", "\u{3001}", "\u{3053}\u{3099}", "\u{c548}", "\u{1112}\u{1161}\u{11ab}", "\u{915}\u{93f}",
        "\u{94d}\u{937}", "\u{e01}\u{e33}", "\u{2192}", "\u{2026}", "\u{a0}", "\u{20000}", "\u{1d400}", "\u{e713}",
        "\u{10fffd}", "\u{2603}",
    ];
    for seed in 0u64..4 {
        let mut x = seed * 7919 + 17;
        for family in ["", "Calibri", "Segoe UI Emoji", "Segoe Fluent Icons"] {
            let mut choices = std::mem::take(&mut e.choices);
            let at = e.choose(&mut choices, &spec().font(family)).unwrap();
            let choice = &mut choices[at];
            for round in 0..200 {
                let mut text = String::new();
                for _ in 0..1 + round % 12 {
                    x = (x * 1103515245 + 12345) % 2147483648;
                    text.push_str(parts[x as usize / 65536 % parts.len()]);
                }
                e.text.load(&text);
                let asked = asked_fonts(&mut e, choice);
                e.text.fonts.clear();
                e.find_fonts(choice, &text).unwrap();
                assert_eq!(e.text.fonts, asked, "{family}: {}", text.escape_unicode());
            }
            e.choices = choices;
        }
    }
}

mod objects {
    use crate::dwrite::objects::{Props, Sink, Source};

    use super::*;

    /// Calls the objects through their tables, as DirectWrite does.
    #[test]
    fn answer_like_com_objects() {
        interface! {
            Asked(0x688e1a58_5094_47c8_adc8_fbcea60ae92b) {
                3 unsafe fn text_at(at: u32, out: *mut *const u16, length: *mut u32) -> i32;
                4 unsafe fn text_before(at: u32, out: *mut *const u16, length: *mut u32) -> i32;
                5 safe fn direction() -> u32;
            }
            Told(0x5810cd44_0ca0_4701_b3fa_bec5182ae4f6) {
                5 safe fn set_level(at: u32, length: u32, explicit: u8, level: u8) -> i32;
            }
        }
        let units = [97, 98, 99];
        let source = Source::new(&units, &[0], true);
        // SAFETY: it outlives the pointer and doesn't count
        let asked: Com<Asked> = unsafe { Com::from_raw((&raw const source).cast_mut().cast()) }.unwrap();
        assert!(asked.query::<Asked>("itself").is_ok());
        assert_eq!(asked.query::<Told>("another").unwrap_err().code, 0x80004002);
        assert_eq!(asked.direction(), 1);
        let text = |before: bool, at| {
            let (mut out, mut length) = (ptr::null(), 9);
            // SAFETY: there is room for both answers, and what it returns is inside of `units`
            unsafe {
                if before {
                    asked.text_before(at, &mut out, &mut length);
                } else {
                    asked.text_at(at, &mut out, &mut length);
                }
                (!out.is_null()).then(|| slice::from_raw_parts(out, length as usize).to_vec())
            }
        };
        assert_eq!((text(false, 1), text(false, 3)), (Some(vec![98, 99]), None));
        assert_eq!((text(true, 0), text(true, 2), text(true, 4)), (None, Some(vec![97, 98]), None));
        let mut props = [Props::default(); 3];
        let mut sink = Sink::new(&mut props);
        // SAFETY: as above
        let told: Com<Told> = unsafe { Com::from_raw((&raw mut sink).cast()) }.unwrap();
        assert_eq!(told.set_level(1, 2, 0, 5), 0);
        drop(told);
        assert_eq!(props.map(|p| p.level), [0, 5, 5]);
    }
}
