//! The thread behind a window. It pumps messages, writes events down and carries out commands, nothing else, so
//! moving, resizing and menus, which keep Windows in loops of its own, never stop the app.
//!
//! Almost every call into Windows can come back here with another message before it returns. So what this thread keeps
//! is in cells that are never borrowed over a call.

use std::cell::{Cell, RefCell};
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

use oxblood_core::{Event, Vec2, vec2};

use super::desk::{Tray, TrayNews};
use super::drag::{DWELL_TIMER, DragPhase, OVER_TIMER, is_border};
use super::icon::free_icons;
use super::process::seconds;
use super::shared::{Change, Said, Shared};
use super::sys::*;
use super::translate::{
    ALT, BUTTONS, CTRL, Clicks, SHIFT, SUPER, char_text, count_click, high_word, hit_area, is_text, key_event,
    mod_bits, mods_of, next_char, phase_of, pinch_scale, pixels, point_of, points, wheel_points,
};
use super::{Backdrop, Look, NotOpened, Options, Placement, Step};

const CLASS: [u16; 8] = ascii(b"oxblood\0");

/// The name of the class of all our windows.
pub(super) fn class_name() -> *const u16 {
    const { &CLASS }.as_ptr()
}

/// How a window was opened.
pub(super) struct How {
    w: f32,
    h: f32,
    min_w: f32,
    min_h: f32,
    max_w: f32,
    max_h: f32,
    pub fixed: bool,
    pub own_bar: bool,
    pub backdrop: Backdrop,
    title: Vec<u16>,
    /// How long a new size waits for the app, in milliseconds
    patience: u32,
    /// Where to open in pixels of the desktop
    place: Option<Placement>,
}

impl How {
    pub fn new(options: &Options) -> Self {
        Self {
            w: options.w,
            h: options.h,
            min_w: options.min_w,
            min_h: options.min_h,
            max_w: options.max_w,
            max_h: options.max_h,
            fixed: options.fixed,
            own_bar: options.own_bar,
            backdrop: options.backdrop,
            title: super::translate::wide(&options.title),
            patience: options.patience,
            place: options.placement,
        }
    }
}

/// A window on its own thread, and what only that knows.
pub(super) struct Pane {
    pub shared: Arc<Shared>,
    pub how: How,
    window: Cell<Hwnd>,
    dpi: Cell<u32>,
    /// The first half of a character that comes in two
    high: Cell<u32>,
    clicks: Cell<Clicks>,
    /// Buttons that are down, a bit each
    held: Cell<u32>,
    /// Where the pointer was last, in points
    at: Cell<Vec2>,
    pub inside: Cell<bool>,
    /// Over the parts of its own title bar
    in_bar: Cell<bool>,
    /// Which button of that is held, 0 for none
    bar_pressed: Cell<isize>,
    /// `None` hides it.
    pub cursor: Cell<Option<u16>>,
    lines: Cell<u32>,
    chars: Cell<u32>,
    /// When a wheel last turned by less than a notch
    fine_at: Cell<u32>,
    pub look: Cell<Look>,
    dark: Cell<bool>,
    reduced: Cell<bool>,
    /// What the app was told last about being visible
    seen: Cell<bool>,
    pub tray: RefCell<Option<Rc<Tray>>>,
    /// There's an icon next to the clock, which also a notification brings
    pub has_tray: Cell<bool>,
    /// The number of `TaskbarCreated`, when the icon has to be made again
    pub taskbar_made: Cell<u32>,
    /// The caret in pixels, for the input method
    pub caret: Cell<Box32>,
    /// The pointer is on a border that resizes
    pub on_border: Cell<bool>,
    /// The rest of this drag doesn't go to the overlay
    pub no_overlay: Cell<bool>,
}

/// What the thread of a window does from its start to its end. `tell` hears whether the window opened, still hidden.
pub(super) fn run(shared: Arc<Shared>, how: How, tell: impl FnOnce(Result<(), NotOpened>)) {
    let usual_desktop = GetThreadDesktop(GetCurrentThreadId());
    let pane = Pane::new(shared, how);
    let made = pane.make();
    let window = pane.window();
    let opened = made.is_ok();
    tell(made);
    if opened {
        pump();
        // SAFETY: a number for the window itself. It's gone by now, unless there was an error, and then it mustn't find
        // `pane` any more.
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) };
    }
    if pane.shared.desktop.is_some() {
        // That handle isn't ours, but Wine closes the one a thread ends with
        SetThreadDesktop(usual_desktop);
    }
}

fn pump() {
    let mut message = Message::default();
    while GetMessageW(&mut message, Hwnd::NONE, 0, 0) > 0 {
        TranslateMessage(&message);
        // SAFETY: it's as it came from Windows
        unsafe { DispatchMessageW(&message) };
    }
}

/// Where all messages arrive.
pub(super) unsafe extern "system" fn window_proc(window: Hwnd, msg: u32, a: usize, b: isize) -> isize {
    if msg == WM_NCCREATE {
        // The address of the pane comes with the first messages and stays with the window
        // SAFETY: `b` is a CREATESTRUCTW, which starts with what CreateWindowExW was given last
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, *(b as *const isize)) };
    }
    // SAFETY: that was null or a pane, which `run` takes out of the window before it goes. Only this thread has it, and
    // it's never changed but through its cells.
    let pane = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Pane).as_ref() };
    match pane {
        Some(pane) => {
            pane.window.set(window);
            pane.on_message(msg, a, b)
        }
        // The overlay of a drag has none, and lets the pointer through: HTTRANSPARENT
        None if msg == WM_NCHITTEST => -1,
        // SAFETY: the message is as it came
        None => unsafe { DefWindowProcW(window, msg, a, b) },
    }
}

fn mods_now() -> u32 {
    let down = |key| GetKeyState(key) < 0;
    mod_bits(down(0x10), down(0xa2), down(0xa3), down(0xa4), down(0xa5), down(0x5b) || down(0x5c))
}

fn border_size(dpi: u32) -> i32 {
    GetSystemMetricsForDpi(33, dpi) + GetSystemMetricsForDpi(92, dpi)
}

fn is_bar_button(hit: isize) -> bool {
    matches!(hit, HTMINBUTTON | HTMAXBUTTON | HTCLOSE)
}

pub(super) fn show_cursor(cursor: Option<u16>) {
    SetCursor(cursor.map_or(HIcon::NONE, system_cursor));
}

/// The way to show a window that doesn't activate it: `SW_SHOWMINNOACTIVE`, `SW_HIDE` or `SW_SHOWNOACTIVATE`.
pub(super) fn calm_way(how: i32) -> i32 {
    match how {
        6 => 7,
        0 => 0,
        _ => 4,
    }
}

pub(super) fn client_rect(window: Hwnd) -> Box32 {
    let mut r = Box32::default();
    GetClientRect(window, &mut r);
    r
}

impl Pane {
    pub fn new(shared: Arc<Shared>, how: How) -> Self {
        Self {
            shared,
            how,
            window: Cell::default(),
            dpi: Cell::new(96),
            high: Cell::default(),
            clicks: Cell::default(),
            held: Cell::default(),
            at: Cell::new(vec2(0.0, 0.0)),
            inside: Cell::default(),
            in_bar: Cell::default(),
            bar_pressed: Cell::default(),
            cursor: Cell::new(Some(super::ARROW)),
            lines: Cell::new(3),
            chars: Cell::new(3),
            fine_at: Cell::default(),
            look: Cell::new(Look::System),
            dark: Cell::default(),
            reduced: Cell::default(),
            seen: Cell::default(),
            tray: RefCell::default(),
            has_tray: Cell::default(),
            taskbar_made: Cell::default(),
            caret: Cell::default(),
            on_border: Cell::default(),
            no_overlay: Cell::default(),
        }
    }

    pub fn window(&self) -> Hwnd {
        self.window.get()
    }

    pub fn dpi(&self) -> u32 {
        self.dpi.get()
    }

    /// The app's own choice, or the system's.
    pub fn is_dark(&self) -> bool {
        match self.look.get() {
            Look::Light => false,
            Look::Dark => true,
            Look::System => self.dark.get(),
        }
    }

    pub fn say(&self, event: Event) {
        self.shared.say(Said::Event(event));
    }

    fn usual(&self, msg: u32, a: usize, b: isize) -> isize {
        // SAFETY: what `on_message` got from Windows goes on as it came
        unsafe { DefWindowProcW(self.window(), msg, a, b) }
    }

    /// Pixels of the inside in points.
    pub fn to_points(&self, p: Point32) -> Vec2 {
        vec2(points(p.x, self.dpi()), points(p.y, self.dpi()))
    }

    /// Opens the window hidden.
    fn make(&self) -> Result<(), NotOpened> {
        let failed = |step| NotOpened { step, code: GetLastError() };
        if let Some(desktop) = self.shared.desktop
            && SetThreadDesktop(desktop) == 0
        {
            return Err(failed(Step::Window));
        }
        SetThreadDpiAwarenessContext(PER_MONITOR_AWARE_V2);
        let module = this_module();
        let class = WindowClass {
            size: 80,
            style: 0,
            proc: window_proc,
            class_extra: 0,
            window_extra: 0,
            module,
            // The program's own, when it has one
            icon: icon_in(module, 1),
            cursor: system_cursor(super::ARROW),
            background: 0,
            menu: ptr::null(),
            name: class_name(),
            small_icon: HIcon::NONE,
        };
        // It stays registered for the next window
        // SAFETY: the name ends in a 0, and `window_proc` is there for as long as the program
        if unsafe { RegisterClassExW(&class) } == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(failed(Step::Class));
        }
        let how = &self.how;
        let usual = i32::MIN;
        let calm = if self.shared.desktop.is_some() { WS_EX_NOACTIVATE } else { 0 };
        // SAFETY: both texts end in a 0. `run` keeps this pane in its place until the window is gone.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_ACCEPTFILES | calm,
                class_name(),
                how.title.as_ptr(),
                self.style(),
                usual,
                usual,
                usual,
                usual,
                Hwnd::NONE,
                Menu::NONE,
                module,
                (&raw const *self).cast(),
            )
        };
        if window.is_none() {
            return Err(failed(Step::Window));
        }
        self.dpi.set(GetDpiForWindow(window));
        self.read_settings(true);
        let backdrop = match how.backdrop {
            Backdrop::None => 0,
            Backdrop::Mica => 2,
            Backdrop::Acrylic => 3,
            Backdrop::MicaAlt => 4,
        };
        if backdrop != 0 {
            // DWMWA_SYSTEMBACKDROP_TYPE
            set_frame(window, 38, backdrop);
            DwmExtendFrameIntoClientArea(window, &[-1; 4]);
        }
        // Without a text field an input method would swallow shortcuts
        ImmAssociateContextEx(window, Imc::NONE, 0);
        let dc = GetDC(window);
        // VREFRESH
        let hz = GetDeviceCaps(dc, 116);
        ReleaseDC(window, dc);
        self.shared.lock().hz = if hz > 1 { hz as u32 } else { 60 };
        self.resize_inside(how.w, how.h, how.own_bar);
        if let Some(place) = how.place {
            self.open_at(place);
        }
        self.shared.lock().window = window;
        Ok(())
    }

    fn style(&self) -> u32 {
        if self.how.fixed { WS_FIXED } else { WS_OVERLAPPEDWINDOW }
    }

    /// The size of the window around an inside of `w` by `h` points.
    fn outer_size(&self, w: f32, h: f32) -> Point32 {
        let dpi = self.dpi();
        let mut r = Box32 { l: 0, t: 0, r: pixels(w, dpi), b: pixels(h, dpi) };
        AdjustWindowRectExForDpi(&mut r, self.style(), 0, WS_EX_ACCEPTFILES, dpi);
        // A window with its own title bar has nothing above its inside
        Point32 { x: r.r - r.l, y: if self.how.own_bar { r.b } else { r.b - r.t } }
    }

    /// Gives the inside this size in points, or what fits on the monitor.
    pub fn resize_inside(&self, w: f32, h: f32, new_frame: bool) {
        let window = self.window();
        let mut size = self.outer_size(w, h);
        if let Some(info) = MonitorInfo::of(MonitorFromWindow(window, 2)) {
            size.x = size.x.min(info.work.r - info.work.l);
            size.y = size.y.min(info.work.b - info.work.t);
        }
        let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | if new_frame { SWP_FRAMECHANGED } else { 0 };
        SetWindowPos(window, Hwnd::NONE, 0, 0, size.x, size.y, flags);
    }

    /// Theme, motion and wheel as set in Windows. Tells the app what changed, or everything when `first`.
    fn read_settings(&self, first: bool) {
        let dark = has_dark_apps();
        // SPI_GETCLIENTAREAANIMATION
        let reduced = setting(0x1042, 1) == 0;
        // SPI_GETWHEELSCROLLLINES and SPI_GETWHEELSCROLLCHARS
        self.lines.set(setting(0x68, 3));
        self.chars.set(setting(0x6c, 3));
        let (was_dark, was_reduced) = (self.dark.replace(dark), self.reduced.replace(reduced));
        if first || dark != was_dark {
            self.say(Event::Dark(dark));
        }
        if first || reduced != was_reduced {
            self.say(Event::ReducedMotion(reduced));
        }
        self.paint_bar();
    }

    pub fn paint_bar(&self) {
        // DWMWA_USE_IMMERSIVE_DARK_MODE
        set_frame(self.window(), 20, self.is_dark().into());
    }

    fn on_message(&self, msg: u32, a: usize, b: isize) -> isize {
        match msg {
            WM_COMMANDS => self.run_commands(),
            WM_SIZE => self.on_size(a, b),
            WM_DPICHANGED => self.on_dpi(a, b),
            WM_PAINT => {
                // SAFETY: null stands for all of the window
                unsafe { ValidateRect(self.window(), ptr::null()) };
            }
            WM_ERASEBKGND => return 1,
            WM_GETMINMAXINFO => self.on_limits(b),
            WM_NCCALCSIZE => {
                if a == 0 || !self.how.own_bar {
                    return self.usual(msg, a, b);
                }
                return self.on_frame(a, b);
            }
            WM_NCHITTEST => return self.on_hit(a, b),

            WM_MOUSEMOVE => self.on_move(point_of(b), false),
            WM_NCMOUSEMOVE => {
                self.on_border(a as isize);
                if a as isize >= HTMINBUTTON && self.how.own_bar {
                    self.on_move(self.point_inside(b), true);
                }
                return self.usual(msg, a, b);
            }
            WM_MOUSELEAVE => self.on_leave(false),
            WM_NCMOUSELEAVE => {
                self.leave_border();
                if self.how.own_bar {
                    self.on_leave(true);
                }
            }
            WM_TIMER => {
                if a != DWELL_TIMER && a != OVER_TIMER {
                    return self.usual(msg, a, b);
                }
                self.on_drag_timer(a);
            }
            WM_SIZING => {
                self.on_sizing(a as u32);
                return self.usual(msg, a, b);
            }
            WM_EXITSIZEMOVE => self.on_drag_end(),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.on_down(0, b),
            WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => self.on_down(1, b),
            WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => self.on_down(2, b),
            WM_XBUTTONDOWN | WM_XBUTTONDBLCLK => {
                self.on_down(2 + high_word(a), b);
                return 1;
            }
            WM_LBUTTONUP => self.on_up(0, b),
            WM_RBUTTONUP => self.on_up(1, b),
            WM_MBUTTONUP => self.on_up(2, b),
            WM_XBUTTONUP => {
                self.on_up(2 + high_word(a), b);
                return 1;
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCLBUTTONUP => {
                let hit = a as isize;
                if msg == WM_NCLBUTTONDOWN && is_border(hit) {
                    self.ask_drag(a as u32 - 9);
                    // Comes back when the user has let go
                    let done = self.usual(msg, a, b);
                    self.on_drag_end();
                    return done;
                }
                if !self.how.own_bar || !is_bar_button(hit) {
                    return self.usual(msg, a, b);
                }
                self.on_bar_button(hit, msg != WM_NCLBUTTONUP, b);
            }
            WM_CAPTURECHANGED => self.on_capture_lost(),
            WM_MOUSEWHEEL => self.on_wheel(a, b, false),
            WM_MOUSEHWHEEL => self.on_wheel(a, b, true),
            WM_SETCURSOR => {
                if point_of(b).x as isize != HTCLIENT {
                    return self.usual(msg, a, b);
                }
                show_cursor(self.cursor.get());
                return 1;
            }

            WM_KEYDOWN | WM_KEYUP => self.on_key(msg == WM_KEYDOWN, a, b),
            WM_SYSKEYDOWN | WM_SYSKEYUP => {
                self.on_key(msg == WM_SYSKEYDOWN, a, b);
                return self.usual(msg, a, b);
            }
            // Without this Alt with a letter beeps. Alt+Space opens the window's menu.
            WM_SYSCHAR => {
                if a == 0x20 {
                    return self.usual(msg, a, b);
                }
            }
            // Alt alone would stop the window until the next key: SC_KEYMENU
            WM_SYSCOMMAND => {
                if a & 0xfff0 != 0xf100 || b == 0x20 {
                    return self.usual(msg, a, b);
                }
            }
            WM_CHAR => self.on_char(a as u32),
            WM_UNICHAR => {
                if a != 0xffff && is_text(a as u32) {
                    self.say(Event::Text(char_text(a as u32)));
                }
                return 1;
            }
            // Without ISC_SHOWUICOMPOSITIONWINDOW, as the app shows that itself
            WM_IME_SETCONTEXT => return self.usual(msg, a, b & !0x8000_0000),
            WM_IME_STARTCOMPOSITION => self.place_candidates(),
            WM_IME_COMPOSITION => self.on_compose(b),
            WM_IME_ENDCOMPOSITION => self.say(Event::Compose { text: String::new(), caret: 0 }),

            WM_SETFOCUS => self.say(Event::Focus(true)),
            WM_KILLFOCUS => self.say(Event::Focus(false)),
            WM_SETTINGCHANGE => self.read_settings(false),
            WM_DROPFILES => self.on_drop(a),
            WM_CLOSE => self.say(Event::Close),
            WM_DESTROY => {
                self.on_tray(TrayNews::Gone);
                free_icons(self.window());
                let overlay = self.shared.lock().drag.overlay;
                if !overlay.is_none() {
                    DestroyWindow(overlay);
                }
                PostQuitMessage(0);
            }
            WM_TRAY => self.on_tray(TrayNews::Mouse(b as u32)),
            WM_COPYDATA => return self.on_handed(b).into(),
            _ => {
                let made = self.taskbar_made.get();
                if made != 0 && msg == made {
                    self.on_tray(TrayNews::Again);
                }
                return self.usual(msg, a, b);
            }
        }
        0
    }

    /// Tells the app the new size and waits a moment for a frame in it, so the edge and the content move together.
    fn on_size(&self, a: usize, b: isize) {
        let minimized = a == 1;
        {
            let mut state = self.shared.lock();
            state.minimized = minimized;
            state.maximized = a == 2;
        }
        self.tell_visible();
        if minimized {
            self.end_drag();
            return;
        }
        let (w, h) = (u32::from(b as u16), u32::from((b >> 16) as u16));
        let drawn_there = self.dragged_to();
        self.say_size(w, h);
        if !drawn_there {
            self.wait_for_frame(w, h);
        }
    }

    /// Says when the window appears or goes, once each.
    pub fn tell_visible(&self) {
        let seen = {
            let state = self.shared.lock();
            state.visible && !state.minimized
        };
        if self.seen.replace(seen) != seen {
            self.say(Event::Visible(seen));
        }
    }

    fn say_size(&self, w: u32, h: u32) {
        let dpi = self.dpi();
        self.say(Event::Resize { w: points(w as i32, dpi), h: points(h as i32, dpi), scale: dpi as f32 / 96.0 });
    }

    fn wait_for_frame(&self, w: u32, h: u32) {
        let until = seconds() + f64::from(self.how.patience) / 1000.0;
        loop {
            {
                let state = self.shared.lock();
                if !state.visible || state.closing || state.late || state.shown == (w, h) {
                    return;
                }
            }
            let left = until - seconds();
            if left <= 0.0 {
                break;
            }
            self.wait_presented((left * 1000.0).ceil() as u32);
        }
        // It's busy with something else: no more waiting until it's back, or the window would stutter
        self.shared.lock().late = true;
    }

    /// Sleeps until the app has presented or answered. Other threads can be waiting for an answer from this window, DXGI
    /// among them, so those get through.
    pub fn wait_presented(&self, ms: u32) {
        const QS_SENDMESSAGE: u32 = 0x40;
        let presented = self.shared.presented.raw();
        // SAFETY: one handle, which is open for as long as `shared`
        if unsafe { MsgWaitForMultipleObjectsEx(1, &presented, ms, QS_SENDMESSAGE, 0) } == 1 {
            PeekMessageW(&mut Message::default(), Hwnd::NONE, 0, 0, QS_SENDMESSAGE << 16);
        }
    }

    fn on_dpi(&self, a: usize, b: isize) {
        self.dpi.set((a as u16).into());
        // What's around the window is made for the old scale
        if self.shared.lock().drag.phase == DragPhase::On {
            self.no_overlay.set(true);
            self.end_drag();
        }
        // SAFETY: this message comes with a RECT
        let r = unsafe { *(b as *const Box32) };
        let window = self.window();
        SetWindowPos(window, Hwnd::NONE, r.l, r.t, r.r - r.l, r.b - r.t, SWP_NOZORDER | SWP_NOACTIVATE);
        let c = client_rect(window);
        if c.r > 0 && c.b > 0 {
            self.say_size(c.r as u32, c.b as u32);
        }
    }

    fn on_limits(&self, b: isize) {
        let how = &self.how;
        let min = self.outer_size(how.min_w, how.min_h);
        let max = self.outer_size(how.max_w, how.max_h);
        // SAFETY: this message comes with a MINMAXINFO to change, which nobody else has meanwhile
        let limits = unsafe { &mut *(b as *mut MinMax) };
        if how.min_w > 0.0 {
            limits.min_track.x = min.x;
        }
        if how.min_h > 0.0 {
            limits.min_track.y = min.y;
        }
        if how.max_w > 0.0 {
            limits.max_track.x = max.x;
        }
        if how.max_h > 0.0 {
            limits.max_track.y = max.y;
        }
    }

    /// Takes the title bar away and leaves the borders that resize.
    fn on_frame(&self, a: usize, b: isize) -> isize {
        let r = b as *mut Box32;
        // SAFETY: with `a` set this message comes with a NCCALCSIZE_PARAMS, which starts with the window's RECT
        let top = unsafe { (*r).t };
        let result = self.usual(WM_NCCALCSIZE, a, b);
        if result != 0 {
            return result;
        }
        // A maximized window sticks out of the screen by its border
        let border = if IsZoomed(self.window()) != 0 { border_size(self.dpi()) } else { 0 };
        // SAFETY: as above, and it's meant to be changed
        unsafe { (*r).t = top + border };
        0
    }

    fn on_hit(&self, a: usize, b: isize) -> isize {
        let usual = self.usual(WM_NCHITTEST, a, b);
        if !self.how.own_bar || usual != HTCLIENT {
            return usual;
        }
        let window = self.window();
        let dpi = self.dpi();
        let p = self.to_points(self.point_inside(b));
        let w = points(client_rect(window).r, dpi);
        let edge = if self.how.fixed || IsZoomed(window) != 0 { 0.0 } else { points(border_size(dpi), dpi) };
        hit_area(&self.shared.lock().areas, p.x, p.y, w, edge)
    }

    /// A position on the screen from an `lParam`, from the window's inside.
    fn point_inside(&self, b: isize) -> Point32 {
        let mut p = point_of(b);
        ScreenToClient(self.window(), &mut p);
        p
    }

    fn on_move(&self, p: Point32, bar: bool) {
        if !bar {
            self.warm_drag();
        }
        let at = self.to_points(p);
        let before = self.at.replace(at);
        let was_inside = self.inside.replace(!bar);
        let was_in_bar = self.in_bar.replace(bar);
        if !(if bar { was_in_bar } else { was_inside }) {
            self.track(bar);
        }
        // Windows repeats moves when something else changed
        if at != before || !(was_inside || was_in_bar) {
            self.say(Event::Move(at));
        }
    }

    /// Asks for the message that the pointer has left the inside, or the frame.
    pub fn track(&self, frame: bool) {
        // TME_LEAVE and TME_NONCLIENT
        let flags = if frame { 0x12 } else { 2 };
        TrackMouseEvent(&mut TrackMouse { size: 24, flags, window: self.window(), hover: 0 });
    }

    fn on_leave(&self, bar: bool) {
        let (left, other) = if bar { (&self.in_bar, &self.inside) } else { (&self.inside, &self.in_bar) };
        left.set(false);
        // From the inside to the bar and back isn't leaving
        if other.get() {
            return;
        }
        self.say(Event::Leave);
        // Presses on the bar don't hold the pointer, so nobody says when the button is released out there
        if self.bar_pressed.get() != 0 {
            self.end_bar_press(vec2(-1.0, -1.0));
        }
    }

    fn end_bar_press(&self, at: Vec2) {
        self.bar_pressed.set(0);
        self.say(Event::Up { at, button: BUTTONS[0], mods: mods_of(0) });
    }

    /// There are 5 buttons, whatever else other programs send.
    fn on_down(&self, n: u32, b: isize) {
        let Some(&button) = BUTTONS.get(n as usize) else { return };
        let p = point_of(b);
        // SM_CXDOUBLECLK
        let slack = GetSystemMetricsForDpi(36, self.dpi());
        let now = Clicks { button: n, count: 0, x: p.x, y: p.y, time: GetMessageTime() as u32 };
        let mut last = self.clicks.get();
        let clicks = count_click(&mut last, now, GetDoubleClickTime(), slack);
        self.clicks.set(last);
        let at = self.to_points(p);
        self.at.set(at);
        let held = self.held.get();
        self.held.set(held | 1 << n);
        if held == 0 {
            SetCapture(self.window());
        }
        self.say(Event::Down { at, button, clicks, mods: mods_of(mods_now()) });
    }

    fn on_up(&self, n: u32, b: isize) {
        let Some(&button) = BUTTONS.get(n as usize) else { return };
        let at = self.to_points(point_of(b));
        let held = self.held.get();
        if held & (1 << n) == 0 {
            // Pressed on a button of the own title bar, and released beside it
            if n == 0 && self.bar_pressed.get() != 0 {
                self.end_bar_press(at);
            }
            return;
        }
        self.held.set(held & !(1 << n));
        if held == 1 << n {
            ReleaseCapture();
        }
        self.say(Event::Up { at, button, mods: mods_of(mods_now()) });
    }

    /// Another window took the pointer in the middle of a press: that's a release that hits nothing.
    fn on_capture_lost(&self) {
        let held = self.held.take();
        if held == 0 {
            return;
        }
        self.say(Event::Leave);
        for (n, &button) in BUTTONS.iter().enumerate() {
            if held & (1 << n) != 0 {
                self.say(Event::Up { at: vec2(-1.0, -1.0), button, mods: mods_of(0) });
            }
        }
    }

    /// The app's own minimize, maximize and close. Windows only shows its snap layouts when these aren't part of the
    /// inside, so they arrive here. The app sees the presses for its looks, the window acts by itself.
    fn on_bar_button(&self, which: isize, down: bool, b: isize) {
        let at = self.to_points(self.point_inside(b));
        let pressed = self.bar_pressed.replace(if down { which } else { 0 });
        let (button, mods) = (BUTTONS[0], mods_of(0));
        self.say(if down { Event::Down { at, button, clicks: 1, mods } } else { Event::Up { at, button, mods } });
        if down || pressed != which {
            return;
        }
        match which {
            HTCLOSE => self.say(Event::Close),
            HTMINBUTTON => self.set_state(Change::Minimize),
            _ => self.set_state(Change::Maximize),
        }
    }

    pub fn set_state(&self, to: Change) {
        // SW_MINIMIZE, SW_MAXIMIZE and SW_RESTORE
        let how = match to {
            Change::Minimize => 6,
            Change::Maximize if IsZoomed(self.window()) == 0 => 3,
            Change::Maximize | Change::Restore => 9,
        };
        ShowWindow(self.window(), if self.shared.desktop.is_some() { calm_way(how) } else { how });
    }

    fn on_wheel(&self, a: usize, b: isize, sideways: bool) {
        let turn = i32::from(high_word(a) as i16);
        let at = self.to_points(self.point_inside(b));
        let time = GetMessageTime() as u32;
        // A touchpad sends small parts of a notch, and a whole one now and then
        let fine = turn % 120 != 0;
        let fine_at = self.fine_at.get();
        let precise = fine || (fine_at != 0 && time.wrapping_sub(fine_at) < 400);
        if fine {
            self.fine_at.set(time.max(1));
        }
        let c = client_rect(self.window());
        // A touchpad's pinch comes with a Ctrl that's only in the message
        let mods = mods_now() & (ALT | SUPER) | if a & 4 != 0 { SHIFT } else { 0 } | if a & 8 != 0 { CTRL } else { 0 };
        let across = sideways || (mods & SHIFT != 0 && !precise);
        let phase = phase_of(precise);
        if mods & CTRL != 0 && !sideways {
            self.say(Event::Pinch { at, scale: pinch_scale(turn), phase });
            return;
        }
        let page = points(if across { c.r } else { c.b }, self.dpi());
        let far = wheel_points(turn, if sideways { self.chars.get() } else { self.lines.get() }, page);
        // Away from the hand is up, and to the right is right
        let dx = if sideways {
            far
        } else if across {
            0.0 - far
        } else {
            0.0
        };
        let dy = if across { 0.0 } else { 0.0 - far };
        self.say(Event::Wheel { at, dx, dy, precise, mods: mods_of(mods), phase });
    }

    fn on_key(&self, down: bool, a: usize, b: isize) {
        // VK_PROCESSKEY: the input method has this one
        if a != 0xe5 {
            self.say(key_event(down, a as u32, b, mods_now()));
        }
    }

    fn on_char(&self, unit: u32) {
        let mut high = self.high.get();
        let c = next_char(&mut high, unit);
        self.high.set(high);
        if is_text(c) {
            self.say(Event::Text(char_text(c)));
        }
    }
}

/// Whether apps should be dark, as set in Windows.
fn has_dark_apps() -> bool {
    const KEY: [u16; 61] = ascii(b"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0");
    const NAME: [u16; 18] = ascii(b"AppsUseLightTheme\0");
    let mut light = 1u32;
    let mut size = 4u32;
    // SAFETY: both names end in a 0. With RRF_RT_REG_DWORD it writes a number of 32 bits or nothing.
    unsafe {
        let out = (&raw mut light).cast();
        RegGetValueW(HKEY_CURRENT_USER, KEY.as_ptr(), NAME.as_ptr(), 0x10, ptr::null_mut(), out, &mut size)
    };
    light == 0
}

#[cfg(test)]
mod tests;
