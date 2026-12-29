//! The window among others: where it is, hiding it, the icon next to the clock and what else the system offers an app.

use oxblood_core::Event;

use crate::{Window, drive, platform};

/// Where a window is, in pixels of the desktop, for the app to keep until next time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub maximized: bool,
}

/// What a window opens at. One that was driven has no place and says 0 x 0, and what an app kept may be broken.
pub(crate) fn usable(placement: Option<Placement>) -> Option<Placement> {
    placement.filter(|p| p.w > 0 && p.h > 0)
}

/// Straight RGBA with 4 bytes for each pixel. Next to the clock it's 16 by 16 at 100%.
#[derive(Clone, Debug, Default)]
pub struct TrayIcon {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Window {
    /// All 0 without a window, as when it's driven, which [`open`](crate::open) takes for none.
    pub fn placement(&self) -> Placement {
        self.host.as_ref().map(platform::Host::placement).unwrap_or_default()
    }

    /// Takes the window off the screen and the taskbar while the app goes on: [`Window::frame`] still returns for wakers,
    /// answers and [`Ui::wake_at`](crate::Ui::wake_at). To make closing do this:
    /// `if win.closing { win.keep_open(); win.hide() }`.
    pub fn hide(&mut self) {
        self.showing = false;
        // There a frame would bring it back, and the word that it's hidden only comes with the next turn
        if cfg!(target_os = "linux") {
            self.there = false;
        }
        match &mut self.host {
            Some(host) => host.hide(),
            None => self.queue.push(Event::Visible(false)),
        }
    }

    /// Shows it once the next frame is drawn, and brings it to the front.
    pub fn show(&mut self) {
        if self.host.is_some() {
            self.showing = true;
        } else {
            self.queue.push(Event::Visible(true));
        }
    }

    /// For a setting with "Like the system", "Dark" and "Light": makes the title bar and [`Ui::dark`](crate::Ui::dark) what
    /// the user chose, and [`Ui::theme`](crate::Ui::theme) oxblood's own for it, from the next frame on. `None` follows the
    /// system, now and when it changes.
    pub fn set_dark(&mut self, dark: Option<bool>) {
        if self.options.dark == dark {
            return;
        }
        self.options.dark = dark;
        if let Some(host) = &mut self.host {
            host.dark(dark);
        }
        self.queue.push(Event::Dark(dark.unwrap_or(self.system_dark)));
    }

    /// Gives the window an icon of its own, the same picture in one or more sizes, best 16, 32 and 48 pixels. Before the
    /// first frame nobody sees another. Without this it's the program's. On Linux it's always the one in the app's
    /// `.desktop` file.
    pub fn set_icon(&mut self, icons: &[TrayIcon]) {
        if let Some(host) = &mut self.host {
            host.icon(icons);
        }
    }

    /// Puts an icon next to the clock, or changes it. The items of its menu are answered like those of
    /// [`Question::Menu`](crate::Question::Menu): `if let Some(Answer::Item(n)) = ui.answer("tray")`. A click counts as
    /// the first one, so that should be opening the window.
    pub fn tray(&mut self, key: &str, tip: &str, items: &[&str], icon: &TrayIcon) {
        if let Some(host) = &mut self.host {
            host.tray(key, tip, items, icon);
        }
    }

    pub fn no_tray(&mut self) {
        if let Some(host) = &mut self.host {
            host.no_tray();
        }
    }

    /// A message in the corner of the screen.
    pub fn notify(&mut self, title: &str, text: &str) {
        if let Some(host) = &mut self.host {
            host.notify(title, text);
        }
    }

    /// Shows a file in the system's file manager.
    pub fn reveal(&mut self, path: &str) {
        if let Some(host) = &mut self.host {
            host.reveal(path);
        }
    }

    /// Whether this is the only running program with this name. If it isn't, the other one gets the folder this one was
    /// started in and its arguments, as the [`Answer::Paths`](crate::Answer::Paths) to `name`, and this one should end:
    /// `if !win.single("my-app") { return }` before the first frame, so nobody sees a second window.
    pub fn single(&mut self, name: &str) -> bool {
        self.host.as_mut().is_none_or(|host| host.single(name))
    }
}

/// Starts this program with `arguments` when the user signs in, or no longer. The user sees `name` in the system's list.
/// False when the system refused, and always in a driven app.
pub fn start_at_login(name: &str, on: bool, arguments: &str) -> bool {
    !drive::is_asked_for() && platform::start_at_login(name, on, arguments)
}

pub fn starts_at_login(name: &str) -> bool {
    platform::starts_at_login(name)
}
