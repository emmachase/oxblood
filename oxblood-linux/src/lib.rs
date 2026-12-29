//! oxblood on Linux: windows and input with Wayland, the desktop over D-Bus, text with fontconfig, HarfBuzz and FreeType,
//! and the renderer on Vulkan. All system libraries are loaded when they're first needed, none is linked.

#![cfg(target_os = "linux")]

pub mod bus;
pub mod fonts;
mod sys;
pub mod vulkan;
pub mod wayland;
