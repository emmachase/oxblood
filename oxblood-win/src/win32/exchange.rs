//! What goes through other parts of Windows on the window's thread: commands, input methods, the clipboard and dropped
//! files.

use std::ffi::c_void;
use std::ptr;
use std::thread;
use std::time::Duration;

use oxblood_core::{Event, Rect};

use super::shared::{Command, Said};
use super::sys::*;
use super::thread::{Pane, calm_way, show_cursor};
use super::translate::{caret_bytes, fit_into, from_clipboard, handed_event, narrow, pixels};
use super::{Placement, Show};

/// Marks a `WM_COPYDATA` as one of ours: "ox1!"
pub(super) const HANDED: usize = 0x2131_786f;

// What `ImmGetCompositionStringW` can tell
const GCS_COMPSTR: u32 = 8;
const GCS_CURSORPOS: u32 = 0x80;
const GCS_RESULTSTR: u32 = 0x800;

impl Pane {
    pub fn run_commands(&self) {
        while let Some(command) = self.shared.next_command() {
            self.run_command(command);
        }
        if self.shared.lock().closing {
            DestroyWindow(self.window());
        }
    }

    fn run_command(&self, command: Command) {
        let window = self.window();
        match command {
            Command::Show(how) => {
                self.shared.lock().visible = true;
                self.show(how);
                self.tell_visible();
            }
            Command::Hide => {
                self.shared.lock().visible = false;
                self.end_drag();
                ShowWindow(window, 0);
                self.tell_visible();
            }
            Command::Title(text) => {
                // SAFETY: the text ends in a 0
                unsafe { SetWindowTextW(window, text.as_ptr()) };
            }
            Command::Cursor(cursor) => {
                self.cursor.set(cursor);
                if self.inside.get() {
                    show_cursor(cursor);
                }
            }
            Command::Ime(caret) => self.set_caret(caret),
            Command::Copy(text) => {
                write_clipboard(window, &text);
            }
            Command::Paste => {
                // Empty when there's no text
                let text = Clipboard::open(window).and_then(|clipboard| clipboard.text());
                self.say(Event::Paste(text.unwrap_or_default()));
            }
            Command::Url(url) => {
                // SAFETY: the text ends in a 0, and null stands for the usual
                unsafe { ShellExecuteW(window, ptr::null(), url.as_ptr(), ptr::null(), ptr::null(), 1) };
            }
            Command::Place(x, y) => {
                SetWindowPos(window, Hwnd::NONE, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            Command::Size(w, h) => self.resize_inside(w, h, false),
            Command::State(to) => self.set_state(to),
            Command::Look(look) => {
                self.look.set(look);
                self.paint_bar();
            }
            Command::Call(call) => {
                // A menu runs a loop of its own. Commands that wait or come meanwhile get a message to be run in there.
                let more = {
                    let mut state = self.shared.lock();
                    state.called = !state.commands.is_empty();
                    state.called
                };
                if more {
                    post(window, WM_COMMANDS);
                }
                call(self);
            }
        }
    }

    fn show(&self, how: Show) {
        let window = self.window();
        // SW_SHOWNOACTIVATE, SW_MAXIMIZE, SW_RESTORE and SW_SHOW
        let n = match how {
            Show::Quiet => 4,
            Show::Maximized => 3,
            // Back from the taskbar, or as it was
            Show::Usual if IsIconic(window) != 0 => 9,
            Show::Usual => 5,
        };
        if self.shared.desktop.is_some() {
            ShowWindow(window, calm_way(n));
            return;
        }
        ShowWindow(window, n);
        // Windows only does this for a program the user is dealing with
        if how == Show::Usual {
            SetForegroundWindow(window);
        }
    }

    /// Another instance of the program gives its arguments, see [`Window::single`](super::Window::single). False when it's
    /// something else.
    pub fn on_handed(&self, b: isize) -> bool {
        // SAFETY: this message comes with a COPYDATASTRUCT
        let data = unsafe { *(b as *const CopyData) };
        let units = data.bytes as usize / 2;
        // More than a command line can have isn't one
        if data.kind != HANDED || data.at.is_null() || units > 40000 {
            return false;
        }
        let mut text = vec![0u16; units];
        // SAFETY: Windows has put that many bytes there, and `text` has room for them
        unsafe { ptr::copy_nonoverlapping(data.at.cast::<u8>(), text.as_mut_ptr().cast(), units * 2) };
        self.say(handed_event(&text));
        true
    }

    /// Puts the window where it was, on a monitor that exists.
    pub fn open_at(&self, place: Placement) {
        let place = Box32 { l: place.x, t: place.y, r: place.x + place.w, b: place.y + place.h };
        let r = MonitorInfo::of(MonitorFromRect(&place, 2)).map_or(place, |info| fit_into(place, info.work));
        // Arriving on a monitor with another scale resizes it, so the second time counts
        for _ in 0..2 {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(self.window(), Hwnd::NONE, r.l, r.t, r.r - r.l, r.b - r.t, flags);
        }
    }

    /// `None` when no text field has the focus.
    fn set_caret(&self, caret: Option<Rect>) {
        let window = self.window();
        let Some(r) = caret else {
            if let Some(input) = Composition::of(window) {
                // NI_COMPOSITIONSTR, CPS_CANCEL
                ImmNotifyIME(input.imc, 0x15, 4, 0);
            }
            ImmAssociateContextEx(window, Imc::NONE, 0);
            return;
        };
        let dpi = self.dpi();
        let (l, t) = (pixels(r.x, dpi), pixels(r.y, dpi));
        self.caret.set(Box32 { l, t, r: l + pixels(r.w, dpi).max(1), b: t + pixels(r.h, dpi) });
        // IACE_DEFAULT
        ImmAssociateContextEx(window, Imc::NONE, 0x10);
        self.place_candidates();
    }

    /// Puts the list of an input method next to the caret, without covering it.
    pub fn place_candidates(&self) {
        let Some(input) = Composition::of(self.window()) else { return };
        let caret = self.caret.get();
        // CFS_EXCLUDE and CFS_POINT
        let list = CandidateForm { index: 0, style: 0x80, at: Point32 { x: caret.l, y: caret.b }, area: caret };
        ImmSetCandidateWindow(input.imc, &list);
        let text = CompositionForm { style: 2, at: Point32 { x: caret.l, y: caret.t }, area: Box32::default() };
        ImmSetCompositionWindow(input.imc, &text);
    }

    pub fn on_compose(&self, b: isize) {
        let Some(input) = Composition::of(self.window()) else { return };
        let changed = b as u32;
        if changed & GCS_RESULTSTR != 0
            && let Some(units) = input.text(GCS_RESULTSTR)
        {
            self.say(Event::Text(narrow(&units)));
        }
        if changed & GCS_COMPSTR != 0 {
            let caret = input.caret();
            let units = input.text(GCS_COMPSTR).unwrap_or_default();
            self.say(Event::Compose { text: narrow(&units), caret: caret_bytes(&units, caret) });
        }
        drop(input);
        self.place_candidates();
    }

    pub fn on_drop(&self, a: usize) {
        let drop = a as *mut c_void;
        let mut p = Point32::default();
        // SAFETY: this message comes with a HDROP, which is ours until DragFinish
        let paths = unsafe {
            DragQueryPoint(drop, &mut p);
            let count = DragQueryFileW(drop, u32::MAX, ptr::null_mut(), 0);
            let paths = (0..count).map(|i| dropped_path(drop, i)).filter(|path| !path.is_empty()).collect();
            DragFinish(drop);
            paths
        };
        self.shared.say(Said::Event(Event::Drop { at: self.to_points(p), paths }));
    }
}

/// # Safety
///
/// It's a `HDROP` that isn't finished yet.
unsafe fn dropped_path(drop: *mut c_void, n: u32) -> String {
    // SAFETY: the caller answers for `drop`. Without room it says how long the path is without its 0, for which there's
    // room then.
    unsafe {
        let mut units = vec![0; DragQueryFileW(drop, n, ptr::null_mut(), 0) as usize + 1];
        let len = DragQueryFileW(drop, n, units.as_mut_ptr(), units.len() as u32) as usize;
        narrow(&units[..len.min(units.len())])
    }
}

/// What a window's input method is at.
struct Composition {
    window: Hwnd,
    imc: Imc,
}

impl Composition {
    fn of(window: Hwnd) -> Option<Self> {
        let imc = ImmGetContext(window);
        (imc != Imc::NONE).then_some(Self { window, imc })
    }

    /// `None` when there's none.
    fn text(&self, what: u32) -> Option<Vec<u16>> {
        // SAFETY: without room it says how many bytes there are, and never writes more than it's told that there's room for
        unsafe {
            let bytes = ImmGetCompositionStringW(self.imc, what, ptr::null_mut(), 0);
            if bytes <= 0 {
                return None;
            }
            let mut units = vec![0u16; bytes as usize / 2];
            ImmGetCompositionStringW(self.imc, what, units.as_mut_ptr().cast(), units.len() as u32 * 2);
            Some(units)
        }
    }

    /// In units of UTF-16.
    fn caret(&self) -> usize {
        // SAFETY: this one comes back as the result, so it needs no room
        let caret = unsafe { ImmGetCompositionStringW(self.imc, GCS_CURSORPOS, ptr::null_mut(), 0) };
        caret.max(0) as usize & 0xffff
    }
}

impl Drop for Composition {
    fn drop(&mut self) {
        ImmReleaseContext(self.window, self.imc);
    }
}

/// The clipboard, which nobody else can use until this goes.
struct Clipboard(());

impl Clipboard {
    /// Another program can hold it for a moment.
    fn open(window: Hwnd) -> Option<Self> {
        for _ in 0..10 {
            if OpenClipboard(window) != 0 {
                return Some(Self(()));
            }
            thread::sleep(Duration::from_millis(5));
        }
        None
    }

    fn text(&self) -> Option<String> {
        let memory = GetClipboardData(CF_UNICODETEXT);
        if memory.is_null() {
            return None;
        }
        // SAFETY: it belongs to the clipboard and stays while that's open. It's as long as `GlobalSize` says, and not
        // changed while it's locked.
        unsafe {
            let from = GlobalLock(memory).cast::<u16>();
            if from.is_null() {
                return None;
            }
            let units = std::slice::from_raw_parts(from, GlobalSize(memory) / 2);
            // The 0 at the end is a habit, not a promise
            let len = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
            let text = from_clipboard(&units[..len]);
            GlobalUnlock(memory);
            Some(text)
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        CloseClipboard();
    }
}

/// `text` ends in 0. False when the clipboard is as it was.
fn write_clipboard(window: Hwnd, text: &[u16]) -> bool {
    // GMEM_MOVEABLE
    let memory = GlobalAlloc(2, size_of_val(text));
    if memory.is_null() {
        return false;
    }
    // SAFETY: it's new, and has room for the text
    unsafe {
        let to = GlobalLock(memory).cast::<u16>();
        if !to.is_null() {
            ptr::copy_nonoverlapping(text.as_ptr(), to, text.len());
        }
        GlobalUnlock(memory);
    }
    if let Some(_clipboard) = Clipboard::open(window) {
        EmptyClipboard();
        // SAFETY: it's memory of the right kind, and from here it belongs to Windows
        if !unsafe { SetClipboardData(CF_UNICODETEXT, memory) }.is_null() {
            return true;
        }
    }
    // SAFETY: the clipboard didn't take it, so it's still ours
    unsafe { GlobalFree(memory) };
    false
}
