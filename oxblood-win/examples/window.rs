//! Opens a window, sends it input as a user would, prints the events that come of it and closes. Nothing is drawn. Leave the
//! mouse and the keyboard alone meanwhile. It fails when something doesn't arrive within 5 seconds.

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    demo::run()
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod demo {
    use std::process::ExitCode;

    use oxblood_core::{Cursor, Event, Key, MouseButton, rect};
    use oxblood_win::win32::{Hwnd, NotOpened, Options, Show, Window, seconds, wait};

    /// `INPUT` with a `MOUSEINPUT`.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Mouse {
        kind: u32,
        /// The rest is aligned like the pointer in it.
        gap: u32,
        dx: i32,
        dy: i32,
        data: i32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    /// `INPUT` with a `KEYBDINPUT`, which is shorter than the other.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Keyboard {
        kind: u32,
        gap: u32,
        key: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
        rest: u64,
    }

    const _: () = assert!(size_of::<Mouse>() == 40 && size_of::<Keyboard>() == 40);

    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    // SAFETY: names and types are those of the headers. What's `safe` only takes numbers and references.
    #[link(name = "user32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn SendInput(count: u32, inputs: *const Mouse, size: i32) -> u32;
        fn PostMessageW(window: Hwnd, msg: u32, a: usize, b: isize) -> i32;
        safe fn SetCursorPos(x: i32, y: i32) -> i32;
        safe fn ClientToScreen(window: Hwnd, p: &mut Point) -> i32;
        safe fn GetForegroundWindow() -> Hwnd;
    }

    /// `flags` say what happens: 2 and 4 press and release the left button, 0x800 turns the wheel by `data`.
    fn mouse(flags: u32, data: i32) {
        let input = Mouse { flags, data, ..Mouse::default() };
        // SAFETY: it's one input of this size
        unsafe { SendInput(1, &input, 40) };
    }

    fn key(code: u16, up: bool) {
        // KEYEVENTF_KEYUP
        let input = Keyboard { kind: 1, key: code, flags: if up { 2 } else { 0 }, ..Keyboard::default() };
        // SAFETY: it's one input of this size
        unsafe { SendInput(1, (&raw const input).cast(), 40) };
    }

    struct Demo {
        window: Window,
        start: f64,
        missing: u32,
    }

    impl Demo {
        /// Prints events until one is what's expected.
        fn expect(&mut self, what: &str, is_it: impl Fn(&Event) -> bool) {
            let end = seconds() + 5.0;
            while seconds() < end {
                let mut came = false;
                for event in self.window.events() {
                    println!("{:7.3} {event:?}", seconds() - self.start);
                    if let Event::Resize { w, h, scale } = event {
                        self.window.presented((w * scale).round() as u32, (h * scale).round() as u32);
                    }
                    came |= is_it(&event);
                }
                if came {
                    println!("        {what}: came");
                    return;
                }
                wait(&[&self.window], 100);
            }
            println!("        {what}: missing");
            self.missing += 1;
        }
    }

    fn show() -> Result<u32, NotOpened> {
        let options = Options { title: "oxblood on Windows".into(), w: 480.0, h: 320.0, ..Options::default() };
        let window = Window::open(options)?;
        let mut demo = Demo { window, start: seconds(), missing: 0 };
        demo.window.move_to(100, 100);
        demo.window.show(Show::Usual);
        demo.window.cursor(Cursor::Text);
        demo.expect("on the screen", |e| matches!(e, Event::Visible(true)));
        let handle = demo.window.handle();
        if GetForegroundWindow() != handle {
            demo.expect("the focus", |e| matches!(e, Event::Focus(true)));
        }
        println!("{:?} at {} Hz, {:?}", handle, demo.window.refresh_rate(), demo.window.placement());

        let mut corner = Point::default();
        ClientToScreen(handle, &mut corner);
        SetCursorPos(corner.x + 40, corner.y + 60);
        demo.expect("the pointer", |e| matches!(e, Event::Move(_)));
        for clicks in 1..=2 {
            mouse(2, 0);
            mouse(4, 0);
            demo.expect(
                "a press",
                |e| matches!(e, Event::Down { button: MouseButton::Left, clicks: n, .. } if *n == clicks),
            );
        }
        mouse(0x800, -120);
        demo.expect("the wheel", |e| matches!(e, Event::Wheel { dy, .. } if *dy > 0.0));
        key(0x41, false);
        key(0x41, true);
        demo.expect("a key", |e| matches!(e, Event::Text(text) if text.eq_ignore_ascii_case("a")));
        // Ctrl with Z is a shortcut and no text
        key(0x11, false);
        key(0x5a, false);
        key(0x5a, true);
        key(0x11, true);
        demo.expect("a shortcut", |e| matches!(e, Event::KeyDown { key: Key::Z, mods, .. } if mods.ctrl));

        demo.window.ime(Some(rect(20.0, 30.0, 1.0, 16.0)));
        demo.window.to_clipboard("one\ntwö 😀");
        demo.window.ask_clipboard();
        demo.expect("the clipboard", |e| matches!(e, Event::Paste(text) if text == "one\ntwö 😀"));
        demo.window.resize(560.0, 360.0);
        demo.expect("a new size", |e| matches!(e, Event::Resize { w: 560.0, h: 360.0, .. }));
        demo.window.maximize();
        demo.expect("all of the screen", |e| matches!(e, Event::Resize { w, .. } if *w > 560.0));
        println!("maximized: {}, {:?}", demo.window.is_maximized(), demo.window.placement());
        // SAFETY: WM_CLOSE is without addresses
        unsafe { PostMessageW(handle, 0x10, 0, 0) };
        demo.expect("the wish to close", |e| matches!(e, Event::Close));
        Ok(demo.missing)
    }

    pub fn run() -> ExitCode {
        match show() {
            Ok(0) => ExitCode::SUCCESS,
            Ok(missing) => {
                println!("{missing} missing");
                ExitCode::FAILURE
            }
            Err(e) => {
                println!("{e}");
                ExitCode::FAILURE
            }
        }
    }
}
