use crate::*;

/// What a renderer does: finds the band, then counts the curves to the right of the point.
fn wound(b: &Bands, p: Vec2) -> i32 {
    if p.y < b.boxed.y || p.y >= b.boxed.bottom() {
        return 0;
    }
    let band = (((p.y - b.boxed.y) / b.step) as usize).min(b.first.len() - 2);
    let mut turns = 0;
    for &i in &b.list[b.first[band] as usize..b.first[band + 1] as usize] {
        let c = b.curves[i as usize];
        let down = c.p2.y > c.p0.y;
        let (lo, hi) = if down { (c.p0.y, c.p2.y) } else { (c.p2.y, c.p0.y) };
        if p.y < lo || p.y >= hi {
            continue;
        }
        // Monotone, so halving finds the one place
        let on_curve = |t| toward(toward(c.p0, c.p1, t), toward(c.p1, c.p2, t), t);
        let mut t0 = 0.0;
        let mut t1 = 1.0;
        for _ in 0..24 {
            let t = (t0 + t1) * 0.5;
            if (on_curve(t).y <= p.y) == down {
                t0 = t;
            } else {
                t1 = t;
            }
        }
        if on_curve(t0).x > p.x {
            turns += if down { 1 } else { -1 };
        }
    }
    turns
}

/// The same by brute force from a fine polygon.
fn wound_slowly(points: &[Vec2], parts: &[PathPart], p: Vec2) -> i32 {
    let mut turns = 0;
    for part in parts {
        let corners = &points[part.from as usize..part.to as usize];
        for (i, &a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            if (a.y <= p.y) == (b.y <= p.y) {
                continue;
            }
            if a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) > p.x {
                turns += if b.y > a.y { 1 } else { -1 };
            }
        }
    }
    turns
}

fn read(svg: &str) -> Path {
    let mut d = Path::DEFAULT;
    d.svg(svg);
    d
}

fn check_fill(svg: &str, k: f32) -> bool {
    let d = read(svg);
    let m = PathMap { k, at: vec2(3.3, 7.7) };
    let mut b = Bands::DEFAULT;
    outline_curves(&d.ops, m, 0.02, &mut b.curves);
    b.sort();
    let mut points = vec![];
    let mut parts = vec![];
    outline_points(&d.ops, m, 0.001, &mut points, &mut parts);
    let mut inside = 0;
    let mut wrong = 0;
    for iy in 0..120 {
        for ix in 0..120 {
            let p = vec2(
                b.boxed.x - 2.0 + (b.boxed.w + 4.0) * (ix as f32 + 0.37) / 120.0,
                b.boxed.y - 2.0 + (b.boxed.h + 4.0) * (iy as f32 + 0.41) / 120.0,
            );
            let slow = wound_slowly(&points, &parts, p);
            if slow != 0 {
                inside += 1;
            }
            if wound(&b, p) != slow {
                wrong += 1;
            }
        }
    }
    // Points that sit within the allowed distance of the outline may differ
    inside > 200 && wrong <= 12
}

#[test]
fn bands_say_the_same_as_brute_force_about_whats_inside() {
    // A heart of arcs and curves, a ring with a hole the other way around, a star that crosses itself
    assert!(check_fill("M12 21C5 15 2 12 2 8a5 5 0 0 1 10-1.5A5 5 0 0 1 22 8c0 4-3 7-10 13z", 4.0));
    assert!(check_fill("M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 4a6 6 0 1 1 0 12 6 6 0 0 1 0-12z", 9.0));
    assert!(check_fill("M12 1 18 22 1 8H23L6 22Z", 5.0));
    assert!(check_fill("M0 0Q20 40 40 0T80 0V50H0", 2.0));
}

#[test]
fn every_curve_is_monotone_in_y() {
    let d = read("M0 0C10 50 20-50 30 10S50 90 60 0Q70-20 80 5A20 7 30 1 0 30 60z");
    let mut curves = vec![];
    outline_curves(&d.ops, PathMap { k: 3.0, ..PathMap::DEFAULT }, 0.05, &mut curves);
    assert!(curves.len() > 10);
    for c in curves {
        assert!((c.p0.y <= c.p1.y && c.p1.y <= c.p2.y) || (c.p0.y >= c.p1.y && c.p1.y >= c.p2.y));
    }
}

#[test]
fn svg_numbers_need_no_space_between_them() {
    let d = read("m1.5.5-2-3e1 1,1h2v-1z");
    let line = |x, y| PathOp { c: vec2(x, y), ..PathOp::new(PathVerb::Line) };
    assert_eq!(d.ops.len(), 6);
    assert_eq!(d.ops[0], PathOp { c: vec2(1.5, 0.5), ..PathOp::new(PathVerb::Move) });
    assert_eq!(d.ops[1], line(-0.5, -29.5));
    assert_eq!(d.ops[2], line(0.5, -28.5));
    assert_eq!(d.ops[3], line(2.5, -28.5));
    assert_eq!(d.ops[4], line(2.5, -29.5));
    assert_eq!(d.ops[5].verb, PathVerb::Close);
}

#[test]
fn smooth_curves_reflect_the_last_control_point() {
    let d = read("M0 0C1 2 3 4 5 5s3 1 4 0Q10 0 12 2t2 0");
    assert_eq!(d.ops[2], PathOp { verb: PathVerb::Cubic, a: vec2(7.0, 6.0), b: vec2(8.0, 6.0), c: vec2(9.0, 5.0) });
    assert_eq!(d.ops[4], PathOp { a: vec2(14.0, 4.0), c: vec2(14.0, 2.0), ..PathOp::new(PathVerb::Quad) });
}

#[test]
fn arc_flags_can_stick_together_and_the_arc_goes_the_right_way_around() {
    let d = read("M0 0a5 5 0 0110 0");
    // Clockwise on screen from left to right goes over the top
    let mut points = vec![];
    let mut parts = vec![];
    outline_points(&d.ops, PathMap::DEFAULT, 0.01, &mut points, &mut parts);
    let mut top = 0.0f32;
    for p in &points {
        assert!((vec2(p.x - 5.0, p.y).length() - 5.0).abs() < 0.01);
        top = top.min(p.y);
    }
    assert!((top + 5.0).abs() < 0.02);
    assert_eq!(points.last(), Some(&vec2(10.0, 0.0)));
}

#[test]
fn a_broken_path_keeps_what_came_before_the_mistake() {
    assert_eq!(read("M0 0L5 5L7 x").ops.len(), 2);
}
