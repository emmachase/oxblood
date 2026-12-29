//! Around the window: menus of the system's, the tray icon, notifications, a single instance, Explorer and starting at
//! login.

use std::env;
use std::ffi::c_void;
use std::mem;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::ptr;
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use oxblood_core::Answer;

use super::exchange::HANDED;
use super::process::arguments;
use super::relaunch::is_leaving;
use super::shared::Command;
use super::sys::*;
use super::thread::{Pane, class_name};
use super::translate::wide;
use super::{Icon, Window};

/// Key and items behind each other, each with a 0. The last 0 is added when it's sent.
fn joined<'a>(key: &str, items: impl IntoIterator<Item = &'a str>) -> String {
    let mut out = key.to_owned();
    for item in items {
        out.push('\0');
        out.push_str(item);
    }
    out
}

/// An icon that's ours to destroy.
#[derive(Debug)]
pub(super) struct OwnIcon(HIcon);

impl OwnIcon {
    /// `None` when the pixels don't fit the size.
    pub fn new(icon: &Icon) -> Option<Self> {
        let (w, h) = (icon.w as usize, icon.h as usize);
        if w == 0 || h == 0 || icon.rgba.len() != w * h * 4 {
            return None;
        }
        let mut bgra = icon.rgba.clone();
        for pixel in bgra.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        // Rows of the mask are whole 16 bits. The alpha decides, so it stays empty.
        let mask = vec![0u8; w.div_ceil(16) * 2 * h];
        // SAFETY: both have all of the rows that this size needs, at 1 and 32 bits a pixel
        let made = unsafe { CreateIcon(Module::NONE, w as i32, h as i32, 1, 32, mask.as_ptr(), bgra.as_ptr()) };
        Self::from_raw(made)
    }

    pub fn from_raw(icon: HIcon) -> Option<Self> {
        (icon != HIcon::NONE).then_some(Self(icon))
    }

    /// Gives it away.
    pub fn into_raw(self) -> HIcon {
        mem::ManuallyDrop::new(self).0
    }
}

impl Drop for OwnIcon {
    fn drop(&mut self) {
        DestroyIcon(self.0);
    }
}

/// What the window's thread keeps about the tray icon.
pub(super) struct Tray {
    pub key: String,
    pub tip: Vec<u16>,
    /// Those of its menu, each with a 0
    pub items: Vec<Vec<u16>>,
    pub icon: Option<OwnIcon>,
}

/// What happened to the tray icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TrayNews {
    /// The number of a message
    Mouse(u32),
    /// The taskbar is a new one, without the icon
    Again,
    /// The window goes
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum TrayStep {
    Add,
    Change,
    Remove,
}

struct Note {
    title: Vec<u16>,
    body: Vec<u16>,
}

struct PopupMenu(Menu);

impl Drop for PopupMenu {
    fn drop(&mut self) {
        DestroyMenu(self.0);
    }
}

fn wide_all(items: &[impl AsRef<str>]) -> Vec<Vec<u16>> {
    items.iter().map(|item| wide(item.as_ref())).collect()
}

/// As much of a text as fits with its 0.
fn copy_text(from: &[u16], to: &mut [u16]) {
    let len = from.iter().position(|unit| *unit == 0).unwrap_or(from.len()).min(to.len() - 1);
    to[..len].copy_from_slice(&from[..len]);
    to[len] = 0;
}

impl Window {
    /// A menu at the pointer. Empty items are lines, a `&` before a letter makes it the key for the item.
    /// The answer is an [`Answer::Item`] or [`Answer::Cancelled`].
    pub fn ask_menu(&self, key: &str, items: &[impl AsRef<str>]) {
        let key = key.to_owned();
        let items = wide_all(items);
        self.call(move |pane| pane.show_menu(&key, &items));
    }

    /// Puts an icon next to the clock, or changes it. `items` are its menu, as in [`Window::ask_menu`]. A click counts as
    /// the first of them, so that should be what people want most, like opening the window. Without a picture it's a
    /// plain one.
    pub fn tray(&self, key: &str, tip: &str, items: &[impl AsRef<str>], icon: &Icon) {
        let tray = Tray { key: key.into(), tip: wide(tip), items: wide_all(items), icon: OwnIcon::new(icon) };
        self.call(move |pane| pane.set_tray(Some(tray)));
    }

    /// Takes the icon away. That also happens when the window closes.
    pub fn no_tray(&self) {
        self.call(|pane| pane.set_tray(None));
    }

    /// A message in the corner of the screen. It comes from the tray icon, and brings a plain one when there's none.
    pub fn notify(&self, title: &str, body: &str) {
        let note = Note { title: wide(title), body: wide(body) };
        self.call(move |pane| {
            if !pane.has_tray.replace(true) {
                pane.change_tray(TrayStep::Add, None);
            }
            pane.change_tray(TrayStep::Change, Some(&note));
        });
    }

    /// Opens Explorer with this file selected.
    pub fn reveal(&self, path: &str) {
        // No path has a quote in it, and one could end the argument
        if path.contains('"') {
            return;
        }
        let argument = wide(&format!("/select,\"{}\"", path.replace('/', "\\")));
        self.call(move |pane| {
            const EXPLORER: [u16; 13] = ascii(b"explorer.exe\0");
            // SAFETY: both texts end in a 0, and null stands for the usual
            unsafe {
                let file = EXPLORER.as_ptr();
                ShellExecuteW(pane.window(), ptr::null(), file, argument.as_ptr(), ptr::null(), 1)
            };
        });
    }

    /// Runs a function on the window's thread.
    pub(super) fn call(&self, call: impl FnOnce(&Pane) + Send + 'static) {
        self.shared.command(Command::Call(Box::new(call)));
    }

    /// Makes this the only instance of the program with this name, and says whether it is. If there's one already, it
    /// gets this one's folder and arguments as the [`Answer::Paths`] to `name`. Call it before the first frame, so a
    /// second window is never seen. One that called [`relaunch`](super::relaunch) gets nothing, this one waits up to 10
    /// seconds for it to end. Windows doesn't let this reach one with the rights of an administrator from one without, so
    /// then there are two.
    pub fn single(&self, name: &str) -> bool {
        const ERROR_ALREADY_EXISTS: u32 = 183;
        let mark = mark_of(name);
        let (mut tries, mut most) = (0, 60);
        loop {
            // SAFETY: the name ends in a 0
            let mutex = unsafe { CreateMutexW(ptr::null(), 0, mark.as_ptr()) };
            if GetLastError() != ERROR_ALREADY_EXISTS {
                // It's held until the program ends
                // SAFETY: the name ends in a 0
                unsafe { SetPropW(self.handle(), mark.as_ptr(), 1) };
                return true;
            }
            if !mutex.is_null() {
                // SAFETY: it was just made, and nobody else has it
                drop(unsafe { OwnedHandle::from_raw_handle(mutex) });
            }
            // The other may just be opening its window, or ending because it started this one, see `relaunch`
            if let Some(other) = marked_window(&mark) {
                if !is_leaving(other) {
                    return !hand_over(other, name);
                }
                most = 200;
            }
            tries += 1;
            // It's there but has no window, or doesn't end: better two than none
            if tries > most {
                return true;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

/// The name of the mutex and of the mark on the window for [`Window::single`].
pub(super) fn mark_of(name: &str) -> Vec<u16> {
    wide(&format!("oxblood:{name}"))
}

/// The next of our windows, of any program, after this one.
pub(super) fn next_window(after: Hwnd) -> Option<Hwnd> {
    // SAFETY: the name ends in a 0, and null stands for any title
    let next = unsafe { FindWindowExW(Hwnd::NONE, after, class_name(), ptr::null()) };
    (!next.is_none()).then_some(next)
}

fn marked_window(mark: &[u16]) -> Option<Hwnd> {
    let mut at = Hwnd::NONE;
    loop {
        at = next_window(at)?;
        // SAFETY: the name ends in a 0
        if unsafe { GetPropW(at, mark.as_ptr()) } == 1 {
            return Some(at);
        }
    }
}

fn hand_over(to: Hwnd, name: &str) -> bool {
    let folder = env::current_dir().unwrap_or_default();
    let folder = folder.to_string_lossy();
    let arguments = arguments();
    let all = std::iter::once(&*folder).chain(arguments.iter().map(String::as_str));
    let text = wide(&joined(name, all));
    let mut process = 0;
    GetWindowThreadProcessId(to, &mut process);
    // It may come to the front, since the user just started it
    AllowSetForegroundWindow(process);
    send_text(to, HANDED, &text)
}

/// Sends a text to a window of another program. True when that took it.
fn send_text(to: Hwnd, kind: usize, text: &[u16]) -> bool {
    let data = CopyData { kind, bytes: size_of_val(text) as u32, at: text.as_ptr().cast() };
    let mut out = 0;
    // SAFETY: Windows copies that many bytes over before this comes back. SMTO_ABORTIFHUNG and 3 seconds
    let sent = unsafe { SendMessageTimeoutW(to, WM_COPYDATA, 0, &raw const data as isize, 2, 3000, &mut out) };
    sent != 0 && out == 1
}

impl Pane {
    fn show_menu(&self, key: &str, items: &[Vec<u16>]) {
        let menu = PopupMenu(CreatePopupMenu());
        for (i, item) in items.iter().enumerate() {
            let line = item[0] == 0;
            // MF_SEPARATOR
            let (flags, text) = if line { (0x800, ptr::null()) } else { (0, item.as_ptr()) };
            // SAFETY: the text ends in a 0, and a line needs none
            unsafe { AppendMenuW(menu.0, flags, i + 1, text) };
        }
        let mut p = Point32::default();
        GetCursorPos(&mut p);
        // TPM_RETURNCMD, TPM_NONOTIFY and TPM_RIGHTBUTTON
        // SAFETY: null stands for no area to avoid
        let chosen = unsafe { TrackPopupMenuEx(menu.0, 0x182, p.x, p.y, self.window(), ptr::null()) };
        drop(menu);
        let answer = if chosen > 0 { Answer::Item(chosen as u32 - 1) } else { Answer::Cancelled };
        self.shared.answer(key.into(), answer);
    }

    fn set_tray(&self, tray: Option<Tray>) {
        const TASKBAR_CREATED: [u16; 15] = ascii(b"TaskbarCreated\0");
        // SAFETY: the name ends in a 0
        self.taskbar_made.set(unsafe { RegisterWindowMessageW(TASKBAR_CREATED.as_ptr()) });
        self.has_tray.set(true);
        let there = tray.is_some();
        // Its icon has to stay until the taskbar has another
        let old = self.tray.replace(tray.map(Rc::new));
        // Taking it away is also for the plain one that came with a notification
        let step = match (there, &old) {
            (false, _) => TrayStep::Remove,
            (true, None) => TrayStep::Add,
            (true, Some(_)) => TrayStep::Change,
        };
        self.change_tray(step, None);
    }

    fn change_tray(&self, step: TrayStep, note: Option<&Note>) {
        let tray = self.tray.borrow().clone();
        let icon = tray.as_ref().and_then(|tray| tray.icon.as_ref());
        let mut data = NotifyIcon {
            size: size_of::<NotifyIcon>() as u32,
            window: self.window(),
            id: 1,
            // Message, icon and tip, and the notification
            flags: if note.is_some() { 0x17 } else { 7 },
            message: WM_TRAY,
            // IDI_APPLICATION
            icon: icon.map_or_else(|| icon_in(Module::NONE, 32512), |icon| icon.0),
            tip: [0; 128],
            state: 0,
            state_mask: 0,
            body: [0; 256],
            version: 0,
            title: [0; 64],
            body_flags: 0,
            guid: [0; 4],
            body_icon: HIcon::NONE,
        };
        if let Some(tray) = &tray {
            copy_text(&tray.tip, &mut data.tip);
        }
        if let Some(note) = note {
            copy_text(&note.body, &mut data.body);
            copy_text(&note.title, &mut data.title);
        }
        if Shell_NotifyIconW(step as u32, &data) == 0 {
            // A notification may have brought an icon already, or its icon may be gone
            let other = match step {
                TrayStep::Add => TrayStep::Change,
                TrayStep::Change => TrayStep::Add,
                TrayStep::Remove => return,
            };
            Shell_NotifyIconW(other as u32, &data);
        }
    }

    pub fn on_tray(&self, news: TrayNews) {
        if !self.has_tray.get() {
            return;
        }
        let Some(tray) = self.tray.borrow().clone() else {
            // A notification alone
            if news == TrayNews::Gone {
                self.change_tray(TrayStep::Remove, None);
            }
            return;
        };
        match news {
            TrayNews::Again => self.change_tray(TrayStep::Add, None),
            TrayNews::Gone => self.set_tray(None),
            TrayNews::Mouse(WM_LBUTTONUP) => {
                if !tray.items.is_empty() {
                    self.shared.answer(tray.key.clone(), Answer::Item(0));
                }
            }
            // Without being in front the menu wouldn't close by a click elsewhere. It runs a loop in which the app can
            // change the icon and its texts, but `tray` stays.
            TrayNews::Mouse(WM_RBUTTONUP) => {
                SetForegroundWindow(self.window());
                self.show_menu(&tray.key, &tray.items);
            }
            TrayNews::Mouse(_) => {}
        }
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// Starts this program with `arguments` when the user signs in, or no longer. `name` is what the user sees in the list of
/// such programs.
pub fn start_at_login(name: &str, on: bool, arguments: &str) -> bool {
    set_login(RUN_KEY, name, on, arguments)
}

pub fn starts_at_login(name: &str) -> bool {
    has_login(RUN_KEY, name)
}

fn set_login(key: &str, name: &str, on: bool, arguments: &str) -> bool {
    const ERROR_FILE_NOT_FOUND: i32 = 2;
    let (key, name) = (wide(key), wide(name));
    if !on {
        // SAFETY: both names end in a 0
        let code = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        // It wasn't there
        return code == 0 || code == ERROR_FILE_NOT_FOUND;
    }
    let Ok(file) = env::current_exe() else { return false };
    let line = format!("\"{}\" {arguments}", file.display());
    let data = wide(line.trim());
    let bytes = size_of_val(&data[..]) as u32;
    // REG_SZ
    // SAFETY: both names end in a 0, and the data has this many bytes
    unsafe {
        let data = data.as_ptr().cast::<c_void>();
        RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), 1, data, bytes) == 0
    }
}

fn has_login(key: &str, name: &str) -> bool {
    let (key, name) = (wide(key), wide(name));
    let (kind, out, size) = (ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
    // RRF_RT_REG_SZ
    // SAFETY: both names end in a 0, and null stands for what we don't want to know
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), 2, kind, out, size) == 0 }
}

#[cfg(test)]
mod tests;
