use super::*;

#[test]
fn features_and_axes_are_read_as_in_css() {
    let s = parse_settings("tnum, ss01 2,liga 0 , wdth 87.5, \"calt\" off, 'zero' on");
    assert_eq!(s.len(), 6);
    // "tnum" with t in the highest byte
    assert_eq!(s[0], Setting { tag: 0x746e756d, value: 1.0 });
    assert_eq!(tag_text(s[0].tag), "tnum");
    assert_eq!([s[1].value, s[2].value, s[3].value], [2.0, 0.0, 87.5]);
    assert_eq!(tag_text(s[4].tag), "calt");
    assert_eq!([s[4].value, s[5].value], [0.0, 1.0]);
    assert_eq!(parse_settings("wght 5")[0].tag, WEIGHT_AXIS);
    assert_eq!(parse_settings("opsz 5")[0].tag, OPTICAL_AXIS);
}

#[test]
fn what_makes_no_sense_in_features_is_left_out() {
    assert!(parse_settings("").is_empty());
    assert!(parse_settings("tnumx, a, liga x, liga 1 2, ,").is_empty());
    let twice = parse_settings("liga 0, tnum, liga 1");
    assert_eq!(twice.len(), 2);
    assert_eq!(twice[1].value, 1.0);
}
