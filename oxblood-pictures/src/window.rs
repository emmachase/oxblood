//! A real window that never takes the focus, to try presenting and resizing.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::Instant;

use oxblood_pictures::moving;
use oxblood_win::Failed;
use oxblood_win::d3d12::{Card, Gpu, Options};
use oxblood_win::win32::{Box32, Hwnd};

/// `MSG`
#[repr(C)]
struct Message {
    window: Hwnd,
    what: u32,
    w: usize,
    l: isize,
    time: u32,
    x: i32,
    y: i32,
}

const _: () = assert!(size_of::<Message>() == 48);

// SAFETY: windows are numbers that Windows looks up, so a wrong one is only an error
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateWindowExW(
        extra: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Hwnd,
        menu: *mut c_void,
        module: *mut c_void,
        param: *const c_void,
    ) -> Hwnd;
    safe fn DestroyWindow(window: Hwnd) -> i32;
    safe fn ShowWindow(window: Hwnd, how: i32) -> i32;
    safe fn SetWindowPos(window: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    safe fn GetClientRect(window: Hwnd, r: &mut Box32) -> i32;
    safe fn PeekMessageW(m: &mut Message, window: Hwnd, from: u32, to: u32, remove: u32) -> i32;
    fn DispatchMessageW(m: &Message) -> isize;
    safe fn GetForegroundWindow() -> Hwnd;
}

/// 200 frames in a small window that changes its size. It must never take the focus, someone may be typing: it's made with
/// `WS_EX_NOACTIVATE` and shown with `SW_SHOWNOACTIVATE`. Run it only when presenting itself has changed, the pictures
/// need none.
pub(crate) fn try_window(card: Card) -> Result<(), Failed> {
    /// `WS_EX_NOACTIVATE`, and `WS_EX_TOOLWINDOW` so that it isn't in the taskbar
    const EXTRA: u32 = 0x08000080;
    /// `WS_OVERLAPPEDWINDOW`
    const STYLE: u32 = 0x00cf0000;
    const SW_SHOWNOACTIVATE: i32 = 4;
    let before = GetForegroundWindow();
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // The system's own procedure does all this needs. "Static" is a class that always exists.
    let (class, title) = (wide("Static"), wide("oxblood"));
    // SAFETY: both names end with a zero and live until the call returns
    let window = unsafe {
        let (class, title) = (class.as_ptr(), title.as_ptr());
        CreateWindowExW(EXTRA, class, title, STYLE, 60, 60, 320, 240, Hwnd::NONE, null_mut(), null_mut(), null())
    };
    if window.is_none() {
        return Err(Failed { code: 0, what: "CreateWindowExW" });
    }
    ShowWindow(window, SW_SHOWNOACTIVATE);
    let done = present_many(window, card);
    let kept = GetForegroundWindow() == before;
    DestroyWindow(window);
    eprintln!("the window in front stayed the same: {kept}");
    done
}

fn pump() {
    let mut m = Message { window: Hwnd::NONE, what: 0, w: 0, l: 0, time: 0, x: 0, y: 0 };
    while PeekMessageW(&mut m, Hwnd::NONE, 0, 0, 1) != 0 {
        // SAFETY: the message is one that Windows gave us
        unsafe { DispatchMessageW(&m) };
    }
}

fn inside(window: Hwnd) -> (u32, u32) {
    let mut r = Box32::default();
    GetClientRect(window, &mut r);
    (r.r as u32, r.b as u32)
}

fn present_many(window: Hwnd, card: Card) -> Result<(), Failed> {
    /// `SWP_NOMOVE`, `SWP_NOZORDER` and `SWP_NOACTIVATE`
    const ONLY_SIZE: u32 = 0x16;
    let (w, h) = inside(window);
    let mut gpu = Gpu::window(window, w, h, Options { card, debug: true, timing: true })?;
    gpu.use_blur();
    let start = Instant::now();
    let (mut late, mut hidden, mut resized) = (0, 0, 0);
    for i in 0..200 {
        pump();
        if (50..150).contains(&i) {
            SetWindowPos(window, Hwnd::NONE, 0, 0, 320 + (i - 50), 240 + (i - 50) / 2, ONLY_SIZE);
        }
        let (w, h) = inside(window);
        late += u32::from(!gpu.wait_for_frame(1000));
        resized += u32::from((w, h) != gpu.size());
        let d = gpu.render(&moving(w, h, i as f32))?;
        hidden += u32::from(d.hidden);
        assert!(!d.lost);
    }
    let took = start.elapsed().as_secs_f32() * 1000.0;
    let (w, h) = gpu.size();
    eprintln!("200 frames in {took} ms, {late} late, {hidden} hidden, {resized} resized, now {w} x {h}");
    for m in gpu.messages() {
        eprintln!("{m}");
    }
    Ok(())
}
