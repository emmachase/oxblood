//! The shaders in shaders/ as SPIR-V.

/// Vulkan reads code as numbers of 4 bytes.
#[repr(C, align(4))]
struct Aligned<T: ?Sized>(T);

macro_rules! spirv {
    ($file:literal) => {{
        static CODE: &Aligned<[u8]> = &Aligned(*include_bytes!(concat!("../../shaders/", $file)));
        &CODE.0
    }};
}

pub(super) static MAIN_VS: &[u8] = spirv!("main_vs.spv");
pub(super) static MAIN_PS: &[u8] = spirv!("main_ps.spv");
pub(super) static BLUR_VS: &[u8] = spirv!("blur_vs.spv");
pub(super) static BLUR_PS: &[u8] = spirv!("blur_ps.spv");
pub(super) static GROW_PS: &[u8] = spirv!("grow_ps.spv");
pub(super) static MIPS_PS: &[u8] = spirv!("mips_ps.spv");
