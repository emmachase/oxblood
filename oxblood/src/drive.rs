//! What happens next in a window without a screen. In tests that's what they sent. Started with `--drive` it's whoever
//! uses the program through its input and output, see the crate `oxblood-drive`.

use oxblood_core::{Event, Ui};

use crate::platform::Screen;

/// What happens before the next frame.
#[derive(Default)]
pub(crate) struct Turn {
    pub(crate) events: Vec<Event>,
    pub(crate) secs: f64,
    pub(crate) stop: bool,
}

#[derive(Default)]
pub(crate) struct Driver {
    /// Started with `--drive`
    #[cfg(feature = "drive")]
    drive: Option<oxblood_drive::Drive>,
    /// How far a test moved the time
    pub(crate) secs: f64,
}

pub(crate) fn is_asked_for() -> bool {
    std::env::args_os().skip(1).any(|word| word == "--drive")
}

impl Driver {
    #[cfg(feature = "drive")]
    pub(crate) fn start(&mut self) {
        self.drive = Some(oxblood_drive::Drive::new());
    }

    #[cfg(not(feature = "drive"))]
    pub(crate) fn start(&mut self) {
        let why = "This program was built without the driver. Build it with the feature `drive` of oxblood.";
        crate::platform::give_up("Can't be driven", why);
    }

    /// Somebody else sees and presses.
    pub(crate) fn is_on(&self) -> bool {
        #[cfg(feature = "drive")]
        return self.drive.is_some();
        #[cfg(not(feature = "drive"))]
        return false;
    }

    /// `ui` is painted: its nodes, scene and requests are those of the frame that just ended.
    pub(crate) fn next(&mut self, screen: &mut Option<Screen>, ui: &mut Ui) -> Turn {
        #[cfg(feature = "drive")]
        if let Some(drive) = &mut self.drive {
            return driven::next(drive, screen, ui);
        }
        let _ = screen;
        // Whoever tests it has seen the scene
        ui.sent();
        Turn { secs: std::mem::take(&mut self.secs), ..Turn::default() }
    }
}

#[cfg(feature = "drive")]
mod driven {
    use std::io::{self, BufRead, Write};

    use oxblood_core::Ui;
    use oxblood_drive::{Drive, Turn as Wish};

    use super::Turn;
    use crate::{
        platform::Screen,
        window::{Outlook, open_screen},
    };

    pub(super) fn next(drive: &mut Drive, screen: &mut Option<Screen>, ui: &mut Ui) -> Turn {
        let stop = Turn { stop: true, ..Turn::default() };
        loop {
            match drive.turn(ui) {
                Wish::Listen => {
                    let Some(line) = next_line() else { return stop };
                    drive.hear(&line);
                }
                Wish::Frame { events, secs, real } => {
                    if real {
                        std::thread::sleep(std::time::Duration::from_secs_f64(secs));
                    }
                    return Turn { events, secs, stop: false };
                }
                Wish::Look => match look(screen, ui) {
                    Some((w, h, rgba)) => drive.see(w as usize, h as usize, rgba),
                    None => drive.blind("the renderer doesn't work here"),
                },
                Wish::Say(line) => {
                    let mut out = io::stdout().lock();
                    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
                        return stop;
                    }
                }
                Wish::Quit => return stop,
            }
        }
    }

    /// Draws the scene as it is into memory. Nothing when that fails.
    fn look(screen: &mut Option<Screen>, ui: &mut Ui) -> Option<(u32, u32, Vec<u8>)> {
        if screen.is_none() {
            *screen = open_screen(None).ok();
        }
        let screen = screen.as_mut()?;
        if screen.draw(None, &ui.scene) == Outlook::Shown {
            ui.sent();
        }
        screen.pixels()
    }

    fn next_line() -> Option<String> {
        let mut line = Vec::new();
        io::stdin().lock().read_until(b'\n', &mut line).ok()?;
        if line.pop()? != b'\n' {
            return None;
        }
        Some(String::from_utf8_lossy(&line).into_owned())
    }
}
