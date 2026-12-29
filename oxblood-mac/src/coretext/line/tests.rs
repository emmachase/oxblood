use super::*;

const ARABIC: &str = "\u{645}\u{631}\u{62d}\u{628}\u{627}";

fn load(text: &str) -> Units {
    let mut units = Units::default();
    units.load(text);
    units
}

#[test]
fn text_becomes_utf16_that_knows_its_bytes_and_clusters() {
    // A tab, e and an accent of two bytes, an emoji of four
    let u = load("a\te\u{301}\u{1f600}b");
    assert_eq!(u.text, [97, 32, 101, 0x301, 0xd83d, 0xde00, 98]);
    assert_eq!(u.bytes, [0, 1, 2, 3, 5, 5, 9]);
    assert_eq!(u.clusters, [0, 1, 2, 2, 5, 5, 9]);
    assert!(!u.rtl);
}

#[test]
fn the_first_letter_gives_a_line_its_direction() {
    let mut u = Units::default();
    for (text, rtl) in [
        (&*format!("12 {ARABIC} abc"), true),
        (&*format!("(abc) {ARABIC}"), false),
        ("", false),
        ("\u{661} abc", false),
        ("\u{5d0}", true),
    ] {
        u.load(text);
        assert_eq!(u.rtl, rtl, "{text}");
    }
}

#[test]
fn levels_follow_from_the_order_pieces_are_seen_in() {
    let levels = |seen: &[(usize, bool)], rtl| levels_of(seen.iter().copied(), rtl).collect::<Vec<u8>>();
    // One direction
    assert_eq!(levels(&[(0, false)], false), [0]);
    assert_eq!(levels(&[(0, true)], true), [1]);
    // "abc ARABIC def": the letters stay where they are
    assert_eq!(levels(&[(0, false), (1, true), (2, false)], false), [0, 1, 0]);
    // "abc ARABIC 12 ARABIC def": seen as abc ARABIC2 12 ARABIC1 def
    assert_eq!(levels(&[(0, false), (3, true), (2, false), (1, true), (4, false)], false), [0, 1, 2, 1, 0]);
    // "abc ١٢ ARABIC": the number is seen to the right of the word after it
    assert_eq!(levels(&[(0, false), (2, false), (1, true)], false), [0, 2, 1]);
    // "ARABIC abc 12", from right to left: all else is a level up
    assert_eq!(levels(&[(1, true), (0, false)], true), [1, 2]);
    // Two fonts in the word are two pieces from right to left
    assert_eq!(levels(&[(0, false), (2, true), (1, true), (3, false)], false), [0, 1, 1, 0]);
}

fn with(clusters: &[u32]) -> Vec<Glyph> {
    clusters.iter().map(|c| Glyph::new(1, 1.0, *c)).collect()
}

fn read(glyphs: &[Glyph]) -> Vec<u32> {
    glyphs.iter().map(|g| g.cluster).collect()
}

#[test]
fn clusters_of_glyphs_that_changed_places_become_one() {
    let mut glyphs = with(&[9, 0, 3, 0, 6]);
    // The first belongs to another run.
    order_clusters(&mut glyphs[1..], false);
    assert_eq!(read(&glyphs), [9, 0, 0, 0, 6]);
    let mut glyphs = with(&[6, 0, 3, 0]);
    order_clusters(&mut glyphs, true);
    assert_eq!(read(&glyphs), [6, 0, 0, 0]);
    order_clusters(&mut [], true);
}

fn at(x: f64) -> Pair {
    Pair { x, y: 0.0 }
}

#[test]
fn pieces_become_runs_in_the_order_of_the_text() {
    // "ab", three letters of Hebrew, "c". Seen from the left: a b, the Hebrew from its end, c.
    let text = "ab\u{5d0}\u{5d1}\u{5d2}c";
    let line = Line {
        pieces: vec![
            Piece { font: 3, first: 0, count: 2, start: 0, rtl: false },
            Piece { font: 5, first: 2, count: 3, start: 2, rtl: true },
            Piece { font: 3, first: 5, count: 1, start: 5, rtl: false },
        ],
        ids: vec![10, 11, 22, 21, 20, 12],
        // The middle letter of the Hebrew is moved 1 right and 2 up.
        places: vec![at(0.0), at(5.0), at(11.0), Pair { x: 19.0, y: 2.0 }, at(25.0), at(32.0)],
        advances: vec![at(5.0), at(6.0), at(7.0), at(7.0), at(7.0), at(5.0)],
        units: vec![0, 1, 4, 3, 2, 5],
    };
    let mut out = Shaped::DEFAULT;
    give_runs(&line, &load(text), text.len(), &mut out);
    assert_eq!((out.runs.len(), out.glyphs.len()), (3, 6));
    let r = out.runs[1];
    assert_eq!((r.font, r.first, r.count, r.start, r.end, r.level), (5, 2, 3, 2, 8, 1));
    assert_eq!((out.runs[0].level, out.runs[2].level), (0, 0));
    assert_eq!((out.runs[2].start, out.runs[2].end), (8, 9));
    let g = out.glyphs[3];
    assert_eq!((g.id, g.cluster), (21, 4));
    assert_eq!((g.advance, g.dx, g.dy), (7.0, 1.0, -2.0));
    assert_eq!((out.glyphs[2].cluster, out.glyphs[4].cluster), (6, 2));
    assert_eq!((out.glyphs[4].dx, out.glyphs[5].dx), (0.0, 0.0));
}

#[test]
fn right_to_left_lines_have_their_first_run_last() {
    // Two letters of Hebrew, a space and "a", seen as "a", the space and the Hebrew
    let text = "\u{5d0}\u{5d1} a";
    let line = Line {
        pieces: vec![
            Piece { font: 1, first: 0, count: 1, start: 3, rtl: false },
            Piece { font: 2, first: 1, count: 3, start: 0, rtl: true },
        ],
        ids: vec![7, 3, 21, 20],
        places: vec![at(0.0), at(6.0), at(9.0), at(17.0)],
        advances: vec![at(6.0), at(3.0), at(8.0), at(8.0)],
        units: vec![3, 2, 1, 0],
    };
    let mut out = Shaped::DEFAULT;
    give_runs(&line, &load(text), text.len(), &mut out);
    assert_eq!(out.runs.len(), 2);
    let (a, b) = (out.runs[0], out.runs[1]);
    assert_eq!((a.level, a.start, a.end, a.font), (1, 0, 5, 2));
    assert_eq!((b.level, b.start, b.end, b.first), (2, 5, 6, 3));
    assert!(out.glyphs.iter().all(|g| g.dx == 0.0 && g.dy == 0.0));
    assert_eq!((out.glyphs[0].cluster, out.glyphs[2].cluster), (4, 0));
}
