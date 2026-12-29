//! macOS under the loop: AppKit, Core Text and Metal.

use std::rc::Rc;

use oxblood_core::{Event, Fonts, Question, Request, Scene, Shader, ShaderId, Ui};
use oxblood_mac::{
    cocoa::{self, Look, Show},
    coretext::SystemFonts,
    metal::{Gpu, Options},
};

pub(crate) use cocoa::{Waker as HostWaker, seconds as now};

use crate::{BarPart, CantOpen, Placement, Relaunch, TrayIcon, WindowOptions, bar::BarArea, drive, window::Outlook};

/// How long to wait for the display to refresh, in seconds.
const PATIENCE: f64 = 0.1;

/// A window of macOS', as the loop wants one.
pub(crate) struct Host(cocoa::Window);

impl Host {
    pub(crate) fn open(o: &WindowOptions) -> Result<Self, CantOpen> {
        let options = cocoa::Options {
            title: o.title.clone(),
            w: o.w,
            h: o.h,
            min_w: o.min_w,
            min_h: o.min_h,
            max_w: o.max_w,
            max_h: o.max_h,
            fixed: o.fixed,
            own_bar: o.own_bar,
            see_through: o.sees_through(),
            placement: o.placement.map(|p| cocoa::Placement { x: p.x, y: p.y, w: p.w, h: p.h, maximized: p.maximized }),
        };
        cocoa::Window::open(options).map(Self).map_err(|e| CantOpen { why: e.to_string() })
    }

    /// The renderer waits, see [`Screen::wait`].
    pub(crate) fn is_ready(&self) -> bool {
        true
    }

    pub(crate) fn pace(&mut self) {}

    pub(crate) fn begin_frame(&mut self) {}

    pub(crate) fn skip_frame(&mut self) {}

    /// A frame of this size in pixels is on the screen.
    pub(crate) fn presented(&mut self, _w: u32, _h: u32) {
        self.0.presented();
    }

    /// The renderer says it with each frame, see [`Outlook::Covered`].
    pub(crate) fn is_covered(&mut self) -> bool {
        false
    }

    pub(crate) fn is_gone(&self) -> bool {
        false
    }

    pub(crate) fn events(&mut self) -> Vec<Event> {
        self.0.events()
    }

    pub(crate) fn request(&mut self, request: &Request) {
        match request {
            Request::Copy(text) => self.0.to_clipboard(text),
            Request::Paste => self.0.ask_clipboard(),
            Request::Cursor(cursor) => self.0.cursor(*cursor),
            Request::Ime(caret) => self.0.ime(*caret),
            Request::OpenUrl(url) => self.0.open_url(url),
            Request::Title(text) => self.0.title(text),
            // Goes to `ask`
            Request::Ask { .. } => {}
        }
    }

    /// Carries out [`Request::Ask`]. An [`Event::Answer`] follows.
    pub(crate) fn ask(&mut self, key: &str, question: &Question) -> bool {
        self.0.ask(key, question);
        true
    }

    /// macOS shows everything itself.
    pub(crate) fn declare(&mut self, _ui: &mut Ui) {}

    pub(crate) fn refresh_rate(&self) -> u32 {
        self.0.refresh_rate()
    }

    pub(crate) fn is_maximized(&self) -> bool {
        self.0.is_maximized()
    }

    pub(crate) fn show(&mut self, quiet: bool, large: bool) {
        self.0.show(if large {
            Show::Maximized
        } else if quiet {
            Show::Quiet
        } else {
            Show::Usual
        });
    }

    pub(crate) fn is_away(&self) -> bool {
        false
    }

    pub(crate) fn hide(&mut self) {
        self.0.hide();
    }

    pub(crate) fn placement(&self) -> Placement {
        let cocoa::Placement { x, y, w, h, maximized } = self.0.placement();
        Placement { x, y, w, h, maximized }
    }

    pub(crate) fn dark(&mut self, dark: Option<bool>) {
        self.0.look(match dark {
            None => Look::System,
            Some(true) => Look::Dark,
            Some(false) => Look::Light,
        });
    }

    // macOS has an app's icon in its bundle. The menu bar, notifications and handing over to a running one aren't there yet.

    pub(crate) fn icon(&mut self, _icons: &[TrayIcon]) {}

    pub(crate) fn tray(&mut self, _key: &str, _tip: &str, _items: &[&str], _icon: &TrayIcon) {}

    pub(crate) fn no_tray(&mut self) {}

    pub(crate) fn notify(&mut self, _title: &str, _text: &str) {}

    pub(crate) fn single(&mut self, _name: &str) -> bool {
        true
    }

    pub(crate) fn reveal(&mut self, path: &str) {
        self.0.reveal(path);
    }

    pub(crate) fn bar(&mut self, areas: &[BarArea]) {
        let to_area = |area: &BarArea| {
            let part = match area.part {
                BarPart::Bar => cocoa::Part::Bar,
                BarPart::Minimize => cocoa::Part::Minimize,
                BarPart::Maximize => cocoa::Part::Maximize,
                BarPart::Close => cocoa::Part::Close,
                BarPart::Inside => cocoa::Part::Inside,
            };
            cocoa::Area { part, rect: area.rect }
        };
        self.0.areas(&areas.iter().map(to_area).collect::<Vec<_>>());
    }

    pub(crate) fn waker(&self) -> HostWaker {
        self.0.waker()
    }

    pub(crate) fn minimize(&mut self) {
        self.0.minimize();
    }

    pub(crate) fn maximize(&mut self) {
        self.0.maximize();
    }

    pub(crate) fn resize(&mut self, w: f32, h: f32) {
        self.0.resize(w, h);
    }
}

/// Sleeps until something happens in one of them, or `secs` are over.
pub(crate) fn wait(hosts: &mut [&mut Host], secs: f64) {
    cocoa::wait(hosts.iter().map(|host| &host.0), secs);
}

pub(crate) fn fonts() -> Result<Rc<dyn Fonts>, String> {
    Ok(Rc::new(SystemFonts::new()))
}

/// Says why and ends the program.
pub(crate) fn give_up(title: &str, why: &str) -> ! {
    // A box would keep whoever drives the program waiting
    cocoa::give_reason(title, why, !drive::is_asked_for())
}

/// For whoever wrote the app.
pub(crate) fn complain(text: &str) {
    cocoa::complain(text);
}

pub(crate) fn relaunch(_arguments: &[&str], _elevated: bool) -> Relaunch {
    Relaunch::Failed
}

pub(crate) fn is_elevated() -> bool {
    false
}

pub(crate) fn start_at_login(_name: &str, _on: bool, _arguments: &str) -> bool {
    false
}

pub(crate) fn starts_at_login(_name: &str) -> bool {
    false
}

/// What draws into one window, or into memory.
pub(crate) struct Screen(Gpu);

impl Screen {
    /// Without a window it draws into memory.
    pub(crate) fn open(host: Option<&Host>) -> Result<Self, CantOpen> {
        let options = Options::default();
        let gpu = match host {
            // SAFETY: it's a CAMetalLayer, and the renderer keeps it
            Some(host) => unsafe { Gpu::window(host.0.layer(), 1, 1, options) },
            None => Gpu::headless(1, 1, options),
        };
        let mut gpu = gpu.map_err(|e| CantOpen { why: format!("The graphics card can't be used: {e}.") })?;
        gpu.use_blur();
        gpu.use_images();
        // Core Text gives plain coverage, and macOS has no setting for contrast
        gpu.set_text(1.0, 0.0);
        Ok(Self(gpu))
    }

    /// Draws the scene and shows it.
    pub(crate) fn draw(&mut self, host: Option<&Host>, scene: &Scene) -> Outlook {
        if scene.same {
            return Outlook::Same;
        }
        if let Some(Host(window)) = host {
            self.0.hidden = window.is_hidden();
            self.0.with_window = window.is_resizing();
        }
        match self.0.render(scene) {
            Ok(drawn) if drawn.lost => Outlook::Lost,
            Ok(drawn) if drawn.missed => Outlook::Later,
            Ok(drawn) if drawn.hidden => Outlook::Covered,
            Ok(_) => Outlook::Shown,
            Err(e) => {
                complain(&format!("A frame couldn't be drawn: {e}"));
                Outlook::Failed
            }
        }
    }

    /// Whether a covered window still is. The next frame finds out.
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

    /// Sleeps until the display refreshes. Before macOS 14 only the renderer knows when there's room for another frame.
    pub(crate) fn wait(&mut self, host: &Host) {
        if !host.0.wait_for_refresh(PATIENCE) {
            self.0.wait_for_frame();
        }
    }

    /// Windows are resized without an overlay here.
    pub(crate) fn follow_drag(&mut self, _host: &mut Host, _now: bool) -> bool {
        false
    }

    /// The window has to be drawn again, whether or not something changed.
    pub(crate) fn is_blank(&self) -> bool {
        false
    }

    pub(crate) fn add_shader(&mut self, shader: &Shader) -> ShaderId {
        self.0.add_shader(shader.metal)
    }
}
