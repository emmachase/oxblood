use super::{super::choose::optical_steps, *};

#[test]
fn features_and_axes_are_read_as_in_css() {
    let s = parse_settings("tnum, ss01 2,liga 0 , wdth 87.5, \"calt\" off, 'zero' on");
    assert_eq!(s.len(), 6);
    // "tnum" with t in the lowest byte
    assert_eq!(s[0], Setting { tag: 0x6d756e74, value: 1.0 });
    assert_eq!((s[1].value, s[2].value, s[3].value), (2.0, 0.0, 87.5));
    assert_eq!(s[4], Setting { tag: 0x746c6163, value: 0.0 });
    assert_eq!(s[5].value, 1.0);
}

#[test]
fn what_makes_no_sense_in_features_is_left_out() {
    assert_eq!(parse_settings(""), []);
    assert_eq!(parse_settings("tnumx, a, liga x, liga 1 2, ,"), []);
    let twice = parse_settings("liga 0, tnum, liga 1");
    assert_eq!(twice.len(), 2);
    assert_eq!(twice[1].value, 1.0);
}

#[test]
fn optical_sizes_are_quarter_points() {
    // 14 pixels are 10.5 points
    assert_eq!((optical_steps(14.0), optical_steps(12.0), optical_steps(14.1)), (42, 36, 42));
}
