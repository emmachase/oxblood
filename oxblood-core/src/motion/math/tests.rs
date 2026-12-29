use crate::{test_support::*, *};

struct Swing {
    y: f64,
    v: f64,
}

/// The same spring by many tiny steps of a fourth-order Runge-Kutta, straight from the force.
fn swing_slowly(response: f64, zeta: f64, y0: f64, v0: f64, t: f64) -> Swing {
    let w = std::f64::consts::TAU / response;
    let steps = 20000;
    let h = t / f64::from(steps);
    let mut y = y0;
    let mut v = v0;
    for _ in 0..steps {
        let a1 = -w * w * y - 2.0 * zeta * w * v;
        let v2 = v + a1 * h * 0.5;
        let a2 = -w * w * (y + v * h * 0.5) - 2.0 * zeta * w * v2;
        let v3 = v + a2 * h * 0.5;
        let a3 = -w * w * (y + v2 * h * 0.5) - 2.0 * zeta * w * v3;
        let v4 = v + a3 * h;
        let a4 = -w * w * (y + v3 * h) - 2.0 * zeta * w * v4;
        y += h * (v + 2.0 * v2 + 2.0 * v3 + v4) / 6.0;
        v += h * (a1 + 2.0 * a2 + 2.0 * a3 + a4) / 6.0;
    }
    Swing { y, v }
}

#[test]
fn springs_match_a_small_step_integration_in_all_three_damping_cases() {
    // bounce 0.4 is a damping of 0.6, and -0.5 one of 2
    for (bounce, zeta) in [(0.4, 0.6), (0.0, 1.0), (-0.5, 2.0), (1.0, 0.0)] {
        for k in 1..6 {
            let t = f64::from(k) * 0.07;
            let real = swing_slowly(0.4, zeta, -100.0, 350.0, t);
            let s = spring_step(0.4, bounce, t as f32);
            assert!(near(s.yy * -100.0 + s.yv * 350.0, real.y as f32, 0.002));
            assert!(near(s.vy * -100.0 + s.vv * 350.0, real.v as f32, 0.03));
        }
    }
}

#[test]
fn a_spring_just_beside_critical_damping_behaves_like_a_critical_one() {
    let a = spring_step(0.4, 0.0, 0.1);
    for bounce in [0.0001, -0.0001, 0.0000005] {
        let b = spring_step(0.4, bounce, 0.1);
        assert!(near(a.yy, b.yy, 0.001) && near(a.yv, b.yv, 0.001));
    }
}

#[test]
fn a_critical_spring_is_where_the_formula_says_by_hand() {
    // response 2*pi means one radian per second: (1 + 1)/e of the way is left after a second
    let s = spring_step(std::f32::consts::TAU, 0.0, 1.0);
    assert!(near(s.yy, 0.7357589, 0.00001) && near(s.vv, 0.0, 0.00001) && near(s.vy, -0.3678794, 0.00001));
}

#[test]
fn bezier_curves_match_known_points() {
    // Through its middle by symmetry
    assert!(near(bezier_at(0.42, 0.0, 0.58, 1.0, 0.5).at, 0.5, 0.00001));
    // CSS `ease` is at 0.8024 halfway
    assert!(near(bezier_at(0.25, 0.1, 0.25, 1.0, 0.5).at, 0.8024, 0.0001));
    for i in 0..11 {
        let s = i as f32 / 10.0;
        assert!(near(bezier_at(0.3, 0.3, 0.7, 0.7, s).at, s, 0.00001));
    }
}

#[test]
fn the_slope_of_a_curve_is_its_derivative_also_for_extreme_handles() {
    for s in [0.1, 0.35, 0.8] {
        let h = 0.002;
        let c = bezier_at(0.9, 0.0, 0.1, 1.0, s);
        let d = (bezier_at(0.9, 0.0, 0.1, 1.0, s + h).at - bezier_at(0.9, 0.0, 0.1, 1.0, s - h).at) / (2.0 * h);
        assert!(near(c.slope, d, 0.02));
    }
    assert!(bezier_at(0.0, 1.0, 0.0, 1.0, 0.001).slope.is_finite());
}

#[test]
fn a_curve_that_takes_over_starts_with_the_speed_it_was_given_and_ends_at_rest_on_its_target() {
    let start = ease_step(bezier_at(0.0, 1.0, 0.2, 1.0, 0.0000001), 0.0000001, true);
    assert!(near(start.at, 0.0, 0.001) && near(start.rush_slope, 1.0, 0.001) && near(start.slope, 0.0, 0.01));
    let end = ease_step(bezier_at(0.4, 0.0, 0.2, 1.0, 1.0), 1.0, true);
    assert!(end.at == 1.0 && end.rush == 0.0);
}

#[test]
fn the_quick_cube_root_is_as_good_as_the_slow_one() {
    let mut x = 1.0e-9f32;
    while x < 2.0 {
        assert!((quick_cbrt(x) / x.cbrt() - 1.0).abs() < 0.0000004);
        x *= 1.37;
    }
    assert_eq!(quick_cbrt(0.0), 0.0);
}

#[test]
fn colors_survive_the_way_to_oklab_and_back() {
    for hex in [0xd11f3a, 0x000000, 0xffffff, 0x0000ff, 0x141113] {
        let c = rgb(hex).alpha(0.4);
        let back = from_moving(to_moving(c), CLEAR);
        assert!(near(back.r, c.r, 0.0008) && near(back.g, c.g, 0.0008) && near(back.b, c.b, 0.0008));
        assert!(near(back.a, 0.4, 0.00001));
    }
    // White is L 1 without color, and red is at the values its author gives
    let white = to_moving(WHITE);
    assert!(near(white[0], 1.0, 0.0001) && near(white[1], 0.0, 0.0001) && near(white[2], 0.0, 0.0001));
    let red = to_moving(rgb(0xff0000));
    assert!(near(red[0], 0.62796, 0.0001) && near(red[1], 0.22486, 0.0001) && near(red[2], 0.12585, 0.0001));
}

#[test]
fn a_color_that_fades_in_keeps_its_hue() {
    let red = rgb(0xd11f3a);
    let half = from_moving(to_moving(red).map(|x| x * 0.5), red);
    assert!(near(half.r, red.r, 0.001) && near(half.g, red.g, 0.001) && near(half.a, 0.5, 0.0001));
}
