//! `window [seconds]`, 3 if not given. Asks for a cursor, an input method and the clipboard on the way, and pastes on
//! Ctrl V, which `tools/linux/fake_compositor.py` checks.

#[cfg(target_os = "linux")]
mod demo;

fn main() {
    #[cfg(target_os = "linux")]
    demo::main();
}
