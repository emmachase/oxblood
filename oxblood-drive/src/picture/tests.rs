use crate::{png::decode, *};

/// Every pixel different, so mistakes in rows and columns show.
fn pattern(w: usize, h: usize) -> Picture {
    let mut p = picture(w, h, 0);
    for y in 0..h {
        for x in 0..w {
            p.set(x, y, ((x * 40) << 24 | (y * 60) << 16 | (x * y) << 8 | 255) as u32);
        }
    }
    p
}

#[test]
fn a_png_comes_back_as_it_was() {
    let p = pattern(5, 3);
    let q = decode(&p.to_png()).unwrap();
    assert!(q.w == 5 && q.h == 3 && q.rgba == p.rgba);
}

#[test]
fn a_png_has_the_chunks_and_checksums_every_reader_wants() {
    let png = picture(1, 1, 0xff0000ff).to_png();
    assert_eq!(&png[12..16], b"IHDR");
    // The checksum of the empty last chunk is the same in every PNG
    assert!(png.ends_with(b"\xae\x42\x60\x82"));
}

#[test]
fn what_isnt_a_png_is_refused() {
    let bad = decode(b"GIF89a and then some more bytes to be long enough").unwrap_err();
    assert_eq!(bad.why, "not a PNG file");
}

#[test]
fn cropping_stops_at_the_edge() {
    let c = pattern(5, 3).crop(3, 1, 10, 10);
    assert!(c.w == 2 && c.h == 2);
    assert!(c.at(0, 0) == pattern(5, 3).at(3, 1) && c.at(1, 1) == pattern(5, 3).at(4, 2));
}

#[test]
fn enlarging_repeats_pixels_and_shrinking_undoes_it() {
    let p = pattern(3, 2);
    let big = p.enlarge(3);
    assert!(big.w == 9 && big.h == 6 && big.at(8, 5) == p.at(2, 1) && big.at(2, 3) == p.at(0, 1));
    assert_eq!(big.shrink(3).rgba, p.rgba);
}

#[test]
fn a_comparison_finds_the_box_around_what_changed() {
    let a = picture(10, 10, 0x000000ff);
    let mut b = picture(10, 10, 0x000000ff);
    b.set(2, 3, 0x080000ff);
    b.set(6, 4, 0x00ff00ff);
    let d = a.compare(&b, 0);
    assert!(d.pixels == 2 && d.most == 255 && d.x == 2 && d.y == 3 && d.w == 5 && d.h == 2);
    assert_eq!(a.compare(&b, 8).pixels, 1);
    assert_eq!(a.differences(&b, 8).at(6, 4), 0xff0033ff);
}

#[test]
fn a_sheet_holds_every_picture_under_its_number() {
    let sheet = contact_sheet(&[picture(100, 50, 0xff0000ff), picture(100, 50, 0x00ff00ff)], &[0, 50], 1600);
    // Two of them next to each other: 8 around, 16 for the number
    assert!(sheet.w == 224 && sheet.h == 82);
    assert!(sheet.at(8, 24) == 0xff0000ff && sheet.at(116, 24) == 0x00ff00ff);
    // The top left of the 5
    assert_eq!(sheet.at(116, 8), 0xffffffff);
}
