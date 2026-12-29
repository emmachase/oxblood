//! Linux under the loop: Wayland, the desktop over D-Bus, FreeType and Vulkan.

use std::rc::Rc;

use oxblood_core::{Answer, Event, Fonts, MouseButton, Question, Request, Scene, Shader, ShaderId, Ui, Vec2, vec2};
use oxblood_linux::{
    bus::{self, Desk},
    fonts::SystemFonts,
    vulkan::{Gpu, Options},
    wayland::{self, PollFd},
};

pub(crate) use wayland::{Waker as HostWaker, is_root as is_elevated, seconds as now};

use crate::{
    BarPart, CantOpen, Placement, Relaunch, TrayIcon, WindowOptions,
    bar::{BarArea, bar_part_at},
    menu::drawn_menu,
    window::Outlook,
};

/// How long to wait for the compositor's wish for a frame, in seconds. Input isn't held up for longer.
const PACE: f64 = 0.1;

/// Without a wish for this long the window can't be seen, in seconds.
const UNSEEN: f64 = 0.5;

/// How long the first frame waits for the theme, in seconds. Mostly it's there by then.
const SETTLE: f64 = 0.1;

/// A window on Wayland, as the loop wants one.
pub(crate) struct Host {
    win: wayland::Window,
    /// The connection to the desktop
    desk: Desk,
    /// What came in and wasn't asked for yet
    got: Vec<Event>,
    /// The parts of the app's own title bar
    bar: Vec<BarArea>,
    /// The button of it that is held
    held: Option<BarPart>,
    /// When the last frame was painted
    painted: f64,
    covered: bool,
    /// To be maximized with the first frame
    large: bool,
    /// The compositor is gone
    gone: bool,
    /// The desktop had its moment to say which theme it is
    settled: bool,
    /// Lets the window come to the front once, see [`wayland::Window::activate`]
    token: String,
    menu: Option<OpenMenu>,
}

/// An open [`Question::Menu`], which the core draws.
struct OpenMenu {
    key: String,
    items: Vec<String>,
    /// Where the pointer was when it opened
    at: Option<Vec2>,
}

impl Host {
    pub(crate) fn open(o: &WindowOptions) -> Result<Self, CantOpen> {
        // Where it was is the compositor's business
        let (w, h) = o.placement.map_or((o.w, o.h), |p| (p.w as f32, p.h as f32));
        // First, so that it answers while the window opens
        let desk = Desk::open();
        let win = wayland::Window::open(wayland::Options {
            title: o.title.clone(),
            app_id: wayland::program_name(),
            w,
            h,
            min_w: if o.fixed { o.w } else { o.min_w },
            min_h: if o.fixed { o.h } else { o.min_h },
            max_w: if o.fixed { o.w } else { o.max_w },
            max_h: if o.fixed { o.h } else { o.max_h },
            own_title_bar: o.own_bar,
            see_through: o.sees_through(),
        })
        .map_err(|e| CantOpen { why: e.why })?;
        Ok(Self {
            win,
            desk,
            got: Vec::new(),
            bar: Vec::new(),
            held: None,
            painted: 0.0,
            covered: false,
            large: o.placement.is_some_and(|p| p.maximized),
            gone: false,
            settled: false,
            token: bus::start_token(),
            menu: None,
        })
    }

    /// Notes that the compositor is gone when that's what went wrong.
    fn check<T>(&mut self, done: Result<T, wayland::Failed>) -> Option<T> {
        done.inspect_err(|e| {
            if !self.gone {
                complain(&e.why);
            }
            self.gone = true;
        })
        .ok()
    }

    /// Collects what's there. True when that's worth a frame.
    fn look(&mut self) -> bool {
        if self.gone {
            return true;
        }
        let collected = self.win.collect();
        self.check(collected);
        self.desk.turn();
        // Usually nothing has to be done when the compositor is ready for the next frame, but a covered window is seen again
        self.gone
            || self.win.has_events()
            || !self.got.is_empty()
            || self.win.take_wake()
            || (self.covered && self.win.frame_due)
            || self.desk.has_events()
            || self.menu.as_ref().is_some_and(|menu| menu.at.is_none())
    }

    /// Whether a frame may be painted now. The compositor asks for each.
    pub(crate) fn is_ready(&self) -> bool {
        self.win.frame_due
    }

    /// Sleeps until [`Host::is_ready`], but not for long.
    pub(crate) fn pace(&mut self) {
        let end = now() + PACE;
        while !self.win.frame_due && !self.gone {
            let left = end - now();
            if left <= 0.0 {
                return;
            }
            self.wait_for_events(left);
        }
    }

    fn wait_for_events(&mut self, secs: f64) {
        let events = self.win.wait(secs);
        if let Some(events) = self.check(events) {
            self.got.extend(events);
        }
    }

    /// Before a frame that will be shown.
    pub(crate) fn begin_frame(&mut self) {
        if std::mem::take(&mut self.large) {
            self.win.toggle_maximized();
        }
        self.painted = now();
        let begun = self.win.begin_frame();
        self.check(begun);
    }

    /// It wasn't shown after all.
    pub(crate) fn skip_frame(&mut self) {
        self.win.skip_frame();
    }

    /// A frame of this size in pixels is on the screen.
    pub(crate) fn presented(&mut self, _w: u32, _h: u32) {}

    /// Nobody has seen the last frame.
    pub(crate) fn is_covered(&mut self) -> bool {
        self.covered = !self.win.frame_due && now() - self.painted > UNSEEN;
        self.covered
    }

    /// The system took the window away. There's no use in keeping it open.
    pub(crate) fn is_gone(&self) -> bool {
        self.gone
    }

    pub(crate) fn events(&mut self) -> Vec<Event> {
        if !self.gone {
            self.wait_for_events(0.0);
        }
        self.hear_desk();
        let mut events = std::mem::take(&mut self.got);
        events.retain(|event| !self.bar_takes(event));
        // The bar's button to close
        events.append(&mut self.got);
        events
    }

    fn hear_desk(&mut self) {
        if self.settled {
            self.desk.turn();
        } else {
            self.desk.settle(SETTLE);
            self.settled = true;
        }
        for event in self.desk.take() {
            match event {
                bus::Event::Of(event) => self.got.push(event),
                bus::Event::Token { token, now } => {
                    self.token = token;
                    if now {
                        self.show(false, false);
                    }
                }
            }
        }
    }

    /// Does what an own title bar does by itself. True when the app shouldn't hear of it.
    fn bar_takes(&mut self, event: &Event) -> bool {
        match *event {
            Event::Down { at, button, clicks, .. } => {
                let Some(part) = bar_part_at(&self.bar, at) else { return false };
                self.held = (button == MouseButton::Left).then_some(part);
                if part != BarPart::Bar {
                    return false;
                }
                match button {
                    MouseButton::Right => self.win.show_menu(at),
                    MouseButton::Left if clicks == 2 => self.win.toggle_maximized(),
                    MouseButton::Left => self.win.drag(),
                    _ => {}
                }
                true
            }
            Event::Up { at, button: MouseButton::Left, .. } => {
                let Some(held) = self.held.take() else { return false };
                if bar_part_at(&self.bar, at) == Some(held) {
                    match held {
                        BarPart::Minimize => self.win.minimize(),
                        BarPart::Maximize => self.win.toggle_maximized(),
                        BarPart::Close => self.got.push(Event::Close),
                        BarPart::Bar | BarPart::Inside => {}
                    }
                }
                false
            }
            _ => false,
        }
    }

    pub(crate) fn request(&mut self, request: &Request) {
        let done = self.win.apply([request.clone()]);
        self.check(done);
    }

    /// Carries out [`Request::Ask`]. False when nobody can be asked. Otherwise an [`Event::Answer`] follows.
    pub(crate) fn ask(&mut self, key: &str, question: &Question) -> bool {
        if let Question::Menu { items } = question {
            let menu = OpenMenu { key: key.into(), items: items.clone(), at: None };
            if let Some(before) = self.menu.replace(menu) {
                self.got.push(Event::Answer { key: before.key, answer: Answer::Cancelled });
            }
            return true;
        }
        // The next look at the compositor finds out too when it's gone
        let parent = self.win.name_for_others().inspect_err(|e| complain(&e.why)).unwrap_or_default();
        self.desk.ask_file(key, question, &parent)
    }

    /// Declares what the system can't show, after the app has declared its window.
    pub(crate) fn declare(&mut self, ui: &mut Ui) {
        let Some(menu) = &mut self.menu else { return };
        let at = *menu.at.get_or_insert_with(|| ui.pointer());
        if let Some(answer) = drawn_menu(ui, &menu.items, at) {
            self.got.push(Event::Answer { key: std::mem::take(&mut menu.key), answer });
            self.menu = None;
        }
    }

    pub(crate) fn refresh_rate(&self) -> u32 {
        60
    }

    pub(crate) fn is_maximized(&self) -> bool {
        self.win.maximized
    }

    /// The first frame has shown it already, and the compositor decides whether it comes to the front.
    pub(crate) fn show(&mut self, quiet: bool, _large: bool) {
        let token = std::mem::take(&mut self.token);
        if !quiet {
            self.win.activate(&token);
        }
    }

    /// It's hidden so that only a new frame brings it back, not the last one.
    pub(crate) fn is_away(&self) -> bool {
        self.win.is_away()
    }

    pub(crate) fn hide(&mut self) {
        self.win.hide();
    }

    /// Without a place, which nobody can know. The size is in points, and that of a maximized one is what it goes back to.
    pub(crate) fn placement(&self) -> Placement {
        let usual = self.win.usual;
        Placement { w: usual.x as i32, h: usual.y as i32, maximized: self.win.maximized, ..Placement::default() }
    }

    /// The title bar follows the desktop's theme.
    pub(crate) fn dark(&mut self, _dark: Option<bool>) {}

    /// It's always the one in the app's `.desktop` file.
    pub(crate) fn icon(&mut self, _icons: &[TrayIcon]) {}

    pub(crate) fn tray(&mut self, key: &str, tip: &str, items: &[&str], icon: &TrayIcon) {
        self.desk.tray(key, tip, items, bus::Icon { w: icon.w, h: icon.h, rgba: icon.rgba.clone() });
    }

    pub(crate) fn no_tray(&mut self) {
        self.desk.no_tray();
    }

    pub(crate) fn notify(&mut self, title: &str, text: &str) {
        self.desk.notify("", title, text, &[]);
    }

    pub(crate) fn reveal(&mut self, path: &str) {
        self.desk.reveal(path);
    }

    pub(crate) fn single(&mut self, name: &str) -> bool {
        self.desk.single(name)
    }

    pub(crate) fn bar(&mut self, areas: &[BarArea]) {
        self.bar = areas.to_vec();
    }

    pub(crate) fn waker(&self) -> HostWaker {
        self.win.waker()
    }

    pub(crate) fn minimize(&mut self) {
        self.win.minimize();
    }

    pub(crate) fn maximize(&mut self) {
        self.win.toggle_maximized();
    }

    pub(crate) fn resize(&mut self, w: f32, h: f32) {
        self.win.resize(vec2(w, h));
    }
}

/// Sleeps until something happens in one of them, or `secs` are over.
pub(crate) fn wait(hosts: &mut [&mut Host], secs: f64) {
    let end = now() + secs;
    let mut fds: Vec<PollFd> = Vec::new();
    let mut ends = Vec::with_capacity(hosts.len());
    loop {
        let mut due = end;
        let mut found = false;
        for host in &mut *hosts {
            found |= host.look();
            due = due.min(host.win.next_due()).min(host.desk.next_due());
        }
        let start = now();
        if found || start >= end {
            return;
        }
        // Those of the first window end where those of the second start
        fds.clear();
        ends.clear();
        let mut ready = true;
        for host in &mut *hosts {
            ready = ready && host.win.before_sleep(&mut fds);
            ends.push(fds.len());
        }
        // What comes from the desktop is read by the next look
        fds.extend(hosts.iter().filter_map(|host| host.desk.wait_entry()));
        if ready {
            wayland::sleep_on(&mut fds, due - start);
        }
        let mut from = 0;
        for (host, &to) in hosts.iter_mut().zip(&ends) {
            if to > from {
                let read = host.win.after_sleep(&fds[from..to]);
                host.check(read);
            }
            from = to;
        }
    }
}

pub(crate) fn fonts() -> Result<Rc<dyn Fonts>, String> {
    SystemFonts::open().map(|fonts| Rc::new(fonts) as Rc<dyn Fonts>).map_err(|e| e.to_string())
}

pub(crate) use wayland::give_reason as give_up;

/// For whoever wrote the app.
pub(crate) fn complain(text: &str) {
    wayland::complain(text);
}

pub(crate) fn relaunch(arguments: &[&str], elevated: bool) -> Relaunch {
    // A Wayland session doesn't let programs of other users in, root's too
    if !elevated && wayland::relaunch(arguments) { Relaunch::Started } else { Relaunch::Failed }
}

pub(crate) use bus::{start_at_login, starts_at_login};

/// What draws into one window, or into memory.
pub(crate) struct Screen(Gpu);

impl Screen {
    /// Without a window it draws into memory.
    pub(crate) fn open(host: Option<&Host>) -> Result<Self, CantOpen> {
        let options = Options::default();
        let gpu = match host {
            // SAFETY: both live as long as the window, which closes the renderer before itself
            Some(host) => unsafe { Gpu::wayland(host.win.display(), host.win.surface(), 1, 1, options) },
            None => Gpu::headless(1, 1, options),
        };
        let mut gpu = gpu.map_err(|e| CantOpen {
            why: format!("The graphics card can't be used: {} failed with {}.", e.what, e.code),
        })?;
        // Together 11 KB, so nobody has to know that they could be missing
        gpu.use_blur();
        gpu.use_images();
        Ok(Self(gpu))
    }

    /// Draws the scene and shows it.
    pub(crate) fn draw(&mut self, _host: Option<&Host>, scene: &Scene) -> Outlook {
        if scene.same {
            return Outlook::Same;
        }
        match self.0.render(scene) {
            Ok(drawn) if drawn.lost => Outlook::Lost,
            Ok(drawn) if drawn.hidden => Outlook::Later,
            Ok(_) => Outlook::Shown,
            Err(e) => {
                complain(&format!("A frame couldn't be drawn: {} failed with {}", e.what, e.code));
                Outlook::Failed
            }
        }
    }

    /// Whether a covered window still is. Here the compositor tells, see [`Host::is_covered`].
    pub(crate) fn is_covered(&mut self) -> bool {
        false
    }

    /// What was drawn into memory: width, height and RGBA.
    #[cfg(feature = "drive")]
    pub(crate) fn pixels(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        let rgba = self.0.read_back().ok()?;
        let (w, h) = self.0.size();
        Some((w, h, rgba))
    }

    /// Only the compositor knows when the next frame may begin, see [`Host::pace`].
    pub(crate) fn wait(&mut self, _host: &Host) {}

    /// Windows are resized without an overlay here.
    pub(crate) fn follow_drag(&mut self, _host: &mut Host, _now: bool) -> bool {
        false
    }

    /// The window has to be drawn again, whether or not something changed.
    pub(crate) fn is_blank(&self) -> bool {
        false
    }

    pub(crate) fn add_shader(&mut self, shader: &Shader) -> ShaderId {
        self.0.add_shader(shader.spirv)
    }
}
