//! The shaders as text, which Metal compiles when they're first needed.

pub(super) const COMMON: &str = include_str!("../../shaders/common.metal");
pub(super) const MAIN: &str = include_str!("../../shaders/main.metal");
pub(super) const BLUR: &str = include_str!("../../shaders/blur.metal");
pub(super) const GROW: &str = include_str!("../../shaders/grow.metal");
pub(super) const MIPS: &str = include_str!("../../shaders/mips.metal");
pub(super) const CUSTOM_HEAD: &str = include_str!("../../shaders/custom_head.metal");
pub(super) const CUSTOM_TAIL: &str = include_str!("../../shaders/custom_tail.metal");
