//! `window [seconds]`, 3 if not given. Asks for a cursor, an input method and the clipboard on the way, and pastes on
//! Ctrl V, which `tools/linux/fake_compositor.py` checks.

use oxblood_core::{Answer, Cursor, Event, Key, MouseButton, Phase, Question, Request, rect};
use oxblood_linux::wayland::{Canvas, Failed, Options, Window, seconds};

fn main() {
    let secs = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(3u64);
    if let Err(Failed { why }) = show(secs as f64) {
        eprintln!("failed: {why}");
    }
}

fn show(secs: f64) -> Result<(), Failed> {
    let options =
        Options { title: "oxblood".into(), app_id: "oxblood-sample".into(), w: 320.0, h: 200.0, ..Options::default() };
    let mut window = Window::open(options)?;
    let mut canvas = Canvas::default();
    eprintln!("opened {} x {}, own title bar: {}", window.px_w, window.px_h, window.own_title_bar);
    let start = seconds();
    let question = Question::OpenFile { title: String::new(), kinds: Vec::new(), many: false, folder: String::new() };
    window.apply([
        Request::Title("oxblood on Wayland".into()),
        Request::Cursor(Cursor::Text),
        Request::Ime(Some(rect(20.0, 30.0, 1.0, 16.0))),
        Request::Ask { key: "file".into(), question },
    ])?;
    let mut dirty = true;
    let (mut waits, mut frames) = (0, 0);
    loop {
        if dirty && window.frame_due {
            window.begin_frame()?;
            let pixels = picture(window.px_w, window.px_h);
            dirty = !canvas.show(&mut window, &pixels)?;
            frames += 1;
        }
        let left = start + secs - seconds();
        if left <= 0.0 {
            break;
        }
        let events = window.wait(left)?;
        waits += 1;
        let mut done = false;
        for e in events {
            eprintln!("{}", describe(&e));
            match e {
                Event::Resize { .. } => dirty = true,
                Event::Close => done = true,
                Event::Down { .. } => window.apply([Request::Copy("copied by the sample".into())])?,
                Event::KeyDown { key: Key::V, mods, .. } if mods.ctrl => window.apply([Request::Paste])?,
                _ => {}
            }
        }
        if done {
            break;
        }
    }
    eprintln!("closed after {waits} waits and {frames} frames");
    Ok(())
}

/// Colors that show at a glance whether size, order of the channels and rows are right: red grows to the right, green
/// down, with a white line around.
fn picture(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let line = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            out.extend(if line { [255; 4] } else { [64, (y * 255 / h) as u8, (x * 255 / w) as u8, 255] });
        }
    }
    out
}

fn describe(e: &Event) -> String {
    match e {
        Event::Move(p) => format!("move {:?} {:?}", p.x, p.y),
        Event::Leave => "leave".into(),
        Event::Down { at, clicks, button, .. } => {
            format!("down {:?} {:?} left {} clicks {clicks}", at.x, at.y, *button == MouseButton::Left)
        }
        Event::Up { at, .. } => format!("up {:?} {:?}", at.x, at.y),
        Event::Wheel { dx, dy, precise, phase, .. } => {
            format!("wheel {dx:?} {dy:?} precise {precise} {}", phase_name(*phase))
        }
        Event::Pinch { scale, phase, .. } => format!("pinch {scale:?} {}", phase_name(*phase)),
        Event::KeyDown { key, mods, repeat } => {
            format!("key down {} ctrl {} shift {} repeat {repeat}", key_name(*key), mods.ctrl, mods.shift)
        }
        Event::KeyUp { key, .. } => format!("key up {}", key_name(*key)),
        Event::Text(t) => format!("text {t}"),
        Event::Compose { text, caret } => format!("compose '{text}' {caret}"),
        Event::Paste(t) => format!("paste {t}"),
        Event::Resize { w, h, scale } => format!("resize {w:?} {h:?} scale {scale:?}"),
        Event::Focus(on) => format!("focus {on}"),
        Event::Visible(on) => format!("visible {on}"),
        Event::Drop { at, paths } => format!("drop {:?} {:?} {}", at.x, at.y, paths.join("|")),
        Event::Close => "close".into(),
        Event::Answer { key, answer } => format!("answer {key} cancelled {}", matches!(answer, Answer::Cancelled)),
        Event::Dark(on) => format!("dark {on}"),
        Event::ReducedMotion(on) => format!("reduced motion {on}"),
    }
}

fn phase_name(p: Phase) -> &'static str {
    match p {
        Phase::Notch => "notch",
        Phase::Moving => "moving",
        Phase::Coasting => "coasting",
        Phase::Ended => "ended",
    }
}

fn key_name(k: Key) -> &'static str {
    match k {
        Key::A => "A",
        Key::V => "V",
        Key::Z => "Z",
        Key::Y => "Y",
        Key::Left => "Left",
        Key::Enter => "Enter",
        Key::D1 => "D1",
        Key::Unknown => "unknown",
        _ => "other",
    }
}
