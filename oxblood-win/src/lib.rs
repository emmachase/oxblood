//! oxblood on Windows: windows and input with Win32, text with DirectWrite, and the renderer on Direct3D 12.

#![cfg(windows)]

mod com;
pub mod d3d12;
pub mod dwrite;
pub mod win32;

pub use com::Failed;
