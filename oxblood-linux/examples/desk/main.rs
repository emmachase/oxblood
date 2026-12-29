//! Uses the bus without a window: does what each line of its input says and prints what it's told. For
//! `tools/linux/fake_desktop.py`.

#[cfg(target_os = "linux")]
mod demo;

fn main() {
    #[cfg(target_os = "linux")]
    demo::main();
}
