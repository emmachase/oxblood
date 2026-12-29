use super::*;

fn put(a: &mut Atlas, glyph: char, px: u32) -> u32 {
    a.glyph(&MonoFonts, 1, glyph.into(), px * 16, 0)
}

/// The `i`th character from `first` on.
fn nth(first: char, i: u32) -> char {
    char::from_u32(u32::from(first) + i).unwrap()
}

fn key_of(glyph: char) -> u64 {
    glyph_key(1, glyph.into(), 320, 0)
}

fn small(max_pages: u32, now: u64) -> Atlas {
    Atlas { side: 64, max_pages, now, ..Atlas::DEFAULT }
}

#[test]
fn a_glyph_is_rasterized_once_and_has_an_empty_frame() {
    let mut a = Atlas::DEFAULT;
    let first = put(&mut a, 'a', 20);
    assert_eq!(put(&mut a, 'a', 20), first);
    assert_eq!(a.patches.len(), 1);
    // Mono makes 10 x 14 of 255, and the frame adds one on each side
    let p = &a.patches[0];
    assert_eq!((p.w, p.h, p.x, p.y, p.page, p.color), (12, 16, 0, 0, 0, false));
    assert_eq!(p.pixels.len(), 12 * 16);
    assert_eq!([0, 12, 13, 22, 23].map(|i| p.pixels[i]), [0, 0, 255, 255, 0]);
    assert_eq!((p.pixels[15 * 12 + 5], p.pixels[14 * 12 + 5]), (0, 255));
    let s = a.slots[first as usize];
    assert_eq!((s.at, s.size, s.top), (1 | (1 << 16), 10 | (14 << 16), -14.0));
}

#[test]
fn font_size_and_quarter_each_make_a_glyph_of_their_own() {
    let mut a = Atlas::DEFAULT;
    for (font, px16, sub) in [(1, 320, 0), (1, 320, 1), (1, 321, 0), (2, 320, 0)] {
        a.glyph(&MonoFonts, font, 'a'.into(), px16, sub);
    }
    assert_eq!(a.patches.len(), 4);
    // Behind each other on one shelf
    assert_eq!((a.patches[1].x, a.patches[3].x, a.shelves.len()), (12, 36, 1));
}

#[test]
fn a_space_takes_no_room() {
    let mut a = Atlas::DEFAULT;
    let s = put(&mut a, ' ', 20);
    assert_eq!(a.slots[s as usize].w, 0.0);
    assert!(a.patches.is_empty());
    assert_eq!(put(&mut a, ' ', 20), s);
}

#[test]
fn the_shelf_unused_for_longest_makes_room() {
    // 64 x 64 with one page: 4 shelves of 16, each with 5 glyphs of 12
    let mut a = small(1, 0);
    for i in 0..20 {
        a.now = u64::from(i / 5) + 1;
        assert_ne!(put(&mut a, nth('A', i), 20), NIL);
    }
    assert_eq!(a.shelves.len(), 4);
    // The first shelf is used again, so the second one is oldest
    a.now = 5;
    for i in 0..5 {
        put(&mut a, nth('A', i), 20);
    }
    a.now = 6;
    a.patches.clear();
    let new = put(&mut a, 'z', 20);
    assert_eq!(a.slots[new as usize].shelf, 1);
    assert_eq!((a.patches.len(), a.patches[0].x, a.patches[0].y), (1, 0, 16));
    assert_ne!(a.find(key_of('A')), NIL);
    assert_eq!(a.find(key_of('F')), NIL);
    assert_ne!(a.find(key_of('K')), NIL);
}

#[test]
fn what_this_frame_uses_is_never_thrown_out() {
    let mut a = small(1, 1);
    for i in 0..20 {
        assert_ne!(put(&mut a, nth('A', i), 20), NIL);
    }
    assert_eq!(put(&mut a, 'z', 20), NIL);
    a.now = 2;
    assert_ne!(put(&mut a, 'z', 20), NIL);
}

#[test]
fn low_shelves_give_way_to_a_high_glyph() {
    let mut a = small(1, 1);
    for i in 0..20 {
        put(&mut a, nth('A', i), 20);
    }
    a.now = 2;
    let big = put(&mut a, 'B', 60);
    assert_ne!(big, NIL);
    assert_eq!(a.slots[big as usize].at, 1 | (1 << 16));
    assert_eq!(a.find(key_of('A')), NIL);
}

#[test]
fn a_new_page_comes_before_throwing_out_what_was_just_used() {
    let mut a = small(2, 1);
    for i in 0..20 {
        put(&mut a, nth('A', i), 20);
    }
    a.now = 2;
    let s = put(&mut a, 'z', 20);
    assert_eq!(a.slots[s as usize].page, 1);
    assert_ne!(a.find(key_of('A')), NIL);
}

/// Can't make glyphs higher than 100 px, and gives a picture of half the size instead.
struct Halving;

impl Fonts for Halving {
    fn shape(&self, _text: &str, _spec: &TextSpec, _out: &mut Shaped) {}

    fn raster(&self, _font: u32, _glyph: u32, px: f32, _sub: u32, out: &mut GlyphImage) {
        out.scale = if px > 100.0 { 2.0 } else { 1.0 };
        out.w = (px / out.scale) as u32;
        out.h = out.w;
        out.pixels = vec![0; (out.w * out.h) as usize];
    }

    fn add(&self, _file: &[u8]) -> Vec<String> {
        Vec::new()
    }
}

#[test]
fn what_the_system_or_a_page_has_no_room_for_is_made_smaller_and_drawn_larger() {
    let put = |a: &mut Atlas, glyph: char, px: u32| {
        let slot = a.glyph(&Halving, 1, glyph.into(), px * 16, 0);
        a.slots[slot as usize]
    };
    let mut a = Atlas::DEFAULT;
    let s = put(&mut a, 'a', 200);
    assert_eq!((s.w, s.grow), (100.0, 2.0));
    // 200 and 100 don't fit on a page of 64, 50 does
    let t = put(&mut small(ATLAS_PAGES, 0), 'a', 200);
    assert_eq!((t.w, t.grow), (50.0, 4.0));
    // It's back to normal for the next
    assert_eq!(put(&mut a, 'b', 20).grow, 1.0);
}

#[test]
fn low_glyphs_share_a_shelf_that_was_made_for_high_ones() {
    // 64 x 64 with one page: 2 shelves of 32, then 10 glyphs of 12 x 16 that fit on them
    let mut a = small(1, 1);
    for i in 0..4 {
        assert_ne!(put(&mut a, nth('A', i), 40), NIL);
    }
    assert_eq!((a.shelves.len(), a.shelves[0].h), (2, 32));
    a.now = 2;
    for i in 0..10 {
        assert_ne!(put(&mut a, nth('a', i), 20), NIL);
    }
    // And the high ones can have it back
    a.now = 3;
    for i in 0..4 {
        assert_ne!(put(&mut a, nth('A', i), 40), NIL);
    }
}
