//! Windows and the loop: `while win.frame() { view(&mut app, &mut win.ui) }`.

use std::{cell::OnceCell, fmt, rc::Rc, time::Duration};

use oxblood_core::{
    Answer, Event, Fonts, GlyphImage, NEVER, Outcome, Request, Shader, ShaderId, Shaped, TextSpec, Theme, Ui, vec2,
};

use crate::{
    WindowOptions,
    bar::{BarArea, bar_areas},
    desktop::usable,
    drive::{self, Driver},
    platform::{self, Host, HostWaker, Screen},
};

/// Why there's no window, for people.
#[derive(Clone, Debug)]
pub struct CantOpen {
    pub why: String,
}

impl fmt::Display for CantOpen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

impl std::error::Error for CantOpen {}

pub struct Window {
    pub ui: Ui,
    /// The user wants to close it. That's what happens after this frame, unless the app calls [`Window::keep_open`].
    pub closing: bool,
    /// Without a window on the screen, this is what was copied
    pub clipboard: String,

    kept: bool,
    sure: bool,
    ended: bool,
    begun: bool,
    /// The last frame couldn't be painted, or the renderer lost it
    owed: bool,
    /// How many of the frame's requests were carried out, as they stay there while the app declares again
    asked: usize,
    /// It was drawn, so the screen says when the next one may begin
    drew: bool,
    /// To be shown once a frame is drawn, so nobody sees an empty window
    pub(crate) showing: bool,
    shown: bool,
    /// Not hidden or minimized, as the platform says
    pub(crate) there: bool,
    /// Other windows cover it, as the renderer says
    covered: bool,
    /// What the tree was told
    told: bool,
    /// How often the app declared this frame
    passes: u32,
    /// Events that don't come from the platform
    pub(crate) queue: Vec<Event>,
    /// The time the tree lives in
    clock: f64,
    /// When the last frame began, in the platform's time
    last: f64,
    /// It slept until something happened
    rested: bool,
    pub(crate) options: WindowOptions,
    areas: Vec<BarArea>,
    /// Turns since the user let go of a border, see [`Window::follow_drag`]
    letting_go: u32,
    /// The swapchain has to go before its window, so this comes before `host`
    screen: Option<Screen>,
    /// None without a window on the screen
    pub(crate) host: Option<Host>,
    driver: Driver,
    /// The theme follows the system when that changes
    was_dark: bool,
    /// What the system said last, also while the app wants something else
    pub(crate) system_dark: bool,
}

/// Opens a window, or says why not and ends the program. Started with `--drive` there's no window, and the driver is
/// who sees and presses.
pub fn open(options: WindowOptions) -> Window {
    try_open(options).unwrap_or_else(|e| platform::give_up("Can't open the window", &e.why))
}

/// The same for apps that can go on without.
pub fn try_open(mut options: WindowOptions) -> Result<Window, CantOpen> {
    if drive::is_asked_for() {
        let mut win = headless(options);
        win.driver.start();
        return Ok(win);
    }
    options.placement = usable(options.placement);
    let mut host = Host::open(&options)?;
    let screen = open_screen(Some(&host))?;
    if options.dark.is_some() {
        host.dark(options.dark);
    }
    let seen = !options.hidden;
    let mut win = Window::new(options);
    win.host = Some(host);
    win.screen = Some(screen);
    win.showing = seen;
    win.last = platform::now();
    win.tell_visible();
    Ok(win)
}

/// A window that's nowhere to be seen, for tests. Time stands still until [`Window::pass`], and what happens comes from
/// [`Window::send`].
pub fn headless(options: WindowOptions) -> Window {
    let mut win = Window::new(options);
    win.queue.push(Event::Resize { w: win.options.w, h: win.options.h, scale: 1.0 });
    if let Some(dark) = win.options.dark {
        win.queue.push(Event::Dark(dark));
    }
    win.tell_visible();
    win
}

/// The system's fonts, which all windows of a thread share. An app adds its own to them before the first frame:
/// `let names = ox::fonts().add(&std::fs::read("Inter.ttf")?);`
pub fn fonts() -> Rc<dyn Fonts> {
    // Without any, text comes out empty, and `open_screen` says why there's no window
    system_fonts().unwrap_or_else(|_| Rc::new(NoFonts))
}

fn system_fonts() -> Result<Rc<dyn Fonts>, String> {
    thread_local!(static FONTS: OnceCell<Result<Rc<dyn Fonts>, String>> = const { OnceCell::new() });
    FONTS.with(|fonts| fonts.get_or_init(platform::fonts).clone())
}

struct NoFonts;

impl Fonts for NoFonts {
    fn shape(&self, _text: &str, _spec: &TextSpec, _out: &mut Shaped) {}

    fn raster(&self, _font: u32, _glyph: u32, _px: f32, _sub: u32, _out: &mut GlyphImage) {}

    fn add(&self, _file: &[u8]) -> Vec<String> {
        Vec::new()
    }
}

/// The renderer for a window, or one that draws into memory.
pub(crate) fn open_screen(host: Option<&Host>) -> Result<Screen, CantOpen> {
    system_fonts().map_err(|why| CantOpen { why })?;
    Screen::open(host)
}

/// Paints, sleeps until something happens in one of them, and starts the next frame of all. Those that are closed leave
/// the list, and it's false when none is left: `while ox::frames(&mut windows) { for win in &mut windows { .. } }`
pub fn frames(windows: &mut Vec<Window>) -> bool {
    let mut again = false;
    let mut rest = true;
    let mut secs = NEVER;
    for win in &mut *windows {
        again |= win.end_frame();
        if !win.ended {
            rest &= win.may_rest();
            secs = secs.min(win.rest_for());
        }
    }
    windows.retain(|win| !win.ended);
    if windows.is_empty() {
        return false;
    }
    if !again && rest {
        let mut hosts: Vec<_> = windows.iter_mut().filter_map(|win| win.host.as_mut()).collect();
        platform::wait(&mut hosts, secs);
    }
    for win in &mut *windows {
        if !again {
            win.rested = rest;
            win.next_turn();
        }
        win.begin_frame();
    }
    windows.retain(|win| !win.ended);
    !windows.is_empty()
}

/// What became of a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outlook {
    Shown,
    /// It would look like the last one, so nothing was done
    Same,
    /// Other windows cover this one, so [`Screen::is_covered`] is asked now and then
    #[cfg_attr(target_os = "linux", expect(dead_code, reason = "Wayland tells the window and not the renderer"))]
    Covered,
    /// The system wasn't ready. It took the glyphs and pictures, but the scene has to come once more.
    #[cfg_attr(windows, expect(dead_code, reason = "it waits for the swapchain before"))]
    Later,
    /// The device is gone. The next frame comes with every glyph and picture again, to a new device.
    Lost,
    /// It couldn't be drawn, for a reason that may pass. The scene and what came with it have to come again.
    Failed,
}

/// How often to look whether a covered window is still covered, in seconds.
const LOOK_AGAIN: f64 = 0.5;

/// The most passes of one frame before it's painted as it is.
const MAX_PASSES: u32 = 3;

impl Window {
    fn new(options: WindowOptions) -> Self {
        let mut ui = Ui::new(fonts());
        // The tree knows how small and large its window can get
        let WindowOptions { w, h, min_w, min_h, max_w, max_h, fixed, hidden, .. } = options;
        ui.least_size = if fixed { vec2(w, h) } else { vec2(min_w, min_h) };
        ui.most_size = if fixed { vec2(w, h) } else { vec2(max_w, max_h) };
        Self {
            ui,
            closing: false,
            clipboard: String::new(),
            kept: false,
            sure: false,
            ended: false,
            begun: false,
            owed: false,
            asked: 0,
            drew: false,
            showing: true,
            shown: false,
            there: !hidden,
            covered: false,
            told: true,
            passes: 0,
            queue: Vec::new(),
            clock: 0.0,
            last: 0.0,
            rested: false,
            options,
            areas: Vec::new(),
            letting_go: 0,
            screen: None,
            host: None,
            driver: Driver::default(),
            was_dark: true,
            system_dark: true,
        }
    }

    /// Paints what the app declared, sleeps until something happens, the next step of a motion is due or it's
    /// [`Ui::wake_at`], and starts the next frame. False when the window is closed. A window that nobody sees isn't painted
    /// and doesn't move, but wakes up all the same.
    pub fn frame(&mut self) -> bool {
        if self.ended {
            return false;
        }
        let again = self.end_frame();
        if self.ended {
            return false;
        }
        if !again {
            if self.may_rest() {
                let secs = self.rest_for();
                if let Some(host) = &mut self.host {
                    platform::wait(&mut [host], secs);
                }
                self.rested = true;
            }
            self.next_turn();
        }
        self.begin_frame();
        !self.ended
    }

    /// Somebody can see it, as far as anyone knows.
    fn seen(&self) -> bool {
        self.there && !self.covered
    }

    fn tell_visible(&mut self) {
        let seen = self.seen();
        if seen != self.told {
            self.told = seen;
            self.queue.push(Event::Visible(seen));
        }
    }

    /// How long nothing has to happen, in seconds.
    fn rest_for(&self) -> f64 {
        let secs =
            if self.ui.wake_at >= NEVER { NEVER } else { self.ui.wake_at - self.clock - (platform::now() - self.last) };
        // On Wayland the compositor says so by itself
        if self.covered && !cfg!(target_os = "linux") { secs.min(LOOK_AGAIN) } else { secs }
    }

    /// Nothing moves, or nobody can see it.
    fn may_rest(&self) -> bool {
        self.host.is_some()
            && self.letting_go == 0
            && self.begun
            && self.queue.is_empty()
            && !self.showing
            && (!self.seen() || !(self.ui.awake || self.owed))
    }

    /// Finishes the last declaration. True when the app has to declare once more before anything is painted.
    fn end_frame(&mut self) -> bool {
        if !self.begun || self.ended {
            return false;
        }
        self.passes += 1;
        if self.passes >= MAX_PASSES {
            self.ui.again = false;
        }
        if let Some(host) = &mut self.host {
            host.declare(&mut self.ui);
        }
        let outcome = self.ui.finish();
        // Also those of a pass that isn't painted, because only that one knew about the press
        self.do_requests();
        if outcome == Outcome::Again && self.passes < MAX_PASSES {
            return true;
        }
        self.passes = 0;
        self.ui.again = false;
        self.owed = outcome == Outcome::Again;
        if !self.owed {
            self.show_frame();
        }
        self.follow_drag();
        if self.closing {
            if self.kept && !self.sure {
                self.closing = false;
                self.kept = false;
            } else {
                self.shut();
            }
        }
        false
    }

    /// Puts the painted scene on the screen, and the window too when it's the first.
    fn show_frame(&mut self) {
        if !self.seen() && !self.showing {
            return;
        }
        let Some(host) = &mut self.host else { return };
        if host.is_away() {
            self.ui.scene.same = false;
        }
        if !self.ui.scene.same {
            if !host.is_ready() {
                self.owed = true;
                return;
            }
            host.begin_frame();
        }
        let w = (self.ui.size.x * self.ui.scale).round() as u32;
        let h = (self.ui.size.y * self.ui.scale).round() as u32;
        self.follow_drag();
        let (Some(host), Some(screen)) = (&mut self.host, &mut self.screen) else { return };
        match screen.draw(Some(host), &self.ui.scene) {
            Outlook::Shown => {
                self.ui.sent();
                self.drew = true;
            }
            Outlook::Same => self.ui.sent(),
            // With the next frame that something asks for, so that what always fails doesn't keep the computer busy
            Outlook::Failed => {
                host.skip_frame();
                self.ui.scene.same = false;
            }
            Outlook::Covered => {
                self.ui.sent();
                self.covered = true;
            }
            Outlook::Later => {
                host.skip_frame();
                self.ui.sent();
                self.ui.scene.same = false;
                self.owed = true;
                return;
            }
            Outlook::Lost => {
                host.skip_frame();
                self.ui.resend();
                self.owed = true;
                return;
            }
        }
        host.presented(w, h);
        if self.options.own_bar {
            let areas = bar_areas(&self.ui);
            if areas != self.areas {
                host.bar(&areas);
                self.areas = areas;
            }
        }
        if self.showing {
            let quiet = self.options.quiet && !self.shown;
            let large = !self.shown && self.options.placement.is_some_and(|p| p.maximized);
            host.show(quiet, large);
            // Nobody tells that a window didn't get the keyboard
            if quiet {
                self.ui.active = false;
            }
            self.showing = false;
            self.shown = true;
        }
    }

    /// While the user drags a border the frames go to an overlay, on Windows. It goes once it has shown the last size, or
    /// something keeps the app from drawing that.
    fn follow_drag(&mut self) {
        let (Some(host), Some(screen)) = (&mut self.host, &mut self.screen) else { return };
        let letting_go = screen.follow_drag(host, self.letting_go > 10);
        self.letting_go = if letting_go { self.letting_go + 1 } else { 0 };
        if screen.is_blank() {
            self.ui.scene.same = false;
            self.owed = true;
        }
    }

    /// Collects what happened and moves the clock.
    fn next_turn(&mut self) {
        let Some(host) = &mut self.host else {
            if !self.begun {
                return;
            }
            let turn = self.driver.next(&mut self.screen, &mut self.ui);
            self.clock += turn.secs;
            for event in turn.events {
                self.hear(event);
            }
            if turn.stop {
                self.close();
            }
            self.settle_queue();
            return;
        };
        let step = 1.0 / f64::from(host.refresh_rate());
        if self.drew || (!self.rested && !host.is_ready()) {
            if let Some(screen) = &mut self.screen {
                screen.wait(host);
            }
            host.pace();
        } else if !self.rested {
            std::thread::sleep(Duration::from_secs_f64(step));
        }
        self.drew = false;
        let events = host.events();
        let (gone, covered) = (host.is_gone(), host.is_covered());
        for event in events {
            self.hear(event);
        }
        if gone {
            self.close();
        }
        if self.covered {
            self.covered = self.screen.as_mut().is_some_and(Screen::is_covered);
        }
        self.covered |= covered;
        self.follow_drag();
        self.settle_queue();
        let now = platform::now();
        self.clock += now - self.last;
        // A motion that starts after a rest starts at its beginning, however long the rest was
        if self.rested {
            self.ui.now = self.ui.now.max(self.clock - step);
        }
        self.last = now;
        self.rested = false;
    }

    /// Something comes from the platform. The app may have its own mind about dark and light.
    fn hear(&mut self, event: Event) {
        self.queue.push(if let Event::Dark(on) = event {
            self.system_dark = on;
            Event::Dark(self.options.dark.unwrap_or(on))
        } else {
            event
        });
    }

    /// The platform only knows half of whether it's seen, so its word is replaced by the whole.
    fn settle_queue(&mut self) {
        let there = &mut self.there;
        self.queue.retain(|event| {
            if let Event::Visible(on) = event {
                *there = *on;
                return false;
            }
            true
        });
        self.tell_visible();
    }

    fn begin_frame(&mut self) {
        let events = std::mem::take(&mut self.queue);
        self.closing |= events.iter().any(|event| matches!(event, Event::Close));
        if !self.ui.again {
            self.asked = 0;
        }
        // It comes with another size or place, so there's a frame for it already
        if let Some(host) = &self.host {
            self.ui.maximized = host.is_maximized();
        }
        self.ui.begin(events, self.clock);
        if self.ui.dark != self.was_dark {
            self.was_dark = self.ui.dark;
            self.ui.theme = if self.ui.dark { Theme::dark() } else { Theme::light() };
        }
        self.begun = true;
    }

    fn shut(&mut self) {
        self.ended = true;
        self.screen = None;
        self.host = None;
    }

    /// Closes the window after this frame.
    pub fn close(&mut self) {
        self.closing = true;
        self.sure = true;
    }

    /// Refuses to close, for example to ask whether to save first, or to go on hidden with [`Window::hide`]. Only counts
    /// while `win.closing`.
    pub fn keep_open(&mut self) {
        if self.closing {
            self.kept = true;
        }
    }

    pub fn is_open(&self) -> bool {
        !self.ended
    }

    fn do_requests(&mut self) {
        // The driver tells and answers them itself
        if self.driver.is_on() {
            return;
        }
        let from = std::mem::replace(&mut self.asked, self.ui.requests.len());
        for request in &self.ui.requests[from..] {
            match (&mut self.host, request) {
                (Some(host), Request::Ask { key, question }) => {
                    if !host.ask(key, question) {
                        platform::complain(&format!("Nobody can answer {key:?}: it takes a session bus"));
                        self.queue.push(Event::Answer { key: key.clone(), answer: Answer::Cancelled });
                    }
                }
                (Some(host), request) => host.request(request),
                (None, Request::Copy(text)) => self.clipboard.clone_from(text),
                (None, Request::Paste) => self.queue.push(Event::Paste(self.clipboard.clone())),
                (None, _) => {}
            }
        }
    }

    /// A shader for `p.shader(..)` in a canvas. Every system uses another form of it.
    pub fn add_shader(&mut self, shader: &Shader) -> ShaderId {
        // A driven one otherwise only gets a renderer when somebody wants a picture
        if self.screen.is_none() && self.driver.is_on() {
            self.screen = open_screen(None).ok();
        }
        self.screen.as_mut().map_or(ShaderId { n: 0 }, |screen| screen.add_shader(shader))
    }

    /// Lets something happen in the next frame, as if the user did it.
    pub fn send(&mut self, event: Event) {
        self.hear(event);
    }

    /// Moves the time of a window without a screen forward, for the next frame.
    pub fn pass(&mut self, secs: f64) {
        self.driver.secs += secs;
    }

    pub fn waker(&self) -> Waker {
        Waker { host: self.host.as_ref().map(Host::waker) }
    }

    pub fn minimize(&mut self) {
        if let Some(host) = &mut self.host {
            host.minimize();
        }
    }

    /// Or back to the size before.
    pub fn maximize(&mut self) {
        if let Some(host) = &mut self.host {
            host.maximize();
        }
    }

    pub fn is_maximized(&self) -> bool {
        self.host.as_ref().is_some_and(Host::is_maximized)
    }

    /// Gives the inside another size, in points.
    pub fn resize(&mut self, w: f32, h: f32) {
        match &mut self.host {
            Some(host) => host.resize(w, h),
            None => self.queue.push(Event::Resize { w, h, scale: self.ui.scale }),
        }
    }
}

/// Wakes the loop from another thread. It outlives the window without harm.
#[derive(Clone, Debug)]
pub struct Waker {
    host: Option<HostWaker>,
}

impl Waker {
    pub fn wake(&self) {
        if let Some(host) = &self.host {
            host.wake();
        }
    }
}

#[cfg(not(windows))]
impl WindowOptions {
    /// Something behind the window shines through it.
    pub(crate) fn sees_through(&self) -> bool {
        self.backdrop != crate::Backdrop::None
    }
}

#[cfg(test)]
mod tests;
