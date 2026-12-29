use oxblood_core::rect;

use super::*;

#[test]
fn edges_are_the_first_points_of_a_window_and_corners_reach_further() {
    // 300 by 200, and y goes up
    for (x, y, edge) in [
        (1.0, 100.0, LEFT),
        (298.0, 100.0, RIGHT),
        (150.0, 1.0, BOTTOM),
        (150.0, 199.0, TOP),
        (150.0, 100.0, 0),
        (4.0, 100.0, 0),
        (1.0, 190.0, LEFT | TOP),
        (290.0, 1.0, RIGHT | BOTTOM),
        (10.0, 10.0, 0),
        (-3.0, 100.0, LEFT),
        (299.0, 202.0, RIGHT | TOP),
    ] {
        assert_eq!(edge_at(Pair { x, y }, 300.0, 200.0), edge, "{x} {y}");
    }
}

const FROM: Bounds = Bounds { x: 100.0, y: 50.0, w: 300.0, h: 200.0 };

fn bounds(x: f64, y: f64, w: f64, h: f64) -> Bounds {
    Bounds { x, y, w, h }
}

#[test]
fn a_pulled_edge_leaves_the_other_side_where_it_is() {
    let pull = |edge| pulled(FROM, edge, Pair { x: 20.0, y: 10.4 }, Limits::default(), 28.0);
    assert_eq!(pull(RIGHT), bounds(100.0, 50.0, 320.0, 200.0));
    assert_eq!(pull(LEFT), bounds(120.0, 50.0, 280.0, 200.0));
    assert_eq!(pull(TOP), bounds(100.0, 50.0, 300.0, 210.0));
    // Up by 10.4 makes it 189.6 high, which is 190
    assert_eq!(pull(BOTTOM), bounds(100.0, 60.0, 300.0, 190.0));
}

#[test]
fn limits_are_about_the_inside_and_the_edge_stops_there() {
    let limits = Limits { min_w: 250.0, min_h: 100.0, max_w: 350.0, max_h: 180.0 };
    let far = Pair { x: 500.0, y: 500.0 };
    // The bar is 28: at least 128 and at most 208 high
    assert_eq!(pulled(FROM, LEFT | BOTTOM, far, limits, 28.0), bounds(150.0, 122.0, 250.0, 128.0));
    assert_eq!(pulled(FROM, RIGHT | TOP, far, limits, 28.0), bounds(100.0, 50.0, 350.0, 208.0));
    // Without limits something is left
    assert_eq!(pulled(FROM, RIGHT, Pair { x: -900.0, y: 0.0 }, Limits::default(), 0.0).w, 1.0);
}

#[test]
fn the_last_area_at_a_point_counts() {
    let areas = [
        Area { part: Part::Bar, rect: rect(0.0, 0.0, 300.0, 32.0) },
        Area { part: Part::Inside, rect: rect(100.0, 4.0, 50.0, 24.0) },
        Area { part: Part::Close, rect: rect(270.0, 0.0, 30.0, 32.0) },
    ];
    assert_eq!(part_at(&areas, 50.0, 10.0), Part::Bar);
    assert_eq!(part_at(&areas, 120.0, 10.0), Part::Inside);
    assert_eq!(part_at(&areas, 280.0, 31.0), Part::Close);
    assert_eq!(part_at(&areas, 280.0, 32.0), Part::Inside);
}
