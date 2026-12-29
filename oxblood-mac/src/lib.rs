//! oxblood on macOS: windows and input with AppKit, text with Core Text, and the renderer on Metal.

#![cfg(target_os = "macos")]

pub mod cocoa;
pub mod coretext;
pub mod metal;
mod objc;
