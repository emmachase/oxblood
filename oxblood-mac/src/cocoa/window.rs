//! The window from the app's side.

use std::error::Error;
use std::ffi::c_void;
use std::fmt;
use std::rc::Rc;

use oxblood_core::{Cursor, Event, Rect, is_web_address};

use super::api::{app, array_of, bounds_of, defaults, has, set_pointer_in, workspace};
use super::dialogs::{add_item, file_url};
use super::frame::{Area, BOTTOM, Limits, Part, RIGHT, pulled};
use super::process::seconds;
use super::pump::{Waker, end_transaction, pump, set_frame};
use super::queue::pasted;
use super::state::{POINTER, Shared, State};
use super::typing::end_marked;
use super::view::{KEEPER, keeper_class, left, refresh, settle, show_cursor, view_class};
use crate::geometry::{Bounds, Pair};
use crate::objc::{Flag, Id, NsString, Obj, Pool, Receiver, Sel, class, msg, sel, text_of};

/// Sizes are of the inside, in points. 0 is no limit.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub title: String,
    pub w: f32,
    pub h: f32,
    pub min_w: f32,
    pub min_h: f32,
    pub max_w: f32,
    pub max_h: f32,
    /// The user can't resize it
    pub fixed: bool,
    /// The app draws what's in the title bar and says where it is with [`Window::areas`]. The three buttons stay where they
    /// are, unless one of the areas is a [`Part::Close`].
    pub own_bar: bool,
    /// What's behind the window shows where the app's pixels are transparent
    pub see_through: bool,
    /// Where it was last time, from [`Window::placement`]. Goes before `w` and `h`.
    pub placement: Option<Placement>,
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
            see_through: false,
            placement: None,
        }
    }
}

/// Where a window is, in points of the desktop, whose y goes up. `x` to `h` are of the size it goes back to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub maximized: bool,
}

/// The title bar's color
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Light,
    Dark,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Usual,
    /// Without taking the focus
    Quiet,
    Maximized,
}

/// Why a window didn't open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotOpened {
    /// Not the program's first thread
    Thread,
    Class,
    Window,
}

impl fmt::Display for NotOpened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Thread => "Windows on macOS only work on the program's first thread.",
            Self::Class => "macOS didn't take the description of its class.",
            Self::Window => "macOS refused to make it.",
        })
    }
}

impl Error for NotOpened {}

/// Dropping it closes the window. What draws into its layer has to be gone before.
pub struct Window {
    pub(super) shared: Rc<Shared>,
}

// NSWindowStyleMask: a title, and buttons to close and to minimize
const STYLE_USUAL: u64 = 7;
const STYLE_RESIZABLE: u64 = 8;
const STYLE_WHOLE: u64 = 0x8000;

/// Opening and closing.
impl Window {
    /// Opens it hidden, so there's something to see from the start: call [`Window::show`] after the first frame.
    pub fn open(options: Options) -> Result<Self, NotOpened> {
        let _pool = Pool::open();
        if !on_first_thread() {
            return Err(NotOpened::Thread);
        }
        start_app();
        let views = view_class();
        if views.is_nil() {
            return Err(NotOpened::Class);
        }
        let limits = Limits {
            min_w: options.min_w.into(),
            min_h: options.min_h.into(),
            max_w: options.max_w.into(),
            max_h: options.max_h.into(),
        };
        let inside = Bounds { x: 0.0, y: 0.0, w: options.w.into(), h: options.h.into() };
        let window = make_window(&options, inside).ok_or(NotOpened::Window)?;
        set_limits(&window, limits);
        // SAFETY: the types are those of NSView. `alloc` gives the object to `init`. The layer belongs to the view.
        let (view, layer) = unsafe {
            let empty = msg!(views, c"alloc", fn() -> Obj);
            let view = msg!(empty, c"initWithFrame:", fn(Bounds) -> Option<Id>, inside).ok_or(NotOpened::Window)?;
            msg!(view, c"setWantsLayer:", fn(bool), true);
            let layer = msg!(view, c"layer", fn() -> Obj);
            // The app draws after every change, so AppKit needn't ask. A late frame stays at the top left.
            // NSViewLayerContentsRedrawNever and NSViewLayerContentsPlacementTopLeft
            msg!(view, c"setLayerContentsRedrawPolicy:", fn(i64), 0);
            msg!(view, c"setLayerContentsPlacement:", fn(i64), 11);
            if options.see_through {
                let clear = msg!(class(c"NSColor"), c"clearColor", fn() -> Obj);
                msg!(window, c"setOpaque:", fn(bool), false);
                msg!(window, c"setBackgroundColor:", fn(Obj), clear);
                msg!(layer, c"setOpaque:", fn(bool), false);
            }
            (view, layer)
        };
        let state = State {
            window: window.obj(),
            view: view.obj(),
            layer,
            link: Obj::NIL,
            told: false,
            focused: false,
            visible: false,
            was_visible: false,
            dark: false,
            reduced: false,
            minimized: false,
            maximized: false,
            full: false,
            w: 0.0,
            h: 0.0,
            scale: 1.0,
            usual: Bounds::default(),
            fixed: options.fixed,
            own_bar: options.own_bar,
            limits,
            bar_pressed: Part::Inside,
            as_right: false,
            cursor: Cursor::Default,
            cursor_hidden: false,
            pointer_inside: false,
            pull: None,
            in_transaction: false,
            scroll: None,
            typing: false,
            caret: Bounds::default(),
            ticked: false,
            tick_wanted: false,
        };
        let link = listen(&window, &view);
        let state = State { link: link.obj(), ..state };
        let shared = Rc::new(Shared::new([link, Some(view), Some(window)], state));
        // SAFETY: the view is of our class. The count goes back when the window closes.
        unsafe { set_pointer_in(state.view, POINTER, Rc::into_raw(shared.clone()).cast_mut().cast()) };
        let w = Self { shared };
        // SAFETY: the type is NSWindow's
        unsafe { msg!(state.window, c"center", fn()) };
        if let Some(place) = options.placement {
            w.put(place);
        }
        refresh(&w.shared);
        Ok(w)
    }

    /// In the middle of the screen if where it was isn't there any more.
    fn put(&self, p: Placement) {
        let window = self.shared.state().window;
        let to = Bounds { x: p.x.into(), y: p.y.into(), w: p.w.into(), h: p.h.into() };
        // SAFETY: the types are those of NSWindow
        unsafe {
            set_frame(window, to, false);
            if msg!(window, c"screen", fn() -> Obj).is_nil() {
                msg!(window, c"center", fn());
            }
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        let _pool = Pool::open();
        let shared = &self.shared;
        end_transaction(shared);
        left(shared);
        let panel = shared.asked.borrow().as_ref().map(|asked| asked.panel.clone());
        let s = shared.state();
        // SAFETY: the types are those of NSSavePanel, NSView, NSWindow, NSNotificationCenter and CADisplayLink. The pointer
        // in the view is the one `open` put there, whose count goes back once.
        unsafe {
            msg!(panel, c"cancel:", fn(Obj), Obj::NIL);
            // From here nothing finds its way to `shared` but a dialog that didn't answer yet
            set_pointer_in(s.view, POINTER, std::ptr::null_mut());
            Rc::decrement_strong_count(Rc::as_ptr(shared));
            msg!(s.window, c"setDelegate:", fn(Obj), Obj::NIL);
            let center = msg!(workspace(), c"notificationCenter", fn() -> Obj);
            msg!(center, c"removeObserver:", fn(Obj), s.view);
            // Also makes it let go of the view
            msg!(s.link, c"invalidate", fn());
            msg!(s.window, c"close", fn());
        }
        shared.with(|s| (s.window, s.view, s.layer, s.link) = (Obj::NIL, Obj::NIL, Obj::NIL, Obj::NIL));
        drop(shared.own.take());
    }
}

pub fn on_first_thread() -> bool {
    // SAFETY: a class method of NSThread with this type
    unsafe { msg!(class(c"NSThread"), c"isMainThread", fn() -> Flag) }.is_yes()
}

fn make_window(options: &Options, inside: Bounds) -> Option<Id> {
    let mut style = STYLE_USUAL;
    if !options.fixed {
        style |= STYLE_RESIZABLE;
    }
    if options.own_bar {
        style |= STYLE_WHOLE;
    }
    // SAFETY: the types are those of NSWindow, and `alloc` gives the object to `init`
    unsafe {
        let empty = msg!(class(c"NSWindow"), c"alloc", fn() -> Obj);
        // NSBackingStoreBuffered
        let window = msg!(
            empty,
            c"initWithContentRect:styleMask:backing:defer:",
            fn(Bounds, u64, u64, bool) -> Option<Id>,
            inside,
            style,
            2,
            false
        )?;
        // It's ours to release
        msg!(window, c"setReleasedWhenClosed:", fn(bool), false);
        msg!(window, c"setTitle:", fn(Obj), NsString::new(&options.title).obj());
        if options.own_bar {
            msg!(window, c"setTitlebarAppearsTransparent:", fn(bool), true);
            // NSWindowTitleHidden
            msg!(window, c"setTitleVisibility:", fn(i64), 1);
            // The bar moves it, and nothing else
            msg!(window, c"setMovable:", fn(bool), false);
        }
        Some(window)
    }
}

fn set_limits(window: &Id, l: Limits) {
    // SAFETY: the types are those of NSWindow
    unsafe {
        if l.min_w > 0.0 || l.min_h > 0.0 {
            msg!(window, c"setContentMinSize:", fn(Pair), Pair { x: l.min_w, y: l.min_h });
        }
        if l.max_w > 0.0 || l.max_h > 0.0 {
            let most = |x| if x > 0.0 { x } else { 1.0e5 };
            msg!(window, c"setContentMaxSize:", fn(Pair), Pair { x: most(l.max_w), y: most(l.max_h) });
        }
    }
}

/// Everything the view wants to hear about. Returns the display link, which there is since macOS 14.
fn listen(window: &Id, view: &Id) -> Option<Id> {
    // Entering and leaving, moves, cursors, also when the window isn't active, for all of the view whatever its size
    const TRACKING: u64 = 0x1 | 0x2 | 0x4 | 0x80 | 0x200;
    let view = view.obj();
    // SAFETY: the types are those of NSWindow, NSTrackingArea, NSView, NSNotificationCenter and CADisplayLink. The view has
    // the methods that are named here, and stops listening before it goes.
    unsafe {
        msg!(window, c"setContentView:", fn(Obj), view);
        msg!(window, c"setDelegate:", fn(Obj), view);
        msg!(window, c"makeFirstResponder:", fn(Obj) -> Flag, view);
        let empty = msg!(class(c"NSTrackingArea"), c"alloc", fn() -> Obj);
        let area = msg!(
            empty,
            c"initWithRect:options:owner:userInfo:",
            fn(Bounds, u64, Obj, Obj) -> Option<Id>,
            Bounds::default(),
            TRACKING,
            view,
            Obj::NIL
        );
        msg!(view, c"addTrackingArea:", fn(Obj), area.obj());
        let files = array_of(NsString::new("public.file-url").obj());
        msg!(view, c"registerForDraggedTypes:", fn(Obj), files);
        let center = msg!(workspace(), c"notificationCenter", fn() -> Obj);
        msg!(
            center,
            c"addObserver:selector:name:object:",
            fn(Obj, Sel, Obj, Obj),
            view,
            sel(c"oxbloodOptions:"),
            NsString::new("NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification").obj(),
            Obj::NIL
        );
        if !has(view, c"displayLinkWithTarget:selector:") {
            return None;
        }
        let tick = sel(c"oxbloodTick:");
        let link = msg!(view, c"displayLinkWithTarget:selector:", fn(Obj, Sel) -> Obj, view, tick);
        msg!(link, c"setPaused:", fn(bool), true);
        let run_loop = msg!(class(c"NSRunLoop"), c"currentRunLoop", fn() -> Obj);
        let mode = NsString::new("kCFRunLoopCommonModes");
        msg!(link, c"addToRunLoop:forMode:", fn(Obj, Obj), run_loop, mode.obj());
        Id::keep(link)
    }
}

/// What a program with windows needs once: a place in the Dock, a menu to quit with and AppKit's own start.
pub fn start_app() {
    if !class(KEEPER).is_nil() {
        return;
    }
    let application = app();
    // SAFETY: the types are those of NSApplication, NSNumber, NSDictionary and NSUserDefaults, on the first thread
    unsafe {
        // NSApplicationActivationPolicyRegular, which only programs in a bundle have by themselves
        msg!(application, c"setActivationPolicy:", fn(i64) -> Flag, 0);
        // It only keeps a weak reference, so this one is never let go
        let keeper = msg!(keeper_class(), c"new", fn() -> Option<Id>);
        msg!(application, c"setDelegate:", fn(Obj), keeper.obj());
        std::mem::forget(keeper);
        // Holding a key repeats it. The menu of accents needs text that the view doesn't have.
        let off = msg!(class(c"NSNumber"), c"numberWithInt:", fn(i32) -> Obj, 0);
        let name = NsString::new("ApplePressAndHoldEnabled");
        let settings =
            msg!(class(c"NSDictionary"), c"dictionaryWithObject:forKey:", fn(Obj, Obj) -> Obj, off, name.obj());
        msg!(defaults(), c"registerDefaults:", fn(Obj), settings);
        make_menu(application);
        msg!(application, c"finishLaunching", fn());
    }
}

/// Hide and Quit, with the shortcuts that every program has.
fn make_menu(application: Obj) {
    // SAFETY: the types are those of NSProcessInfo, NSMenu, NSMenuItem and NSApplication, which has both actions
    unsafe {
        let info = msg!(class(c"NSProcessInfo"), c"processInfo", fn() -> Obj);
        let name = text_of(msg!(info, c"processName", fn() -> Obj));
        let bar = msg!(class(c"NSMenu"), c"new", fn() -> Option<Id>);
        let first = msg!(class(c"NSMenuItem"), c"new", fn() -> Option<Id>);
        let menu = msg!(class(c"NSMenu"), c"new", fn() -> Option<Id>);
        add_item(menu.obj(), &NsString::new(&format!("Hide {name}")), sel(c"hide:"), "h");
        add_item(menu.obj(), &NsString::new(&format!("Quit {name}")), sel(c"terminate:"), "q");
        msg!(first, c"setSubmenu:", fn(Obj), menu.obj());
        msg!(bar, c"addItem:", fn(Obj), first.obj());
        msg!(application, c"setMainMenu:", fn(Obj), bar.obj());
    }
}

/// Events and frames.
impl Window {
    /// The `CAMetalLayer`, for the renderer. It exists as long as the window.
    pub fn layer(&self) -> *mut c_void {
        self.shared.state().layer.0
    }

    /// Everything that happened since the last time, oldest first.
    pub fn events(&self) -> Vec<Event> {
        pump(0.0);
        settle(&self.shared, seconds());
        self.shared.take_events()
    }

    pub fn waker(&self) -> Waker {
        Waker::new()
    }

    /// Call this after presenting a frame.
    pub fn presented(&self) {
        end_transaction(&self.shared);
    }

    /// The user pulls at an edge. Frames have to be presented together with the window meanwhile.
    pub fn is_resizing(&self) -> bool {
        self.shared.state().in_transaction
    }

    /// Sleeps until the screen refreshes, at most `secs`. Events wait meanwhile for [`Window::events`]. False when that takes
    /// too long or before macOS 14, where only the renderer waits: it has three textures and gets the next when one is free.
    /// A refresh that came since the last call counts, so several windows can wait one after the other.
    pub fn wait_for_refresh(&self, secs: f64) -> bool {
        let link = self.shared.state().link;
        if link.is_nil() {
            return false;
        }
        end_transaction(&self.shared);
        self.shared.with(|s| s.tick_wanted = true);
        // SAFETY: the type is CADisplayLink's
        unsafe { msg!(link, c"setPaused:", fn(bool), false) };
        let end = seconds() + secs;
        while !self.shared.state().ticked {
            let left = end - seconds();
            if left <= 0.0 {
                return false;
            }
            pump(left);
        }
        self.shared.with(|s| s.ticked = false);
        true
    }
}

/// Where it is and what it looks like.
impl Window {
    /// The NSWindow
    fn at(&self) -> Obj {
        self.shared.state().window
    }

    pub fn placement(&self) -> Placement {
        let State { usual: r, maximized, .. } = self.shared.state();
        Placement { x: r.x as i32, y: r.y as i32, w: r.w as i32, h: r.h as i32, maximized }
    }

    /// Shows it, or brings it to the front.
    pub fn show(&self, how: Show) {
        let _pool = Pool::open();
        let window = self.at();
        // SAFETY: the types are those of NSWindow and NSApplication
        unsafe {
            if how == Show::Maximized && !msg!(window, c"isZoomed", fn() -> Flag).is_yes() {
                msg!(window, c"zoom:", fn(Obj), Obj::NIL);
            }
            if how == Show::Quiet {
                msg!(window, c"orderFrontRegardless", fn());
            } else {
                msg!(app(), c"activateIgnoringOtherApps:", fn(bool), true);
                msg!(window, c"makeKeyAndOrderFront:", fn(Obj), Obj::NIL);
            }
        }
        refresh(&self.shared);
    }

    /// Takes it off the screen. Everything else goes on.
    pub fn hide(&self) {
        let _pool = Pool::open();
        // SAFETY: the type is NSWindow's
        unsafe { msg!(self.at(), c"orderOut:", fn(Obj), Obj::NIL) };
        refresh(&self.shared);
    }

    pub fn title(&self, text: &str) {
        let _pool = Pool::open();
        // SAFETY: the type is NSWindow's
        unsafe { msg!(self.at(), c"setTitle:", fn(Obj), NsString::new(text).obj()) }
    }

    /// The inner size in points. The top left corner stays where it is.
    pub fn resize(&self, w: f32, h: f32) {
        let _pool = Pool::open();
        let s = self.shared.state();
        // SAFETY: a window has a frame
        let from = unsafe { bounds_of(s.window, "frame") };
        let by = Pair { x: (w - s.w).into(), y: (s.h - h).into() };
        let to = pulled(from, RIGHT | BOTTOM, by, s.limits, from.h - f64::from(s.h));
        // SAFETY: it's the window
        unsafe { set_frame(s.window, to, true) };
        refresh(&self.shared);
    }

    pub fn minimize(&self) {
        let _pool = Pool::open();
        // SAFETY: the type is NSWindow's
        unsafe { msg!(self.at(), c"miniaturize:", fn(Obj), Obj::NIL) }
    }

    /// Or back to its size before.
    pub fn maximize(&self) {
        let _pool = Pool::open();
        // SAFETY: the type is NSWindow's
        unsafe { msg!(self.at(), c"zoom:", fn(Obj), Obj::NIL) }
    }

    pub fn restore(&self) {
        let _pool = Pool::open();
        let s = self.shared.state();
        if s.minimized {
            // SAFETY: the type is NSWindow's
            unsafe { msg!(s.window, c"deminiaturize:", fn(Obj), Obj::NIL) }
        } else if s.maximized {
            self.maximize();
        }
    }

    /// To a space of its own and back, as the green button does.
    pub fn full_screen(&self, on: bool) {
        let _pool = Pool::open();
        if self.is_full_screen() != on {
            // SAFETY: the type is NSWindow's
            unsafe { msg!(self.at(), c"toggleFullScreen:", fn(Obj), Obj::NIL) }
        }
    }

    pub fn look(&self, look: Look) {
        let _pool = Pool::open();
        let named = |name| {
            // SAFETY: the type is NSAppearance's
            unsafe { msg!(class(c"NSAppearance"), c"appearanceNamed:", fn(Obj) -> Obj, NsString::new(name).obj()) }
        };
        let appearance = match look {
            Look::Light => named("NSAppearanceNameAqua"),
            Look::Dark => named("NSAppearanceNameDarkAqua"),
            // Without one it's the system's
            Look::System => Obj::NIL,
        };
        // SAFETY: the type is NSWindow's
        unsafe { msg!(self.at(), c"setAppearance:", fn(Obj), appearance) }
    }

    pub fn is_minimized(&self) -> bool {
        self.shared.state().minimized
    }

    pub fn is_maximized(&self) -> bool {
        self.shared.state().maximized
    }

    pub fn is_full_screen(&self) -> bool {
        self.shared.state().full
    }

    /// Nothing of it can be seen. A window that wasn't shown yet can be drawn into.
    pub fn is_hidden(&self) -> bool {
        let s = self.shared.state();
        s.was_visible && !s.visible
    }

    /// Frames a second of the monitor it's on.
    pub fn refresh_rate(&self) -> u32 {
        let _pool = Pool::open();
        // SAFETY: the types are those of NSWindow and NSScreen, which has the second method since macOS 12
        let rate = unsafe {
            let screen = msg!(self.at(), c"screen", fn() -> Obj);
            if has(screen, c"maximumFramesPerSecond") {
                msg!(screen, c"maximumFramesPerSecond", fn() -> i64)
            } else {
                0
            }
        };
        if rate == 0 { 60 } else { rate as u32 }
    }

    /// Says where the own title bar is.
    pub fn areas(&self, areas: &[Area]) {
        let _pool = Pool::open();
        {
            let mut own = self.shared.areas.borrow_mut();
            own.clear();
            own.extend_from_slice(areas);
        }
        let s = self.shared.state();
        if !s.own_bar {
            return;
        }
        let own_buttons = areas.iter().any(|a| a.part == Part::Close);
        // Close, miniaturize and zoom
        for i in 0..3 {
            // SAFETY: the types are those of NSWindow and NSButton
            unsafe {
                let button = msg!(s.window, c"standardWindowButton:", fn(u64) -> Obj, i);
                msg!(button, c"setHidden:", fn(bool), own_buttons);
            }
        }
    }
}

/// What the tree asks for.
impl Window {
    pub fn cursor(&self, cursor: Cursor) {
        let _pool = Pool::open();
        self.shared.with(|s| s.cursor = cursor);
        show_cursor(&self.shared);
    }

    /// Where the caret is, in points. `None` turns input methods off.
    pub fn ime(&self, caret: Option<Rect>) {
        let _pool = Pool::open();
        // SAFETY: the type is NSView's
        let input = unsafe { msg!(self.shared.state().view, c"inputContext", fn() -> Obj) };
        self.shared.with(|s| {
            s.typing = caret.is_some();
            if let Some(r) = caret {
                s.caret = Bounds { x: r.x.into(), y: r.y.into(), w: r.w.into(), h: r.h.into() };
            }
        });
        if caret.is_some() {
            // SAFETY: the type is NSTextInputContext's
            unsafe { msg!(input, c"invalidateCharacterCoordinates", fn()) }
        } else if self.shared.is_composing() {
            // SAFETY: as before
            unsafe { msg!(input, c"discardMarkedText", fn()) }
            end_marked(&self.shared);
        }
    }

    pub fn to_clipboard(&self, text: &str) {
        let _pool = Pool::open();
        let kind = NsString::new(PLAIN_TEXT);
        // SAFETY: the types are those of NSPasteboard
        unsafe {
            msg!(clipboard(), c"clearContents", fn() -> i64);
            let text = NsString::new(text);
            msg!(clipboard(), c"setString:forType:", fn(Obj, Obj) -> Flag, text.obj(), kind.obj());
        }
    }

    /// The answer is an [`Event::Paste`], also when there's no text.
    pub fn ask_clipboard(&self) {
        let _pool = Pool::open();
        // SAFETY: the type is NSPasteboard's, and what it returns is a string or nil
        let text =
            unsafe { text_of(msg!(clipboard(), c"stringForType:", fn(Obj) -> Obj, NsString::new(PLAIN_TEXT).obj())) };
        self.shared.send(pasted(&text));
    }

    /// Opens web and mail addresses. Anything else could start a program, so it's ignored.
    pub fn open_url(&self, url: &str) {
        if !is_web_address(url) {
            return;
        }
        let _pool = Pool::open();
        // SAFETY: the types are those of NSURL and NSWorkspace
        unsafe {
            let address = msg!(class(c"NSURL"), c"URLWithString:", fn(Obj) -> Obj, NsString::new(url).obj());
            if !address.is_nil() {
                msg!(workspace(), c"openURL:", fn(Obj) -> Flag, address);
            }
        }
    }

    /// Shows a file in the Finder.
    pub fn reveal(&self, path: &str) {
        let _pool = Pool::open();
        // SAFETY: the type is NSWorkspace's
        unsafe { msg!(workspace(), c"activateFileViewerSelectingURLs:", fn(Obj), array_of(file_url(path))) }
    }
}

/// `NSPasteboardTypeString`
const PLAIN_TEXT: &str = "public.utf8-plain-text";

fn clipboard() -> Obj {
    // SAFETY: a class method of NSPasteboard with this type
    unsafe { msg!(class(c"NSPasteboard"), c"generalPasteboard", fn() -> Obj) }
}
