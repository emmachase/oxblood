use crate::*;

#[test]
fn hex_colors_keep_their_channels() {
    let c = rgb(0xb3001b);
    assert!(c.r == 179.0 / 255.0 && c.g == 0.0 && c.b == 27.0 / 255.0 && c.a == 1.0);
}

#[test]
fn white_on_black_has_the_highest_contrast() {
    assert!(contrast(WHITE, BLACK) > 20.9);
}

#[test]
fn a_color_that_isnt_set_falls_back() {
    assert!(!NO_COLOR.is_set());
    assert_eq!(NO_COLOR.or_else(WHITE).r, 1.0);
}

#[test]
fn rectangles_that_are_apart_share_nothing() {
    assert!(rect(0.0, 0.0, 10.0, 10.0).intersect(rect(20.0, 0.0, 5.0, 5.0)).is_empty());
}
