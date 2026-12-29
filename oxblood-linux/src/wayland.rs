//! A window, input and the clipboard with Wayland. Everything happens on the thread that opened it, resizing too: the
//! compositor never holds up the program, so there's no thread of its own as on Windows.
//!
//! ```no_run
//! # fn main() -> Result<(), oxblood_linux::wayland::Failed> {
//! use oxblood_linux::wayland::{Canvas, FOREVER, Options, Window};
//! let options = Options { title: "Counter".into(), w: 420.0, h: 280.0, ..Options::default() };
//! let mut window = Window::open(options)?;
//! let mut canvas = Canvas::default();
//! loop {
//!     let events = window.wait(FOREVER)?;
//!     // Declare with the events, then if something changed:
//!     if window.frame_due {
//!         // Before what commits: vkQueuePresentKHR or Canvas::show
//!         window.begin_frame()?;
//!         let pixels = vec![255; window.px_w as usize * window.px_h as usize * 4];
//!         canvas.show(&mut window, &pixels)?;
//!     }
//!     window.apply([/* what the tree asked for */])?;
//! }
//! # }
//! ```

/// The arguments of a request.
macro_rules! args {
    ($($arg:expr),*) => { &mut [$($crate::wayland::wire::Argument::from($arg)),*] };
}

mod canvas;
mod clip;
mod cursor;
mod input;
mod keys;
mod process;
mod protocols;
mod relaunch;
mod typing;
mod wire;
mod xkb;

use std::error::Error;
use std::ffi::{CStr, CString, c_void};
use std::fmt;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::rc::Rc;
use std::sync::Arc;

use oxblood_core::{Answer, Event, Request, Vec2, is_web_address, vec2};

pub use crate::sys::{FOREVER, PollFd, seconds, sleep_on};
pub use canvas::Canvas;
pub use clip::file_paths;
pub use input::NOTCH;
pub use process::{
    arguments, complain, give_reason, open_url, pause, program_name, read_input, started_with, variable, write_output,
};
pub use relaunch::{is_root, relaunch};

use crate::sys::{self, Library};
use clip::Clip;
use cursor::CursorState;
use input::{Keyboard, Mouse};
use typing::Typing;
use wire::{Id, Incoming, NULL, Object, Wire, connect};
use xkb::Xkb;

/// Why there's no window, for the user to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub why: String,
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

impl Error for Failed {}

/// A library that's there on every desktop with Wayland, or why it isn't.
fn library(name: &CStr) -> Result<Library, Failed> {
    Library::open(name)
        .ok_or_else(|| Failed { why: format!("{} isn't installed, and windows need it", name.to_string_lossy()) })
}

fn too_old(name: &CStr) -> Failed {
    Failed { why: format!("The installed libraries are too old, {} is missing", name.to_string_lossy()) }
}

/// # Safety
///
/// `F` has to be the type of the function with this name, an `unsafe extern "C" fn`.
unsafe fn function<F: Copy>(library: Library, name: &CStr) -> Result<F, Failed> {
    // SAFETY: the caller says that it's this type
    unsafe { library.function(name) }.ok_or_else(|| too_old(name))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub title: String,
    /// The name of the program's `.desktop` file, for its icon and for grouping windows
    pub app_id: String,
    /// Points, a maximized window gets what the compositor says
    pub w: f32,
    pub h: f32,
    pub min_w: f32,
    pub min_h: f32,
    /// 0 is no limit
    pub max_w: f32,
    pub max_h: f32,
    /// The app draws its title bar even where the system would
    pub own_title_bar: bool,
    /// What's behind the window shows where it isn't painted
    pub see_through: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            title: String::new(),
            app_id: "oxblood".into(),
            w: 800.0,
            h: 600.0,
            min_w: 0.0,
            min_h: 0.0,
            max_w: 0.0,
            max_h: 0.0,
            own_title_bar: false,
            see_through: false,
        }
    }
}

struct Output {
    name: u32,
    at: Object,
    scale: u32,
    shows: bool,
}

/// Dropping it closes the window. What draws into its surface has to be gone before.
pub struct Window {
    wire: Rc<Wire>,
    surface: Object,

    /// Points
    pub size: Vec2,
    /// The size it goes back to from being maximized
    pub usual: Vec2,
    /// The compositor chose the size it has
    large: bool,
    /// Pixels per point
    pub scale: f32,
    pub px_w: u32,
    pub px_h: u32,
    /// The app has to draw a title bar with its buttons, because nobody else does. The edges for resizing work by themselves.
    pub own_title_bar: bool,
    /// It has the keyboard
    pub active: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    /// The compositor is ready for the next frame. Not true again after [`Window::begin_frame`] until it has shown that
    /// one, and it stays false while the window can't be seen.
    pub frame_due: bool,

    // What the compositor offers
    compositor: Object,
    shell: Object,
    shm: Object,
    seat: Object,
    seat_version: u32,
    viewporter: Object,
    scales: Object,
    decorations: Object,
    gestures: Object,
    exporter: Object,
    activation: Object,
    outputs: Vec<Output>,

    // This window's objects
    shell_surface: Object,
    toplevel: Object,
    decoration: Object,
    viewport: Object,
    exact_scale: Object,
    exported: Object,
    frame: Object,

    // Sizes from the compositor, taken over with the `configure` that ends them
    next_w: i32,
    next_h: i32,
    bound_w: i32,
    bound_h: i32,
    /// To answer with the next frame, 0 for none
    serial: u32,
    configured: bool,
    /// Said with [`Event::Visible`]
    hidden: bool,
    /// Tiled or otherwise not free to be resized at the edges
    stuck: bool,
    /// The size isn't told to the compositor yet
    resized: bool,
    options: Options,

    /// For the next [`Window::wait`]
    events: Vec<Event>,
    /// Another thread writes here to wake this one
    wake: Arc<File>,
    /// Buffers the compositor is done with, for [`Canvas`]
    released: Vec<Id>,
    woken: bool,

    mouse: Mouse,
    keys: Keyboard,
    typing: Typing,
    cursor: CursorState,
    clip: Clip,
}

/// Opening and closing.
impl Window {
    /// Opens a window. It shows up with its first frame.
    pub fn open(options: Options) -> Result<Self, Failed> {
        let wire = connect()?;
        let wake =
            sys::wake_counter().map_err(|e| Failed { why: format!("There's nothing to wake the window with: {e}") })?;
        let mut w = Self::new(wire, wake.into(), Keyboard::new(Some(Xkb::load()?)), options);
        w.wire.roundtrip()?;
        w.hear()?;
        if w.compositor.is_none() || w.shell.is_none() {
            return Err(Failed { why: "The compositor has no windows (xdg_wm_base)".into() });
        }

        w.surface = w.wire.make(&w.compositor, 0, "wl_surface", w.wire.version_of(&w.compositor), args![NULL])?;
        if w.viewporter.is_some() {
            w.viewport = w.wire.make(&w.viewporter, 1, "wp_viewport", 1, args![NULL, &w.surface])?;
            if w.scales.is_some() {
                w.exact_scale = w.wire.make(&w.scales, 1, "wp_fractional_scale_v1", 1, args![NULL, &w.surface])?;
            }
        }
        w.start_seat()?;
        w.start_typing()?;
        w.become_window()?;
        Ok(w)
    }

    /// One that has asked the compositor for nothing yet.
    fn new(wire: Wire, wake: File, keys: Keyboard, options: Options) -> Self {
        let size = whole(options.w, options.h);
        Self {
            wire: Rc::new(wire),
            surface: Object::NONE,
            size,
            usual: size,
            large: false,
            scale: 1.0,
            px_w: 0,
            px_h: 0,
            own_title_bar: true,
            active: false,
            maximized: false,
            fullscreen: false,
            frame_due: true,
            compositor: Object::NONE,
            shell: Object::NONE,
            shm: Object::NONE,
            seat: Object::NONE,
            seat_version: 0,
            viewporter: Object::NONE,
            scales: Object::NONE,
            decorations: Object::NONE,
            gestures: Object::NONE,
            exporter: Object::NONE,
            activation: Object::NONE,
            outputs: Vec::new(),
            shell_surface: Object::NONE,
            toplevel: Object::NONE,
            decoration: Object::NONE,
            viewport: Object::NONE,
            exact_scale: Object::NONE,
            exported: Object::NONE,
            frame: Object::NONE,
            next_w: 0,
            next_h: 0,
            bound_w: 0,
            bound_h: 0,
            serial: 0,
            configured: false,
            hidden: false,
            stuck: false,
            resized: true,
            options,
            events: Vec::new(),
            wake: Arc::new(wake),
            released: Vec::new(),
            woken: false,
            mouse: Mouse::default(),
            keys,
            typing: Typing::default(),
            cursor: CursorState::default(),
            clip: Clip::default(),
        }
    }

    /// Makes a window of the surface, which shows up with the next frame.
    fn become_window(&mut self) -> Result<(), Failed> {
        let version = self.wire.version_of(&self.shell);
        self.shell_surface = self.wire.make(&self.shell, 2, "xdg_surface", version, args![NULL, &self.surface])?;
        self.toplevel = self.wire.make(&self.shell_surface, 1, "xdg_toplevel", version, args![NULL])?;
        let options = &self.options;
        if self.decorations.is_some() {
            let args = args![NULL, &self.toplevel];
            self.decoration = self.wire.make(&self.decorations, 1, "zxdg_toplevel_decoration_v1", 1, args)?;
            self.wire.send(&self.decoration, 1, args![if options.own_title_bar { 1 } else { 2 }]);
        }
        self.wire.say(&self.toplevel, 2, &[], &options.title);
        self.wire.say(&self.toplevel, 3, &[], &options.app_id);
        if options.min_w > 0.0 || options.min_h > 0.0 {
            self.wire.send(&self.toplevel, 8, args![options.min_w as i32, options.min_h as i32]);
        }
        if options.max_w > 0.0 || options.max_h > 0.0 {
            self.wire.send(&self.toplevel, 7, args![options.max_w as i32, options.max_h as i32]);
        }
        if self.maximized {
            self.wire.send(&self.toplevel, 9, &mut []);
        }
        // Without contents, which asks for the size
        self.wire.send(&self.surface, 6, &mut []);
        self.configured = false;
        let mut fds = Vec::new();
        loop {
            self.collect()?;
            if self.configured {
                break;
            }
            fds.clear();
            if self.before_sleep(&mut fds) {
                sleep_on(&mut fds, FOREVER);
                self.after_sleep(&fds)?;
            }
        }
        self.resized = true;
        self.measure();
        Ok(())
    }

    /// Takes the window off the screen and out of the lists of windows. It's back with the next frame, see
    /// [`Window::begin_frame`].
    pub fn hide(&mut self) {
        if self.is_away() {
            return;
        }
        self.end_window();
        // An empty surface can become a window again
        self.wire.send(&self.surface, 1, args![NULL, 0, 0]);
        self.wire.send(&self.surface, 6, &mut []);
        // Nobody will ask for the next frame
        self.wire.forget(&mut self.frame);
        self.frame_due = true;
        self.serial = 0;
        self.set_hidden(true);
        self.wire.flush();
    }

    /// Since [`Window::hide`]
    pub fn is_away(&self) -> bool {
        self.toplevel.is_none()
    }

    /// In the order the protocol wants.
    fn end_window(&mut self) {
        self.wire.end(&mut self.exported, 0);
        self.wire.end(&mut self.decoration, 0);
        self.wire.end(&mut self.toplevel, 0);
        self.wire.end(&mut self.shell_surface, 0);
    }

    /// `wl_display`, for `VkWaylandSurfaceCreateInfoKHR`. The swapchain and the `VkSurfaceKHR` have to be gone before the
    /// window is dropped.
    pub fn display(&self) -> *mut c_void {
        self.wire.display()
    }

    /// `wl_surface`, for the same.
    pub fn surface(&self) -> *mut c_void {
        self.surface.id()
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.cursor.unload();
        self.wire.forget(&mut self.frame);
        self.wire.end(&mut self.exact_scale, 0);
        self.wire.end(&mut self.viewport, 0);
        self.end_window();
        self.wire.end(&mut self.surface, 0);
        self.wire.flush();
    }
}

/// Waiting. [`Window::wait`] is for one window. Who sleeps on several at once has its parts: [`Window::collect`] from all, if
/// there's nothing [`Window::before_sleep`] for all, [`sleep_on`], [`Window::after_sleep`] for those that added something,
/// and again.
impl Window {
    /// Sleeps until something happens, `most` seconds passed (0.0 only looks, [`FOREVER`]), the compositor wants a frame or
    /// another thread woke it, and returns what happened. Fails when the compositor is gone.
    pub fn wait(&mut self, most: f64) -> Result<Vec<Event>, Failed> {
        let end = seconds() + most;
        let due_before = self.frame_due;
        // What waits in the socket counts as there already
        let mut looked = false;
        self.woken = false;
        let mut fds = Vec::new();
        loop {
            self.collect()?;
            let now = seconds();
            if self.has_events() || self.woken || self.frame_due != due_before || (looked && now >= end) {
                return Ok(self.take_events());
            }
            fds.clear();
            if self.before_sleep(&mut fds) {
                sleep_on(&mut fds, end.min(self.next_due()) - now);
                self.after_sleep(&fds)?;
            }
            looked = true;
        }
    }

    /// Takes in what was read, and what's due by itself.
    pub fn collect(&mut self) -> Result<(), Failed> {
        self.hear()?;
        let now = seconds();
        self.repeat_keys(now);
        self.glide(now);
        Ok(())
    }

    fn hear(&mut self) -> Result<(), Failed> {
        self.wire.take_in()?;
        while let Some(e) = self.wire.next() {
            self.handle(e)?;
        }
        Ok(())
    }

    /// Whether [`Window::take_events`] has something.
    pub fn has_events(&self) -> bool {
        !self.events.is_empty()
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.events);
        join_moves(&mut events);
        events
    }

    /// Whether another thread woke it since this was asked last.
    pub fn take_wake(&mut self) -> bool {
        std::mem::take(&mut self.woken)
    }

    /// When a held key or a scroll that runs out has to go on, in the time of [`seconds`].
    pub fn next_due(&self) -> f64 {
        self.keys.repeat_at.min(self.mouse.glide_at)
    }

    /// Adds what to sleep on. False when there's more to collect already, then nothing is added.
    pub fn before_sleep(&mut self, fds: &mut Vec<PollFd>) -> bool {
        if !self.wire.prepare_read() {
            return false;
        }
        let sent = self.wire.flush();
        // Readable, and writable while not everything could be sent
        fds.push(PollFd { fd: self.wire.fd, events: if sent { 1 } else { 5 }, revents: 0 });
        fds.push(PollFd { fd: self.wake.as_raw_fd(), events: 1, revents: 0 });
        self.clip.add_fds(fds);
        true
    }

    /// Reads whatever is there. `fds` are those that [`Window::before_sleep`] added.
    pub fn after_sleep(&mut self, fds: &[PollFd]) -> Result<(), Failed> {
        self.wire.finish_read((fds[0].revents & !4) != 0)?;
        if fds[1].revents != 0 {
            // It's empty when somebody else was faster, which doesn't matter
            let _ = (&*self.wake).read(&mut [0; 8]);
            self.woken = true;
        }
        self.move_pipes(&fds[2..]);
        Ok(())
    }

    pub fn waker(&self) -> Waker {
        Waker(self.wake.clone())
    }
}

/// Moves that nobody saw in between become one.
fn join_moves(events: &mut Vec<Event>) {
    events.dedup_by(|next, last| {
        let both = matches!((&*next, &*last), (Event::Move(_), Event::Move(_)));
        if both {
            std::mem::swap(next, last);
        }
        both
    });
}

/// Wakes a window from any thread. Does nothing once the window is closed.
#[derive(Clone, Debug)]
pub struct Waker(Arc<File>);

impl Waker {
    pub fn wake(&self) {
        // It only fails when the counter is full, and then the window wakes anyway
        let _ = (&*self.0).write(&1u64.to_ne_bytes());
    }
}

/// Frames, and what the app asks of the window.
impl Window {
    /// Says that what's committed next is a frame of the current size, and asks for [`Window::frame_due`].
    pub fn begin_frame(&mut self) -> Result<(), Failed> {
        if self.is_away() {
            self.become_window()?;
            self.set_hidden(false);
        }
        if self.serial != 0 {
            self.wire.send(&self.shell_surface, 4, args![self.serial]);
            self.serial = 0;
        }
        if self.resized {
            self.resized = false;
            let (width, height) = (self.size.x as i32, self.size.y as i32);
            self.wire.send(&self.shell_surface, 3, args![0, 0, width, height]);
            if self.viewport.is_some() {
                self.wire.send(&self.viewport, 2, args![width, height]);
            } else {
                self.wire.send(&self.surface, 8, args![self.scale as i32]);
            }
            if !self.options.see_through {
                let mut area = self.wire.make(&self.compositor, 1, "wl_region", 1, args![NULL])?;
                self.wire.send(&area, 1, args![0, 0, width, height]);
                self.wire.send(&self.surface, 4, args![&area]);
                self.wire.end(&mut area, 0);
            }
        }
        if self.frame.is_none() {
            self.frame = self.wire.make(&self.surface, 3, "wl_callback", 1, args![NULL])?;
        }
        self.frame_due = false;
        Ok(())
    }

    /// Does what the tree asked for.
    pub fn apply(&mut self, requests: impl IntoIterator<Item = Request>) -> Result<(), Failed> {
        for r in requests {
            match r {
                Request::Copy(text) => self.put_on_clipboard(text)?,
                Request::Paste => self.paste(),
                Request::Cursor(c) => self.set_cursor(c)?,
                Request::Ime(caret) => self.set_caret(caret),
                Request::OpenUrl(url) => {
                    if is_web_address(&url) {
                        open_url(&url);
                    }
                }
                Request::Title(title) => self.set_title(title),
                // That's for `bus`
                Request::Ask { key, .. } => self.events.push(Event::Answer { key, answer: Answer::Cancelled }),
            }
        }
        self.wire.flush();
        Ok(())
    }

    /// The window for the desktop's programs, so that their dialogs are in front of it: `wayland:` and what the compositor
    /// calls it. Empty when it has no names for windows.
    pub fn name_for_others(&mut self) -> Result<String, Failed> {
        let mut name = String::new();
        if self.exporter.is_none() || self.is_away() {
            return Ok(name);
        }
        // A name is only told once, and lasts as long as this object
        self.wire.end(&mut self.exported, 0);
        self.exported = self.wire.make(&self.exporter, 1, "zxdg_exported_v2", 1, args![NULL, &self.surface])?;
        self.wire.roundtrip()?;
        self.wire.take_in()?;
        while let Some(e) = self.wire.next() {
            if e.from == self.exported.id() {
                name = format!("wayland:{}", e.text());
            } else {
                self.handle(e)?;
            }
        }
        Ok(name)
    }

    /// Brings the window to the front. The compositor only does that for a `token` from what the user pressed, which comes
    /// from the program they pressed it in.
    pub fn activate(&self, token: &str) {
        if token.is_empty() {
            return;
        }
        // The text comes first here, unlike in all requests that `say` is for
        let Ok(token) = CString::new(token) else { return };
        self.wire.send(&self.activation, 2, args![token.as_c_str(), &self.surface]);
        self.wire.flush();
    }

    pub fn set_title(&mut self, title: String) {
        self.wire.say(&self.toplevel, 2, &[], &title);
        self.options.title = title;
    }

    /// Gives it another size, in points, with the next frame. A maximized or tiled one keeps the compositor's.
    pub fn resize(&mut self, size: Vec2) {
        if self.maximized || self.fullscreen || self.stuck {
            return;
        }
        self.size = whole(size.x, size.y);
        self.usual = self.size;
        self.measure();
    }

    /// Lets [`Window::frame_due`] be true again after [`Window::begin_frame`], when nothing was committed.
    pub fn skip_frame(&mut self) {
        self.frame_due = true;
    }
}

/// For a title bar the app draws. The first three need a button that's held.
impl Window {
    /// The window follows the pointer until the button is released.
    pub fn drag(&self) {
        if self.seat.is_some() {
            self.wire.send(&self.toplevel, 5, args![&self.seat, self.mouse.press_serial]);
        }
    }

    /// The same for a side or corner: 1 top, 2 bottom, 4 left, 8 right, added up for corners.
    pub fn drag_edge(&self, edge: u32) {
        if self.seat.is_some() {
            self.wire.send(&self.toplevel, 6, args![&self.seat, self.mouse.press_serial, edge]);
        }
    }

    /// The compositor's menu for windows.
    pub fn show_menu(&self, at: Vec2) {
        if self.seat.is_some() {
            let args = args![&self.seat, self.mouse.press_serial, at.x as i32, at.y as i32];
            self.wire.send(&self.toplevel, 4, args);
        }
    }

    pub fn minimize(&self) {
        self.wire.send(&self.toplevel, 13, &mut []);
    }

    pub fn toggle_maximized(&self) {
        self.wire.send(&self.toplevel, if self.maximized { 10 } else { 9 }, &mut []);
    }

    pub fn toggle_fullscreen(&self) {
        if self.fullscreen {
            self.wire.send(&self.toplevel, 12, &mut []);
        } else {
            self.wire.send(&self.toplevel, 11, args![NULL]);
        }
    }
}

fn whole(x: f32, y: f32) -> Vec2 {
    vec2((x + 0.5).floor().max(1.0), (y + 0.5).floor().max(1.0))
}

/// Halves are rounded up, as `wp_fractional_scale_v1` wants it.
pub fn to_pixels(points: f32, scale: f32) -> u32 {
    ((points * scale + 0.5) as u32).max(1)
}

/// What the compositor says.
impl Window {
    /// Tells the tree about the size and scale, if they changed.
    fn measure(&mut self) {
        let (px_w, px_h) = (to_pixels(self.size.x, self.scale), to_pixels(self.size.y, self.scale));
        if px_w == self.px_w && px_h == self.px_h {
            return;
        }
        self.px_w = px_w;
        self.px_h = px_h;
        self.resized = true;
        self.events.push(Event::Resize { w: self.size.x, h: self.size.y, scale: self.scale });
    }

    /// Everything the compositor says ends up here.
    fn handle(&mut self, mut e: Incoming) -> Result<(), Failed> {
        let from = e.from;
        if from == self.wire.registry.id() {
            if e.op == 0 { self.global(e.uint(0), &e.text(), e.uint(2))? } else { self.global_gone(e.uint(0)) }
        } else if from == self.shell.id() {
            // ping, or it thinks the program hangs
            self.wire.send(&self.shell, 3, args![e.uint(0)]);
        } else if from == self.surface.id() {
            self.surface_event(&e);
        } else if from == self.toplevel.id() {
            self.toplevel_event(&e);
        } else if from == self.shell_surface.id() {
            self.take_configure(e.uint(0));
        } else if from == self.decoration.id() {
            self.own_title_bar = e.uint(0) != 2;
        } else if from == self.exact_scale.id() {
            self.set_scale(e.uint(0) as f32 / 120.0);
        } else if from == self.frame.id() {
            self.wire.forget(&mut self.frame);
            self.frame_due = true;
        } else if from == self.seat.id() {
            if e.op == 0 {
                self.seat_has(e.uint(0))?;
            }
        } else if from == self.mouse.at.id() {
            self.mouse_event(&e)?;
        } else if from == self.mouse.pinch.id() {
            self.pinch_event(&e);
        } else if from == self.keys.at.id() {
            self.key_event(&mut e);
        } else if from == self.typing.at.id() {
            self.typing_event(&e);
        } else if self.clip_event(&mut e) {
            // It was one of the clipboard's
        } else if let Some(o) = self.outputs.iter_mut().find(|o| o.at.id() == from) {
            // scale
            if e.op == 3 {
                o.scale = e.uint(0);
            }
            self.guess_scale();
        } else {
            // Only pictures are left, which say one thing. A closed page's isn't found by anyone.
            self.released.push(from);
        }
        Ok(())
    }

    fn global(&mut self, name: u32, interface: &str, version: u32) -> Result<(), Failed> {
        let bind = |most| self.wire.bind(name, interface, version, most);
        match interface {
            "wl_compositor" => self.compositor = bind(6)?,
            "wl_shm" => self.shm = bind(1)?,
            "wl_output" => {
                let at = bind(2)?;
                self.outputs.push(Output { name, at, scale: 1, shows: false });
            }
            "wl_seat" => {
                if self.seat.is_none() {
                    self.seat = bind(8)?;
                    self.seat_version = version.min(8);
                }
            }
            "wl_data_device_manager" => self.clip.manager = bind(3)?,
            "xdg_wm_base" => self.shell = bind(6)?,
            "wp_viewporter" => self.viewporter = bind(1)?,
            "wp_fractional_scale_manager_v1" => self.scales = bind(1)?,
            "zxdg_decoration_manager_v1" => self.decorations = bind(1)?,
            "wp_cursor_shape_manager_v1" => self.cursor.manager = bind(1)?,
            "zwp_pointer_gestures_v1" => self.gestures = bind(1)?,
            "zxdg_exporter_v2" => self.exporter = bind(1)?,
            "xdg_activation_v1" => self.activation = bind(1)?,
            "zwp_text_input_manager_v3" => self.typing.manager = bind(1)?,
            _ => {}
        }
        Ok(())
    }

    /// Only screens come and go while a program runs.
    fn global_gone(&mut self, name: u32) {
        self.outputs.retain_mut(|o| {
            let gone = o.name == name;
            if gone {
                self.wire.forget(&mut o.at);
            }
            !gone
        });
        self.guess_scale();
    }

    fn surface_event(&mut self, e: &Incoming) {
        if e.op == 2 {
            // preferred_buffer_scale
            if self.exact_scale.is_none() {
                self.set_scale(e.uint(0) as f32);
            }
            return;
        }
        // enter and leave, with the screen
        if e.op > 1 {
            return;
        }
        for o in &mut self.outputs {
            if o.at.id() == e.id(0) {
                o.shows = e.op == 0;
            }
        }
        // Before version 6 nobody says that a window can't be seen, but then it's on no screen
        if self.wire.version_of(&self.shell) < 6 {
            self.set_hidden(!self.outputs.iter().any(|o| o.shows));
        }
        self.guess_scale();
    }

    /// From the screens the window is on, when the compositor doesn't say what it wants.
    fn guess_scale(&mut self) {
        if self.surface.is_none() || self.exact_scale.is_some() {
            return;
        }
        let most = self.outputs.iter().filter(|o| o.shows).map(|o| o.scale).max().unwrap_or(0);
        if most > 0 {
            self.set_scale(most as f32);
        }
    }

    fn set_scale(&mut self, scale: f32) {
        if scale <= 0.0 || scale == self.scale {
            return;
        }
        self.scale = scale;
        if self.configured {
            self.measure();
        }
    }

    fn set_hidden(&mut self, hidden: bool) {
        if self.hidden == hidden {
            return;
        }
        self.hidden = hidden;
        self.events.push(Event::Visible(!hidden));
    }

    fn toplevel_event(&mut self, e: &Incoming) {
        match e.op {
            0 => {
                self.next_w = e.int(0);
                self.next_h = e.int(1);
                self.maximized = false;
                self.fullscreen = false;
                self.stuck = false;
                let mut hidden = false;
                let (states, _) = e.data.as_chunks();
                for state in states {
                    match u32::from_ne_bytes(*state) {
                        1 => self.maximized = true,
                        2 => self.fullscreen = true,
                        5..=8 => self.stuck = true,
                        9 => hidden = true,
                        _ => {}
                    }
                }
                if self.wire.version_of(&self.shell) >= 6 {
                    self.set_hidden(hidden);
                }
            }
            1 => self.events.push(Event::Close),
            2 => {
                self.bound_w = e.int(0);
                self.bound_h = e.int(1);
            }
            _ => {}
        }
    }

    /// xdg_surface.configure: what the toplevel said since the last one counts now.
    fn take_configure(&mut self, serial: u32) {
        self.serial = serial;
        if !self.configured {
            // Not bigger than the screen
            if self.bound_w > 0 {
                self.size.x = self.size.x.min(self.bound_w as f32);
            }
            if self.bound_h > 0 {
                self.size.y = self.size.y.min(self.bound_h as f32);
            }
        }
        let large = self.maximized || self.fullscreen || self.stuck;
        // 0 leaves it to us. Coming back from being maximized that's how it was before.
        if self.large && !large {
            self.size = self.usual;
        }
        if self.next_w > 0 {
            self.size.x = self.next_w as f32;
        }
        if self.next_h > 0 {
            self.size.y = self.next_h as f32;
        }
        if !large {
            self.usual = self.size;
        }
        self.large = large;
        let first = !self.configured;
        self.configured = true;
        if !first {
            self.measure();
        }
    }
}

#[cfg(test)]
mod tests;
