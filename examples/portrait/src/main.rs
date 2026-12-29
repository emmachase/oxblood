//! A view through every part of the library, without a window: `portrait out.png [secs] [scale] [light]`.

#[cfg(target_os = "linux")]
mod draw;
#[cfg(target_os = "linux")]
mod view;

use std::process::ExitCode;

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args.get(i).and_then(|arg| arg.parse().ok()).unwrap_or(1.0);
    let path = args.first().map_or("portrait.png", String::as_str);
    let light = args.get(3).is_some_and(|arg| arg == "light");
    match draw::draw(path, number(1), number(2) as f32, light) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    eprintln!("The portrait is only drawn on Linux so far");
    ExitCode::FAILURE
}
