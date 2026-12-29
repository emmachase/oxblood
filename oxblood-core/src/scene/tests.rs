use std::mem::size_of;

use crate::*;

#[test]
fn gpu_records_have_the_size_the_shaders_expect() {
    assert_eq!(size_of::<Quad>(), 48);
    assert_eq!(size_of::<Clip>(), 48);
    assert_eq!(size_of::<Affine>(), 48);
}

#[test]
fn colors_pack_with_red_lowest() {
    assert_eq!(rgb(0x112233).pack(), 0xff332211);
}
