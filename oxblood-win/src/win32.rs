//! Windows on Windows: a thread for each, their input, clipboard and input methods, and what the desktop around them
//! offers.
//!
//! [`Window`] is a window from the app's side. It's used by the thread that opened it, and its own thread is never held
//! up by that.

mod desk;
mod dialogs;
mod drag;
mod exchange;
mod icon;
mod process;
mod relaunch;
mod shared;
mod sys;
mod thread;
mod translate;

use std::error::Error;
use std::fmt;
use std::io;
use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use std::ptr;
use std::sync::{Arc, mpsc};
use std::thread::{Builder, JoinHandle, sleep};
use std::time::Duration;

use oxblood_core::{Cursor, Event, Rect, is_web_address};

pub use desk::{start_at_login, starts_at_login};
pub use drag::{Drag, DragPhase, TitleBar};
pub use icon::Icon;
pub use process::{arguments, complain, give_reason, read_input, seconds, started_with, write_output};
pub use relaunch::{Launched, is_elevated, relaunch};
pub use shared::{Area, Part, area};
pub use sys::{Box32, Desktop, Hwnd};

use shared::{Change, Command, MAX_AREAS, Shared};
use sys::{
    CreateWaitableTimerExW, GetWindowPlacement, MonitorFromRect, MonitorInfo, PER_MONITOR_AWARE_V2, Placed, Point32,
    SetProcessDpiAwarenessContext, SetThreadDpiAwarenessContext, SetWaitableTimer, Signal, WM_COMMANDS,
    WaitForMultipleObjects, WaitForSingleObject, post,
};
use translate::{clipboard_text, wide};

/// How a window opens. Sizes are of the inside, in points. 0 is no limit.
#[derive(Clone, Debug)]
pub struct Options {
    pub title: String,
    pub w: f32,
    pub h: f32,
    pub min_w: f32,
    pub min_h: f32,
    pub max_w: f32,
    pub max_h: f32,
    /// The user can't resize it.
    pub fixed: bool,
    /// The app draws the title bar and says where it is with [`Window::areas`].
    pub own_bar: bool,
    pub backdrop: Backdrop,
    /// How long a new size waits for a frame in it, in milliseconds
    pub patience: u32,
    /// Where it was last time, from [`Window::placement`]. Goes before `w` and `h`.
    pub placement: Option<Placement>,
    /// Another desktop to open on, for tests. Such a window never takes the focus, whatever it's told.
    pub desktop: Option<Desktop>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            title: String::new(),
            w: 800.0,
            h: 600.0,
            min_w: 0.0,
            min_h: 0.0,
            max_w: 0.0,
            max_h: 0.0,
            fixed: false,
            own_bar: false,
            backdrop: Backdrop::None,
            patience: 100,
            placement: None,
            desktop: None,
        }
    }
}

/// What Windows paints where the app's pixels are transparent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    #[default]
    None,
    Mica,
    Acrylic,
    MicaAlt,
}

/// The title bar's color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Light,
    Dark,
    System,
}

/// How [`Window::show`] brings a window on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Usual,
    /// Without taking the focus
    Quiet,
    Maximized,
}

/// Where a window is, in pixels of the desktop. `x` to `h` are of the size it goes back to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub maximized: bool,
}

/// Why a window didn't open, with the code from Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotOpened {
    pub step: Step,
    pub code: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Memory,
    Thread,
    Class,
    Window,
}

impl NotOpened {
    fn new(step: Step, error: &io::Error) -> Self {
        Self { step, code: error.raw_os_error().unwrap_or(0) as u32 }
    }
}

impl fmt::Display for NotOpened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.step {
            Step::Memory => "Windows has no memory left for it",
            Step::Thread => "Windows didn't start a thread for it",
            Step::Class => "Windows didn't take the description of its class",
            Step::Window => {
                "Windows refused to make it. A session without a desktop, like a service, can't have windows"
            }
        };
        write!(f, "{what} (error {}).", self.code)
    }
}

impl Error for NotOpened {}

/// Why [`wait`] came back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woke {
    /// There are events in one of the windows.
    Events,
    /// By a [`Waker`].
    Poked,
    /// The handle at this place in the list, see [`wait_with`].
    Handle(usize),
    TimeOut,
}

/// For [`wait`]: however long it takes.
pub const FOREVER: u32 = u32::MAX;

/// Until the window that [`Window::cursor`] sets.
const ARROW: u16 = 32512;

/// An open window. Dropping it closes the window and its thread. The swapchain has to be gone by then.
pub struct Window {
    shared: Arc<Shared>,
    /// Taken when it closes
    thread: Option<JoinHandle<()>>,
}

impl Window {
    /// Opens it hidden, so there's something to see from the start: call [`Window::show`] after the first frame.
    pub fn open(options: Options) -> Result<Self, NotOpened> {
        // Fails when it was already set, which is fine
        SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2);
        let shared =
            Arc::new(Shared::new(options.desktop).map_err(|e| NotOpened::new(Step::Memory, &e))?);
        let how = thread::How::new(&options);
        let (tell, told) = mpsc::sync_channel(1);
        let theirs = Arc::clone(&shared);
        let run = move || {
            thread::run(theirs, how, |made| {
                // Whoever opens it is listening
                let _ = tell.send(made);
            });
        };
        let thread =
            Builder::new().name("window".into()).spawn(run).map_err(|e| NotOpened::new(Step::Thread, &e))?;
        // The thread can also end without a word
        told.recv().unwrap_or(Err(NotOpened { step: Step::Window, code: 0 }))?;
        Ok(Self { shared, thread: Some(thread) })
    }

    /// For the renderer.
    pub fn handle(&self) -> Hwnd {
        self.shared.lock().window
    }

    /// Everything that happened since the last time, oldest first.
    pub fn events(&self) -> Vec<Event> {
        self.shared.take_events()
    }

    pub fn waker(&self) -> Waker {
        Waker(Arc::clone(&self.shared.poke))
    }

    /// Call this after presenting a frame of this size in pixels. While the user resizes, the window waits for it.
    pub fn presented(&self, w: u32, h: u32) {
        {
            let mut state = self.shared.lock();
            state.shown = (w, h);
            state.late = false;
        }
        self.shared.presented.set();
    }

    pub fn placement(&self) -> Placement {
        // The app's thread may see every monitor as 100%, the window's thread doesn't
        let before = SetThreadDpiAwarenessContext(PER_MONITOR_AWARE_V2);
        let placement = self.placement_in_pixels();
        SetThreadDpiAwarenessContext(before);
        placement.unwrap_or_default()
    }

    fn placement_in_pixels(&self) -> Option<Placement> {
        let none = Point32::default();
        let mut placed =
            Placed { size: 44, flags: 0, show: 0, min_at: none, max_at: none, usual: Box32::default() };
        if GetWindowPlacement(self.handle(), &mut placed) == 0 {
            return None;
        }
        let r = placed.usual;
        // This rectangle counts from the corner of the monitor's part without the taskbar
        let (dx, dy) = MonitorInfo::of(MonitorFromRect(&r, 2))
            .map_or((0, 0), |screen| (screen.work.l - screen.all.l, screen.work.t - screen.all.t));
        Some(Placement { x: r.l + dx, y: r.t + dy, w: r.r - r.l, h: r.b - r.t, maximized: self.is_maximized() })
    }

    /// Shows it, or brings it to the front.
    pub fn show(&self, how: Show) {
        self.shared.command(Command::Show(how));
    }

    /// Takes it off the screen and the taskbar. Everything else goes on.
    pub fn hide(&self) {
        self.shared.command(Command::Hide);
    }

    pub fn title(&self, text: &str) {
        self.shared.command(Command::Title(wide(text)));
    }

    pub fn cursor(&self, cursor: Cursor) {
        let id = match cursor {
            Cursor::Default => ARROW,
            // Windows has no hand that grabs
            Cursor::Pointer | Cursor::Grab | Cursor::Grabbing => 32649,
            Cursor::Text => 32513,
            Cursor::Move => 32646,
            Cursor::NotAllowed => 32648,
            Cursor::Crosshair => 32515,
            Cursor::ResizeX => 32644,
            Cursor::ResizeY => 32645,
            Cursor::ResizeNwse => 32642,
            Cursor::ResizeNesw => 32643,
            Cursor::Hidden => {
                self.shared.command(Command::Cursor(None));
                return;
            }
        };
        self.shared.command(Command::Cursor(Some(id)));
    }

    /// Where the caret is, in points. `None` turns input methods off.
    pub fn ime(&self, caret: Option<Rect>) {
        self.shared.command(Command::Ime(caret));
    }

    pub fn to_clipboard(&self, text: &str) {
        self.shared.command(Command::Copy(wide(&clipboard_text(text))));
    }

    /// The answer is an [`Event::Paste`], also when there's no text.
    pub fn ask_clipboard(&self) {
        self.shared.command(Command::Paste);
    }

    /// Opens web and mail addresses. Anything else could start a program, so it's ignored.
    pub fn open_url(&self, url: &str) {
        if is_web_address(url) {
            self.shared.command(Command::Url(wide(url)));
        }
    }

    /// Moves the window's top left corner, in pixels of the desktop.
    pub fn move_to(&self, x: i32, y: i32) {
        self.shared.command(Command::Place(x, y));
    }

    /// The inner size in points.
    pub fn resize(&self, w: f32, h: f32) {
        self.shared.command(Command::Size(w, h));
    }

    pub fn minimize(&self) {
        self.shared.command(Command::State(Change::Minimize));
    }

    /// Or back to its size before.
    pub fn maximize(&self) {
        self.shared.command(Command::State(Change::Maximize));
    }

    pub fn restore(&self) {
        self.shared.command(Command::State(Change::Restore));
    }

    pub fn look(&self, look: Look) {
        self.shared.command(Command::Look(look));
    }

    pub fn is_minimized(&self) -> bool {
        self.shared.lock().minimized
    }

    pub fn is_maximized(&self) -> bool {
        self.shared.lock().maximized
    }

    /// Frames a second of the monitor it opened on.
    pub fn refresh_rate(&self) -> u32 {
        self.shared.lock().hz
    }

    /// Says where the own title bar is. At most 48.
    pub fn areas(&self, areas: &[Area]) {
        let mut state = self.shared.lock();
        state.areas.clear();
        state.areas.extend(areas.iter().take(MAX_AREAS));
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.shared.end_dialogs();
        self.shared.lock().closing = true;
        self.shared.presented.set();
        post(self.handle(), WM_COMMANDS);
        let Some(thread) = self.thread.take() else { return };
        // It answers at once, unless something holds its thread. That goes on alone then.
        // SAFETY: the handle is open for as long as `thread`
        if unsafe { WaitForSingleObject(thread.as_raw_handle(), 5000) } == 0 {
            // Nothing more to say about one that panicked
            let _ = thread.join();
        }
    }
}

impl fmt::Debug for Window {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Window({:#x})", self.handle().0)
    }
}

/// Wakes [`wait`] from any thread, also after the window has closed, when it does nothing.
#[derive(Clone, Debug)]
pub struct Waker(Arc<Signal>);

impl Waker {
    pub fn wake(&self) {
        self.0.set();
    }
}

/// Sleeps until there's an event in one of `windows`, someone wakes them or `ms` are over. 0% CPU meanwhile. Takes at most
/// 32 windows.
pub fn wait(windows: &[&Window], ms: u32) -> Woke {
    wait_with(windows, &[], ms)
}

/// The same, and until one of `handles` is set. Takes at most 64, of which each window needs two.
pub fn wait_with(windows: &[&Window], handles: &[BorrowedHandle<'_>], ms: u32) -> Woke {
    const MOST: usize = 64;
    let has_events = || windows.iter().any(|w| !w.shared.lock().events.is_empty());
    if has_events() {
        return Woke::Events;
    }
    let own_count = windows.len() * 2;
    let mut count = own_count + handles.len();
    assert!(count <= MOST);
    if count == 0 {
        // Also for `FOREVER`, which are 49 days here
        sleep(Duration::from_millis(ms.into()));
        return Woke::TimeOut;
    }
    let mut all = [ptr::null_mut(); MOST];
    for (pair, w) in all.as_chunks_mut::<2>().0.iter_mut().zip(windows) {
        *pair = [w.shared.event.raw(), w.shared.poke.raw()];
    }
    for (place, handle) in all[own_count..].iter_mut().zip(handles) {
        *place = handle.as_raw_handle();
    }
    // A time-out may come 15 ms late, which would make animations jerk. This timer is exact, from Windows 10 1803 on.
    let timer = if (1..=100).contains(&ms) && count < MOST { exact_timer(ms) } else { None };
    if let Some(timer) = &timer {
        all[count] = timer.as_raw_handle();
        count += 1;
    }
    let start = seconds();
    let mut left = ms;
    loop {
        // SAFETY: the first `count` are handles that stay open, each for as long as its owner
        let r = unsafe { WaitForMultipleObjects(count as u32, all.as_ptr(), 0, left) } as usize;
        if r >= own_count + handles.len() {
            return Woke::TimeOut;
        }
        if r >= own_count {
            return Woke::Handle(r - own_count);
        }
        if r % 2 == 1 {
            return Woke::Poked;
        }
        // The event may be about something that was already taken out
        if has_events() {
            return Woke::Events;
        }
        if ms != FOREVER {
            let spent = ((seconds() - start) * 1000.0) as u32;
            if spent >= ms {
                return Woke::TimeOut;
            }
            left = ms - spent;
        }
    }
}

/// `None` where Windows has none.
fn exact_timer(ms: u32) -> Option<OwnedHandle> {
    const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 2;
    const TIMER_ALL_ACCESS: u32 = 0x1f_0003;
    // In 100 ns, less than 0 for from now on
    let due = -i64::from(ms) * 10_000;
    // SAFETY: a timer without a name, which is ours alone and calls nothing
    unsafe {
        let timer = CreateWaitableTimerExW(
            ptr::null(),
            ptr::null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS,
        );
        if timer.is_null() {
            return None;
        }
        let timer = OwnedHandle::from_raw_handle(timer);
        let set = SetWaitableTimer(timer.as_raw_handle(), &due, 0, ptr::null(), ptr::null(), 0);
        (set != 0).then_some(timer)
    }
}

#[cfg(test)]
mod tests;
