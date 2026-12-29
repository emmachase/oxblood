use super::*;

fn image(w: u32, h: u32, color: bool, pixels: &[u8]) -> GlyphImage {
    GlyphImage { w, h, color, pixels: pixels.to_vec(), ..GlyphImage::DEFAULT }
}

#[test]
fn the_pixels_of_a_glyph_have_room_for_its_soft_edges() {
    // From 0.5 to 5.5 and 7.2 above the baseline to 2.1 below it
    let b = Bounds { x: 0.5, y: -2.1, w: 5.0, h: 9.3 };
    assert_eq!(pixel_area(b, 1.0, 0.0, 0.0), PixelArea { left: -1, w: 8, top: -9, h: 13 });
    // Twice as large it goes from 1.75 to 11.75, and from 14.4 above to 4.2 below
    assert_eq!(pixel_area(b, 2.0, 0.75, 0.0), PixelArea { left: 0, w: 13, top: -16, h: 22 });
    // 7.2 * 0.25 = 1.8 more on both sides
    let leaning = pixel_area(b, 1.0, 0.0, 0.25);
    assert_eq!((leaning.left, leaning.w), (-3, 12));
    assert_eq!(pixel_area(Bounds::default(), 1.0, 0.0, 0.0).w, 0);
}

#[test]
fn empty_rows_and_columns_are_cut_off() {
    let mut i = image(4, 3, false, &[0, 0, 0, 0, 0, 1, 2, 0, 0, 0, 3, 0]);
    (i.left, i.top) = (-1, -5);
    trim(&mut i);
    assert_eq!((i.w, i.h, i.left, i.top), (2, 2, 0, -4));
    assert_eq!(i.pixels, [1, 2, 0, 3]);
    trim(&mut i);
    assert_eq!(i.pixels.len(), 4);
    let mut color = image(2, 1, true, &[0, 0, 0, 0, 1, 2, 3, 9]);
    trim(&mut color);
    assert_eq!((color.w, color.left), (1, 1));
    assert_eq!(color.pixels, [1, 2, 3, 9]);
    let mut nothing = image(2, 1, false, &[0, 0]);
    trim(&mut nothing);
    assert_eq!((nothing.w, nothing.h, nothing.pixels.len()), (0, 0, 0));
}

#[test]
fn a_glyph_without_colors_in_a_font_with_colors_is_coverage() {
    let mut digit = image(2, 1, true, &[0, 0, 0, 40, 0, 0, 0, 255]);
    drop_black(&mut digit);
    assert!(!digit.color);
    assert_eq!(digit.pixels, [40, 255]);
    let mut face = image(1, 1, true, &[0, 9, 9, 40]);
    drop_black(&mut face);
    assert!(face.color);
    assert_eq!(face.pixels.len(), 4);
}
