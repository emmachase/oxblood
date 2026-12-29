//! Real windows. They open on a desktop of their own that's never shown, so nobody sees them or loses the focus, and
//! their input is posted to them.

use std::ffi::c_void;
use std::os::windows::io::{AsHandle, RawHandle};
use std::process::Command as Process;

use oxblood_core::{Answer, Key, MouseButton, Phase, Question, rect, vec2};

use super::shared::Guest;
use super::sys::*;
use super::translate::pixels;
use super::*;

// SAFETY: names and types are those of the headers. What's `safe` only takes numbers and references.
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateDesktopW(
        name: *const u16,
        device: *const c_void,
        mode: *const c_void,
        flags: u32,
        access: u32,
        security: *const c_void,
    ) -> Desktop;
    safe fn CloseDesktop(desktop: Desktop) -> i32;
    safe fn GetGuiResources(process: RawHandle, what: u32) -> u32;
    safe fn IsWindow(window: Hwnd) -> i32;
    fn SendMessageW(window: Hwnd, msg: u32, a: usize, b: isize) -> isize;
    fn CreateWindowStationW(name: *const u16, flags: u32, access: u32, security: *const c_void) -> isize;
    safe fn SetProcessWindowStation(station: isize) -> i32;
    safe fn GetProcessWindowStation() -> isize;
    safe fn CloseWindowStation(station: isize) -> i32;
}

// SAFETY: as above
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    safe fn GetCurrentProcess() -> RawHandle;
    safe fn GetProcessHandleCount(process: RawHandle, count: &mut u32) -> i32;
    safe fn GetProcessTimes(
        process: RawHandle,
        made: &mut u64,
        ended: &mut u64,
        kernel: &mut u64,
        user: &mut u64,
    ) -> i32;
}

/// The desktop is made once and shared, the last window on it takes it along.
pub(super) struct HiddenDesktop(pub Desktop);

impl HiddenDesktop {
    pub fn new() -> Self {
        const GENERIC_ALL: u32 = 0x1000_0000;
        let name = wide("oxblood-tests");
        // SAFETY: the name ends in a 0, and null stands for the usual
        let desktop = unsafe { CreateDesktopW(name.as_ptr(), ptr::null(), ptr::null(), 0, GENERIC_ALL, ptr::null()) };
        assert_ne!(desktop, Desktop::default());
        Self(desktop)
    }

    pub fn open(&self, options: Options) -> Window {
        let w = Window::open(Options { desktop: Some(self.0), ..options }).unwrap();
        w.show(Show::Quiet);
        w
    }
}

impl Drop for HiddenDesktop {
    fn drop(&mut self) {
        CloseDesktop(self.0);
    }
}

fn sized(w: f32, h: f32) -> Options {
    Options { w, h, ..Options::default() }
}

/// Runs a test by itself in a process of its own, since it changes or counts what all of a process has. True in there.
pub(super) fn is_alone(test: &str) -> bool {
    const MARK: &str = "OXBLOOD_TEST_ALONE";
    if std::env::var_os(MARK).is_some() {
        return true;
    }
    let me = std::env::current_exe().unwrap();
    let out = Process::new(me).args(["--exact", test]).env(MARK, "1").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}{}", String::from_utf8_lossy(&out.stderr));
    false
}

/// Events until one is `last`, for 3 seconds at most.
pub(super) fn events_until(w: &Window, last: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut all = Vec::new();
    let until = seconds() + 3.0;
    while seconds() < until {
        for e in w.events() {
            let done = last(&e);
            all.push(e);
            if done {
                return all;
            }
        }
        wait(&[w], 100);
    }
    panic!("it didn't come, only {all:?}");
}

/// Answers sizes until `w` by `h` points came, like an app that presents every frame. Returns how many came.
fn present_until(window: &Window, width: f32, height: f32) -> u32 {
    let mut sizes = 0;
    let until = seconds() + 3.0;
    while seconds() < until {
        for e in window.events() {
            if let Event::Resize { w, h, scale } = e {
                sizes += 1;
                window.presented((w * scale).round() as u32, (h * scale).round() as u32);
                if (w - width).abs() < 1.0 && (h - height).abs() < 1.0 {
                    return sizes;
                }
            }
        }
        wait(&[window], 100);
    }
    panic!("no size of {width} by {height}");
}

/// Posts a message with nothing but numbers in it.
fn post_to(w: &Window, msg: u32, a: usize, b: isize) {
    // SAFETY: all of the messages here are without addresses
    assert_ne!(unsafe { PostMessageW(w.handle(), msg, a, b) }, 0);
}

/// Sends one and waits for its answer.
///
/// `b` is a number, or the address of what the message comes with.
pub(super) fn send_to(w: &Window, msg: u32, a: usize, b: isize) -> isize {
    // SAFETY: the tests that pass an address keep what's there until this is back
    unsafe { SendMessageW(w.handle(), msg, a, b) }
}

/// An `lParam` with a position.
fn lparam_at(x: i32, y: i32) -> isize {
    (x as isize & 0xffff) | ((y as isize & 0xffff) << 16)
}

fn window_rect(w: &Window) -> Box32 {
    let mut r = Box32::default();
    GetWindowRect(w.handle(), &mut r);
    r
}

fn is_close(e: &Event) -> bool {
    matches!(e, Event::Close)
}

fn is_answer(e: &Event) -> bool {
    matches!(e, Event::Answer { .. })
}

fn typed(events: &[Event]) -> String {
    let texts = events.iter().filter_map(|e| if let Event::Text(text) = e { Some(text.as_str()) } else { None });
    texts.collect()
}

#[test]
fn a_window_opens_with_the_size_that_was_asked_for_and_closes() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options { title: "Größe 😀".into(), ..sized(400.0, 300.0) });
    let window = w.handle();
    assert_ne!(IsWindow(window), 0);
    assert!(present_until(&w, 400.0, 300.0) > 0);
    let mut title = [0; 32];
    // SAFETY: there's room for as many as it's told
    let len = unsafe { GetWindowTextW(window, title.as_mut_ptr(), 32) };
    assert_eq!(String::from_utf16_lossy(&title[..len as usize]), "Größe 😀");
    drop(w);
    assert_eq!(IsWindow(window), 0);
}

#[test]
fn keys_come_with_their_characters_also_in_two_halves() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    let is_typed = |e: &Event| matches!(e, Event::Text(_));
    // B, held down. Its characters go to the end of the queue, so each has to arrive before the next is posted.
    post_to(&w, WM_KEYDOWN, 0x42, 0x0030_0001);
    let mut all = events_until(&w, is_typed);
    post_to(&w, WM_KEYDOWN, 0x42, 0x4030_0001);
    all.extend(events_until(&w, is_typed));
    post_to(&w, WM_KEYUP, 0x42, 0xc030_0001);
    post_to(&w, WM_CHAR, 0xd83d, 0);
    post_to(&w, WM_CHAR, 0xde00, 0);
    // Enter isn't text
    post_to(&w, WM_CHAR, 13, 0);
    post_to(&w, WM_CLOSE, 0, 0);
    all.extend(events_until(&w, is_close));
    let mut downs = Vec::new();
    let mut ups = 0;
    for e in &all {
        match e {
            Event::KeyDown { key: Key::B, repeat, .. } => downs.push(*repeat),
            Event::KeyUp { key: Key::B, .. } => ups += 1,
            _ => {}
        }
    }
    assert_eq!((downs, ups), (vec![false, true], 1));
    assert_eq!(typed(&all).to_lowercase(), "bb😀");
}

#[test]
fn presses_wheels_and_leaving() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    let scale = GetDpiForWindow(w.handle()) as f32 / 96.0;
    let r = window_rect(&w);
    for _ in 0..2 {
        post_to(&w, WM_LBUTTONDOWN, 1, 0x0014_000a);
        post_to(&w, WM_LBUTTONUP, 0, 0x0014_000a);
    }
    // Down 30 of 120, over the window's own corner on the screen
    post_to(&w, WM_MOUSEWHEEL, 0xffe2_0000, lparam_at(r.l, r.t));
    post_to(&w, WM_CLOSE, 0, 0);
    let mut presses = Vec::new();
    let mut ups = 0;
    let mut wheel = 0.0;
    for e in events_until(&w, is_close) {
        match e {
            Event::Down { at, button, clicks, .. } => {
                assert_eq!(button, MouseButton::Left);
                assert_eq!(((at.x * scale).round(), (at.y * scale).round()), (10.0, 20.0));
                presses.push(clicks);
            }
            Event::Up { .. } => ups += 1,
            Event::Wheel { dy, precise, .. } => {
                assert!(precise);
                wheel += dy;
            }
            _ => {}
        }
    }
    assert_eq!((presses, ups), (vec![1, 2], 2));
    assert!(wheel > 0.0);
}

#[test]
fn a_press_that_another_window_takes_over_ends_outside() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    post_to(&w, WM_LBUTTONDOWN, 1, 0x0014_000a);
    post_to(&w, WM_CAPTURECHANGED, 0, 0);
    post_to(&w, WM_LBUTTONUP, 0, 0x0014_000a);
    post_to(&w, WM_CLOSE, 0, 0);
    let mut ups = Vec::new();
    for e in events_until(&w, is_close) {
        if let Event::Up { at, .. } = e {
            ups.push(at);
        }
    }
    assert_eq!(ups, [vec2(-1.0, -1.0)]);
}

#[test]
fn resizing_by_code_while_the_app_presents() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options { min_w: 200.0, min_h: 100.0, ..sized(300.0, 200.0) });
    present_until(&w, 300.0, 200.0);
    for i in 1..40 {
        w.move_to(i * 7, i * 3);
        let size = (300.0 + i as f32 * 10.0, 200.0 + i as f32 * 5.0);
        w.resize(size.0, size.1);
        present_until(&w, size.0, size.1);
    }
    assert!(!w.shared.lock().late);
    let r = window_rect(&w);
    assert_eq!((r.l, r.t), (273, 117));
    // It's as big as asked, not smaller than the limit
    w.resize(50.0, 50.0);
    present_until(&w, 200.0, 100.0);
}

#[test]
fn a_new_size_waits_for_its_frame_but_not_for_an_app_thats_busy() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options { patience: 200, ..sized(300.0, 200.0) });
    present_until(&w, 300.0, 200.0);
    // Nobody answers this one, so the thread is back after its patience and not before
    w.resize(400.0, 200.0);
    let start = seconds();
    while !w.shared.lock().late && seconds() - start < 3.0 {
        sleep(Duration::from_millis(1));
    }
    let took = seconds() - start;
    assert!(took > 0.19 && took < 1.0, "{took}");
    // From now on it doesn't wait
    w.resize(500.0, 200.0);
    w.title("after");
    let again = seconds();
    while !w.shared.lock().commands.is_empty() && seconds() - again < 3.0 {
        sleep(Duration::from_millis(1));
    }
    let took = seconds() - again;
    assert!(took < 0.15, "{took}");
    // Until the app is back
    present_until(&w, 500.0, 200.0);
    assert!(!w.shared.lock().late);
}

#[test]
fn closing_doesnt_wait_for_a_frame() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options { patience: 4000, ..sized(300.0, 200.0) });
    present_until(&w, 300.0, 200.0);
    w.resize(400.0, 200.0);
    sleep(Duration::from_millis(50));
    let start = seconds();
    drop(w);
    assert!(seconds() - start < 1.0);
}

#[test]
fn minimizing_wakes_the_app_and_sends_no_size() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(sized(300.0, 200.0));
    present_until(&w, 300.0, 200.0);
    let no_tiny_size = || {
        for e in w.events() {
            assert!(!matches!(e, Event::Resize { w, .. } if w <= 1.0));
        }
    };
    w.minimize();
    let until = seconds() + 3.0;
    while !w.is_minimized() && seconds() < until {
        wait(&[&w], 50);
        no_tiny_size();
    }
    assert!(w.is_minimized());
    no_tiny_size();
    w.restore();
    while w.is_minimized() && seconds() < until {
        wait(&[&w], 50);
        for e in w.events() {
            if let Event::Resize { .. } = e {
                w.presented(0, 0);
            }
        }
    }
    assert!(!w.is_minimized());
}

#[test]
fn a_window_without_a_title_bar_is_as_high_as_its_inside() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options { own_bar: true, ..sized(400.0, 300.0) });
    present_until(&w, 400.0, 300.0);
    let outer = window_rect(&w);
    let inner = super::thread::client_rect(w.handle());
    let dpi = GetDpiForWindow(w.handle());
    let mut top = Point32::default();
    ClientToScreen(w.handle(), &mut top);
    // The inside starts at the window's top and leaves a border on the other sides
    assert!(top.y == outer.t && top.x > outer.l, "{top:?} {outer:?}");
    assert!(outer.b - outer.t - inner.b > 0);
    w.areas(&[area(Part::Bar, rect(0.0, 0.0, 400.0, 32.0)), area(Part::Maximize, rect(300.0, 0.0, 50.0, 32.0))]);
    let hit = |x: i32, y: i32| send_to(&w, WM_NCHITTEST, 0, lparam_at(x, y));
    let inside = |x, y| hit(top.x + pixels(x, dpi), top.y + pixels(y, dpi));
    assert_eq!(inside(100.0, 20.0), HTCAPTION);
    assert_eq!(inside(320.0, 20.0), HTMAXBUTTON);
    assert_eq!(inside(100.0, 200.0), HTCLIENT);
    assert_eq!(hit(outer.l + 1, top.y + pixels(100.0, dpi)), HTLEFT);
}

#[test]
fn a_dead_keys_character_comes_once() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    // WM_DEADCHAR, then what became of both keys
    post_to(&w, 0x103, 0xb4, 0);
    post_to(&w, WM_CHAR, 0xe9, 0);
    post_to(&w, WM_CLOSE, 0, 0);
    assert_eq!(typed(&events_until(&w, is_close)), "é");
}

/// Posts files at 30, 40 pixels as Explorer does.
fn drop_files(w: &Window, files: &[&str]) {
    let mut paths: Vec<u16> = files.iter().flat_map(|file| wide(file)).collect();
    paths.push(0);
    // DROPFILES: where the paths start, the place, whether that's outside of the inside, and that they're wide
    let head: [i32; 5] = [20, 30, 40, 0, 1];
    // GMEM_MOVEABLE and GMEM_ZEROINIT
    let drop = GlobalAlloc(0x42, 20 + paths.len() * 2);
    // SAFETY: it's as long as the two together
    unsafe {
        let at = GlobalLock(drop).cast::<u8>();
        ptr::copy_nonoverlapping(head.as_ptr().cast(), at, 20);
        ptr::copy_nonoverlapping(paths.as_ptr().cast(), at.add(20), paths.len() * 2);
        GlobalUnlock(drop);
        assert_ne!(PostMessageW(w.handle(), WM_DROPFILES, drop as usize, 0), 0);
    }
}

#[test]
fn files_dropped_on_it() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    drop_files(&w, &["C:\\a.txt", "C:\\ä b"]);
    let events = events_until(&w, |e| matches!(e, Event::Drop { .. }));
    let Some(Event::Drop { at, paths }) = events.last() else { unreachable!() };
    let scale = GetDpiForWindow(w.handle()) as f32 / 96.0;
    assert_eq!((at.x * scale).round(), 30.0);
    assert_eq!(*paths, ["C:\\a.txt", "C:\\ä b"]);
}

#[test]
fn wakers_handles_and_time_end_a_wait_and_each_window_has_its_own_events() {
    let desktop = HiddenDesktop::new();
    let a = desktop.open(Options::default());
    let b = desktop.open(Options::default());
    present_until(&a, 800.0, 600.0);
    present_until(&b, 800.0, 600.0);
    let both = [&a, &b];
    // Until both have said all they have to say at the start
    while wait(&both, 200) != Woke::TimeOut {
        a.events();
        b.events();
    }
    let start = seconds();
    assert_eq!(wait(&both, 50), Woke::TimeOut);
    assert!(seconds() - start > 0.03);
    b.waker().wake();
    assert_eq!(wait(&both, 3000), Woke::Poked);
    let extra = Signal::new().unwrap();
    extra.set();
    assert_eq!(wait_with(&both, &[extra.0.as_handle()], 3000), Woke::Handle(0));
    post_to(&b, WM_CLOSE, 0, 0);
    assert_eq!(wait(&both, 3000), Woke::Events);
    assert!(a.events().is_empty());
    assert!(b.events().iter().any(is_close));
    let waker = a.waker();
    drop(a);
    // Late, but harmless
    waker.wake();
}

#[test]
fn a_hundred_windows_leave_nothing_behind() {
    if !is_alone("win32::tests::a_hundred_windows_leave_nothing_behind") {
        return;
    }
    let desktop = HiddenDesktop::new();
    let process = GetCurrentProcess();
    let count = || {
        let mut handles = 0;
        GetProcessHandleCount(process, &mut handles);
        (handles, GetGuiResources(process, 1), drawing_objects())
    };
    // The first ones load what Windows keeps
    for _ in 0..5 {
        drop(desktop.open(Options::default()));
    }
    let before = count();
    for _ in 0..100 {
        let w = desktop.open(Options { title: "one of many".into(), ..sized(200.0, 100.0) });
        w.title("another");
    }
    let after = count();
    assert!(after.0 <= before.0 + 4, "{before:?} {after:?}");
    assert!(after.1 <= before.1 + 2, "{before:?} {after:?}");
    assert!(after.2 <= before.2 + 2, "{before:?} {after:?}");
}

/// How many bitmaps, fonts and so on this process has.
pub(super) fn drawing_objects() -> u32 {
    GetGuiResources(GetCurrentProcess(), 0)
}

/// Seconds this process kept a processor busy.
fn cpu_time() -> f64 {
    let (mut made, mut ended, mut kernel, mut user) = (0, 0, 0, 0);
    GetProcessTimes(GetCurrentProcess(), &mut made, &mut ended, &mut kernel, &mut user);
    (kernel + user) as f64 / 10_000_000.0
}

#[test]
fn no_cpu_time_at_rest() {
    if !is_alone("win32::tests::no_cpu_time_at_rest") {
        return;
    }
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    present_until(&w, 800.0, 600.0);
    while wait(&[&w], 300) != Woke::TimeOut {
        w.events();
    }
    let before = cpu_time();
    wait(&[&w], 2000);
    let spent = cpu_time() - before;
    assert!(spent < 0.5, "{spent}");
}

/// The clipboard belongs to a window station, so with a station of its own this never touches the user's.
#[test]
fn text_goes_to_the_clipboard_and_back() {
    if !is_alone("win32::tests::text_goes_to_the_clipboard_and_back") {
        return;
    }
    let usual = GetProcessWindowStation();
    // SAFETY: null stands for a name that Windows makes up, and for the usual rights
    let station = unsafe { CreateWindowStationW(ptr::null(), 0, 0x37f, ptr::null()) };
    assert_ne!(station, 0);
    assert_ne!(SetProcessWindowStation(station), 0);
    assert!(GetProcessWindowStation() == station && station != usual);
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    let pasted = || {
        let events = events_until(&w, |e| matches!(e, Event::Paste(_)));
        let Some(Event::Paste(text)) = events.last() else { unreachable!() };
        text.clone()
    };
    // The station stays around between runs with what's on its clipboard
    w.to_clipboard("before");
    w.ask_clipboard();
    assert_eq!(pasted(), "before");
    w.to_clipboard("one\ntwö 😀");
    w.ask_clipboard();
    assert_eq!(pasted(), "one\ntwö 😀");
    drop((w, desktop));
    SetProcessWindowStation(usual);
    CloseWindowStation(station);
}

#[test]
fn ctrl_with_the_wheel_zooms() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    post_to(&w, WM_MOUSEWHEEL, 0x0078_0008, 0);
    let events = events_until(&w, |e| matches!(e, Event::Pinch { .. }));
    let Some(Event::Pinch { scale, phase, .. }) = events.last() else { unreachable!() };
    assert!(*scale > 1.0999 && *scale < 1.1001 && *phase == Phase::Notch);
}

#[test]
fn hiding_showing_and_minimizing_say_so_once_each() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options { patience: 0, ..Options::default() });
    let shown = |e: &Event| matches!(e, Event::Visible(true));
    let gone = |e: &Event| matches!(e, Event::Visible(false));
    // `IsWindowVisible` also wants a desktop that's shown, at least in Wine: GWL_STYLE and WS_VISIBLE
    let is_shown = || GetWindowLongPtrW(w.handle(), -16) & 0x1000_0000 != 0;
    events_until(&w, shown);
    assert!(is_shown());
    w.hide();
    events_until(&w, gone);
    assert!(!is_shown());
    w.show(Show::Quiet);
    events_until(&w, shown);
    w.minimize();
    events_until(&w, gone);
    // Hidden and minimized is no less gone
    w.hide();
    w.show(Show::Usual);
    let back = events_until(&w, |e| matches!(e, Event::Visible(_)));
    assert!(back.iter().any(shown) && !w.is_minimized());
}

#[test]
fn a_window_comes_back_to_where_it_was() {
    let desktop = HiddenDesktop::new();
    let place = Placement { x: 120, y: 130, w: 500, h: 400, maximized: false };
    let w = desktop.open(Options { placement: Some(place), ..Options::default() });
    assert_eq!(w.placement(), place);
    drop(w);
    // The monitor it was on is gone
    let far = Placement { x: 90000, y: -90000, ..place };
    let p = desktop.open(Options { placement: Some(far), ..Options::default() }).placement();
    assert!(p.w == 500 && p.h == 400 && p.x < 60000 && p.y > -60000, "{p:?}");
}

/// Dialogs and menus aren't opened for real here: they'd take the focus.
#[test]
fn a_second_dialog_is_cancelled_at_once() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    // As if one were open
    w.shared.lock().guest = Guest::Coming;
    w.ask_file("pick", &Question::PickFolder { title: "Where".into(), folder: String::new() });
    let events = events_until(&w, is_answer);
    let Some(Event::Answer { key, answer }) = events.last() else { unreachable!() };
    assert!(key == "pick" && matches!(answer, Answer::Cancelled));
}

#[test]
fn a_press_on_a_button_of_the_own_title_bar_always_ends() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options { own_bar: true, ..sized(400.0, 300.0) });
    present_until(&w, 400.0, 300.0);
    let is_up = |e: &Event| matches!(e, Event::Up { .. });
    // On the close button, and released over the inside
    post_to(&w, WM_NCLBUTTONDOWN, 20, lparam_at(100, 100));
    post_to(&w, WM_LBUTTONUP, 0, lparam_at(50, 60));
    let first = events_until(&w, is_up);
    assert!(!first.iter().any(is_close));
    // The same outside of the window, which only says that the pointer left
    post_to(&w, WM_NCLBUTTONDOWN, 20, lparam_at(100, 100));
    post_to(&w, WM_NCMOUSELEAVE, 0, 0);
    let second = events_until(&w, is_up);
    assert!(second.iter().any(|e| matches!(e, Event::Up { at, .. } if at.x == -1.0)));
    assert!(!second.iter().any(is_close));
}

#[test]
fn odd_buttons_and_characters_from_other_programs_do_nothing() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options::default());
    // The third and the 99th extra button, and Backspace as WM_UNICHAR
    post_to(&w, WM_XBUTTONDOWN, 0x0003_0000, 0);
    post_to(&w, WM_XBUTTONUP, 0x0063_0000, 0);
    post_to(&w, WM_UNICHAR, 8, 0);
    post_to(&w, WM_UNICHAR, 0x1f600, 0);
    post_to(&w, WM_CLOSE, 0, 0);
    let events = events_until(&w, is_close);
    assert!(!events.iter().any(|e| matches!(e, Event::Down { .. } | Event::Up { .. })));
    assert_eq!(typed(&events), "😀");
}

#[test]
fn short_waits_are_exact_so_that_slow_animations_are_even() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(sized(300.0, 200.0));
    present_until(&w, 300.0, 200.0);
    // The best of a few, since the computer may be busy
    let mut best = 9.0f64;
    for _ in 0..6 {
        let start = seconds();
        for _ in 0..5 {
            if wait(&[&w], 20) == Woke::Events {
                w.events();
            }
        }
        best = best.min(seconds() - start);
    }
    // 5 times 20 ms, which an ordinary time-out makes 5 times 31
    assert!(best < 0.12, "{best}");
}

/// The window's thread runs a loop for half a second, as an open menu does, and then answers.
#[test]
fn a_window_does_what_the_app_wants_while_a_menu_is_open() {
    let desktop = HiddenDesktop::new();
    let w = desktop.open(Options { patience: 0, ..Options::default() });
    events_until(&w, |e| matches!(e, Event::Visible(true)));
    w.call(|pane| {
        let until = seconds() + 0.5;
        while seconds() < until {
            let mut message = Message::default();
            // PM_REMOVE
            if PeekMessageW(&mut message, Hwnd::NONE, 0, 0, 1) != 0 {
                // SAFETY: it's as it came from Windows
                unsafe { DispatchMessageW(&message) };
            } else {
                sleep(Duration::from_millis(1));
            }
        }
        pane.shared.answer("menu".into(), Answer::Cancelled);
    });
    w.hide();
    // Let the loop begin, so that this command comes in the middle of it
    sleep(Duration::from_millis(100));
    w.show(Show::Quiet);
    let mut seen = Vec::new();
    for e in events_until(&w, is_answer) {
        if let Event::Visible(on) = e {
            seen.push(on);
        }
    }
    assert_eq!(seen, [false, true]);
}
