//! The shaders in shaders/ as DXIL.

pub(super) static MAIN_VS: &[u8] = include_bytes!("../../shaders/main_vs.dxil");
pub(super) static MAIN_PS: &[u8] = include_bytes!("../../shaders/main_ps.dxil");
pub(super) static BLUR_VS: &[u8] = include_bytes!("../../shaders/blur_vs.dxil");
pub(super) static BLUR_PS: &[u8] = include_bytes!("../../shaders/blur_ps.dxil");
pub(super) static GROW_PS: &[u8] = include_bytes!("../../shaders/grow_ps.dxil");
pub(super) static MIPS_PS: &[u8] = include_bytes!("../../shaders/mips_ps.dxil");
pub(super) static FRAME_PS: &[u8] = include_bytes!("../../shaders/frame_ps.dxil");
