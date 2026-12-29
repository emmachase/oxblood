//! Windows under the loop: Win32, DirectWrite and Direct3D 12.

use std::{cell::Cell, rc::Rc};

use oxblood_core::{Event, Fonts, Question, Request, Scene, Shader, ShaderId, Ui};
use oxblood_win::{
    d3d12::{DragPlace, Gpu, Options},
    dwrite::SystemFonts,
    win32::{self, Drag, DragPhase, Icon, Look, NotOpened, Show},
};

pub(crate) use win32::{Waker as HostWaker, is_elevated, seconds as now, start_at_login, starts_at_login};

use crate::{
    Backdrop, BarPart, CantOpen, Placement, Relaunch, TrayIcon, WindowOptions, bar::BarArea, drive, window::Outlook,
};

/// How long to wait for the screen to take another frame, in milliseconds.
const PATIENCE: u32 = 100;

/// A window of Windows', as the loop wants one.
pub(crate) struct Host(win32::Window);

impl Host {
    pub(crate) fn open(o: &WindowOptions) -> Result<Self, CantOpen> {
        let options = win32::Options {
            title: o.title.clone(),
            w: o.w,
            h: o.h,
            min_w: o.min_w,
            min_h: o.min_h,
            max_w: o.max_w,
            max_h: o.max_h,
            fixed: o.fixed,
            own_bar: o.own_bar,
            backdrop: match o.backdrop {
                Backdrop::None => win32::Backdrop::None,
                Backdrop::Mica => win32::Backdrop::Mica,
                Backdrop::Acrylic => win32::Backdrop::Acrylic,
            },
            placement: o.placement.map(|p| win32::Placement { x: p.x, y: p.y, w: p.w, h: p.h, maximized: p.maximized }),
            ..win32::Options::default()
        };
        win32::Window::open(options).map(Self).map_err(|e: NotOpened| CantOpen { why: e.to_string() })
    }

    /// The renderer waits, see [`Screen::wait`].
    pub(crate) fn is_ready(&self) -> bool {
        true
    }

    pub(crate) fn pace(&mut self) {}

    pub(crate) fn begin_frame(&mut self) {}

    pub(crate) fn skip_frame(&mut self) {}

    /// A frame of this size in pixels is on the screen.
    pub(crate) fn presented(&mut self, w: u32, h: u32) {
        self.0.presented(w, h);
    }

    /// The renderer knows, see [`Screen::is_covered`].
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
        if let Question::Menu { items } = question {
            self.0.ask_menu(key, &items.iter().map(String::as_str).collect::<Vec<_>>());
        } else {
            self.0.ask_file(key, question);
        }
        true
    }

    /// Windows shows everything itself.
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
        let win32::Placement { x, y, w, h, maximized } = self.0.placement();
        Placement { x, y, w, h, maximized }
    }

    pub(crate) fn dark(&mut self, dark: Option<bool>) {
        self.0.look(match dark {
            None => Look::System,
            Some(true) => Look::Dark,
            Some(false) => Look::Light,
        });
    }

    pub(crate) fn icon(&mut self, icons: &[TrayIcon]) {
        self.0.icon(&icons.iter().map(to_icon).collect::<Vec<_>>());
    }

    pub(crate) fn tray(&mut self, key: &str, tip: &str, items: &[&str], icon: &TrayIcon) {
        self.0.tray(key, tip, items, &to_icon(icon));
    }

    pub(crate) fn no_tray(&mut self) {
        self.0.no_tray();
    }

    pub(crate) fn notify(&mut self, title: &str, text: &str) {
        self.0.notify(title, text);
    }

    pub(crate) fn reveal(&mut self, path: &str) {
        self.0.reveal(path);
    }

    pub(crate) fn single(&mut self, name: &str) -> bool {
        self.0.single(name)
    }

    pub(crate) fn bar(&mut self, areas: &[BarArea]) {
        let to_area = |area: &BarArea| {
            let part = match area.part {
                BarPart::Bar => win32::Part::Bar,
                BarPart::Minimize => win32::Part::Minimize,
                BarPart::Maximize => win32::Part::Maximize,
                BarPart::Close => win32::Part::Close,
                BarPart::Inside => win32::Part::Inside,
            };
            win32::area(part, area.rect)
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

fn to_icon(icon: &TrayIcon) -> Icon {
    Icon { w: icon.w, h: icon.h, rgba: icon.rgba.clone() }
}

/// Sleeps until something happens in one of them, or `secs` are over.
pub(crate) fn wait(hosts: &mut [&mut Host], secs: f64) {
    // Rounded up, or it would wake just before it's time
    let ms = if secs > 4.0e6 { win32::FOREVER } else { (secs.max(0.0) * 1000.0).ceil() as u32 };
    win32::wait(&hosts.iter().map(|host| &host.0).collect::<Vec<_>>(), ms);
}

thread_local! {
    /// Gamma and contrast for the renderer, when the user has chosen some
    static CONTRAST: Cell<Option<(f32, f32)>> = const { Cell::new(None) };
}

pub(crate) fn fonts() -> Result<Rc<dyn Fonts>, String> {
    let fonts = SystemFonts::open().map_err(|e| format!("DirectWrite doesn't work: {e}."))?;
    CONTRAST.set(fonts.contrast());
    Ok(Rc::new(fonts))
}

/// Says why and ends the program.
pub(crate) fn give_up(title: &str, why: &str) -> ! {
    if drive::is_asked_for() {
        // A box would keep whoever drives the program waiting
        eprintln!("{title}: {why}");
        std::process::exit(1);
    }
    win32::give_reason(title, why)
}

/// For whoever wrote the app.
pub(crate) fn complain(text: &str) {
    win32::complain(text);
}

pub(crate) fn relaunch(arguments: &[&str], elevated: bool) -> Relaunch {
    match win32::relaunch(arguments, elevated) {
        win32::Launched::Started => Relaunch::Started,
        win32::Launched::Refused => Relaunch::Refused,
        win32::Launched::Failed => Relaunch::Failed,
    }
}

/// What draws into one window, or into memory.
pub(crate) struct Screen(Gpu);

impl Screen {
    /// Without a window it draws into memory.
    pub(crate) fn open(host: Option<&Host>) -> Result<Self, CantOpen> {
        let options = Options::default();
        let gpu = match host {
            Some(host) => Gpu::window(host.0.handle(), 1, 1, options),
            None => Gpu::headless(1, 1, options),
        };
        let mut gpu = gpu.map_err(|e| CantOpen { why: format!("The graphics card can't be used: {e}.") })?;
        // Together 11 KB, so nobody has to know that they could be missing
        gpu.use_blur();
        gpu.use_images();
        if let Some((gamma, contrast)) = CONTRAST.get() {
            gpu.set_text(gamma, contrast);
        }
        Ok(Self(gpu))
    }

    /// Draws the scene and shows it.
    pub(crate) fn draw(&mut self, _host: Option<&Host>, scene: &Scene) -> Outlook {
        if scene.same {
            return Outlook::Same;
        }
        match self.0.render(scene) {
            Ok(drawn) if drawn.lost => Outlook::Lost,
            Ok(drawn) if drawn.hidden => Outlook::Covered,
            Ok(_) => Outlook::Shown,
            Err(e) => {
                complain(&format!("A frame couldn't be drawn: {e}"));
                Outlook::Failed
            }
        }
    }

    /// Whether a covered window still is.
    pub(crate) fn is_covered(&mut self) -> bool {
        self.0.is_hidden()
    }

    /// What was drawn into memory: width, height and RGBA.
    #[cfg(feature = "drive")]
    pub(crate) fn pixels(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        let rgba = self.0.read_back().ok()?;
        let (w, h) = self.0.size();
        Some((w, h, rgba))
    }

    /// Sleeps until the next frame may begin, once for each frame that was shown.
    pub(crate) fn wait(&mut self, _host: &Host) {
        self.0.wait_for_frame(PATIENCE);
    }

    /// Does the renderer's part of resizing by hand. True while the user has let go but the window isn't back yet, which is
    /// once a frame has its size, or at once if `now`.
    pub(crate) fn follow_drag(&mut self, host: &mut Host, now: bool) -> bool {
        let (gpu, window) = (&mut self.0, &host.0);
        let drag = window.drag();
        let place = drag_place(&drag);
        match drag.phase {
            DragPhase::Near => gpu.expect_drag(place),
            DragPhase::Asked => {
                let ready = gpu.prepare_drag(place, window.title_bar());
                window.answer_drag(ready && window.take_drag() && gpu.show_drag());
            }
            DragPhase::On if gpu.is_dragged() => gpu.place_drag(place),
            // The renderer lost it
            DragPhase::On => window.end_drag(),
            DragPhase::Over => {
                let waits = gpu.is_dragged() && !now && !gpu.has_size(place.inside);
                gpu.place_drag(place);
                if waits {
                    return true;
                }
                gpu.end_drag();
                window.end_drag();
            }
            DragPhase::Taken => {}
            DragPhase::None => {
                gpu.forget_drag();
                if drag.warm {
                    gpu.warm_drag(drag.dpi, drag.dark);
                }
            }
            DragPhase::Refused => gpu.forget_drag(),
        }
        false
    }

    /// The window has to be drawn again, whether or not something changed.
    pub(crate) fn is_blank(&self) -> bool {
        self.0.is_blank()
    }

    pub(crate) fn add_shader(&mut self, shader: &Shader) -> ShaderId {
        self.0.add_shader(shader.dxil)
    }
}

fn drag_place(drag: &Drag) -> DragPlace {
    DragPlace {
        overlay: drag.overlay,
        desktop: drag.desktop,
        inside: drag.inside,
        insets: drag.insets,
        dpi: drag.dpi,
        dark: drag.dark,
        from_right: drag.from_right,
        from_bottom: drag.from_bottom,
    }
}
