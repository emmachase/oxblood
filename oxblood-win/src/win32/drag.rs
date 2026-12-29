//! Resizing by dragging a border. The frames of such a drag don't go to the window but to an overlay: a transparent
//! window over the whole desktop, which shows the app's window with everything Windows draws around it. The window itself
//! is cloaked meanwhile. A window's place and its pixels reach the screen on two ways that nothing keeps in step, while
//! a frame of the overlay has both.
//!
//! The window's thread says how far the user is, and the app's thread, which has the renderer, answers.

use std::ptr;

use super::shared::Said;
use super::sys::*;
use super::thread::{Pane, client_rect, window_proc};
use super::{Backdrop, Window, seconds};

/// How far a drag is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DragPhase {
    #[default]
    None,
    /// The pointer rests on a border.
    Near,
    /// That was pressed, and the app gets the overlay.
    Asked,
    /// The app is putting it on the screen.
    Taken,
    /// All frames go to the overlay.
    On,
    /// The user let go, and the app hands back to the window.
    Over,
    /// This drag goes on without.
    Refused,
}

/// What the app's thread has to know, in pixels of the desktop.
#[derive(Clone, Copy, Debug)]
pub(super) struct DragPart {
    pub phase: DragPhase,
    /// Which border is held, a WMSZ number
    edge: u32,
    pub overlay: Hwnd,
    /// Of all monitors together
    desktop: Box32,
    /// The inside of the window
    inside: Box32,
    /// From what Windows draws of the frame to the inside
    insets: Box32,
    /// How much further out the window reaches than what can be seen of its frame
    unseen: i32,
    dpi: u32,
    dark: bool,
    /// It has a title bar of the system's
    titled: bool,
    /// The pointer has been in the window, so a drag may come at some time
    warm: bool,
    /// The user let go while the phase was `Taken`
    let_go: bool,
}

impl Default for DragPart {
    fn default() -> Self {
        Self {
            phase: DragPhase::None,
            edge: 0,
            overlay: Hwnd::NONE,
            desktop: Box32::default(),
            inside: Box32::default(),
            insets: Box32::default(),
            unseen: 0,
            dpi: 96,
            dark: false,
            titled: false,
            warm: false,
            let_go: false,
        }
    }
}

/// The renderer's half of a drag.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub phase: DragPhase,
    /// The app may do what takes long, for later
    pub warm: bool,
    pub overlay: Hwnd,
    /// Of all monitors together, in pixels like the others
    pub desktop: Box32,
    /// The inside of the window
    pub inside: Box32,
    /// From what Windows draws of the frame to the inside
    pub insets: Box32,
    pub dpi: u32,
    pub dark: bool,
    /// The held border is the left or the top one, so the others stay where they are
    pub from_right: bool,
    pub from_bottom: bool,
}

/// What Windows draws into a title bar and where, by the system's own numbers. Columns count from the left end of the
/// frame, `buttons` from its right one. `face` ends with a 0.
#[derive(Clone, Debug)]
pub struct TitleBar {
    pub text: Vec<u16>,
    pub face: Vec<u16>,
    pub size: f32,
    pub weight: i32,
    pub icon: i32,
    pub icon_end: i32,
    pub text_at: i32,
    pub buttons: i32,
}

/// How long the pointer rests on a border before the overlay gets ready. One that only crosses it starts nothing.
const DWELL_MS: u32 = 40;
pub(super) const DWELL_TIMER: usize = 0x6f_7801;
/// The app didn't hand back in time
pub(super) const OVER_TIMER: usize = 0x6f_7802;
const OVER_MS: u32 = 2000;
/// How long the first step of a drag waits when the app hasn't taken it by then, and for one that has. Without a rest on
/// the border before it, the first picture of a large window alone takes 30 ms. A drag that begins later than this is
/// worse than one that goes on without the overlay.
const ASK_MS: f64 = 100.0;
const TAKE_MS: f64 = 1500.0;

pub(super) fn is_border(hit: isize) -> bool {
    (HTLEFT..=HTBOTTOMRIGHT).contains(&hit)
}

/// What the window's thread does.
impl Pane {
    fn say_drag(&self) {
        self.shared.say(Said::Drag);
    }

    fn timer(&self, id: usize, ms: u32) {
        // SAFETY: null stands for a message instead of a call
        unsafe { SetTimer(self.window(), id, ms, ptr::null()) };
    }

    fn cloak(&self, on: bool) {
        // DWMWA_CLOAK
        set_frame(self.window(), 13, on.into());
    }

    /// Whether this window's drags may go to an overlay. What's behind a see-through window can't be drawn there, and a
    /// desktop that's never shown has no pictures of its windows.
    fn may_overlay(&self) -> bool {
        !self.how.fixed
            && self.how.backdrop == Backdrop::None
            && self.shared.desktop.is_none()
            && !self.no_overlay.get()
    }

    /// The pointer moved over the frame.
    pub fn on_border(&self, hit: isize) {
        let on = is_border(hit) && self.may_overlay();
        if on == self.on_border.get() {
            return;
        }
        if !on {
            self.leave_border();
            return;
        }
        self.on_border.set(true);
        self.track(true);
        self.timer(DWELL_TIMER, DWELL_MS);
    }

    pub fn leave_border(&self) {
        if !self.on_border.replace(false) {
            return;
        }
        KillTimer(self.window(), DWELL_TIMER);
        if self.shared.pass_phase(DragPhase::Near, DragPhase::None) {
            self.say_drag();
        }
    }

    /// The pointer came into the window.
    pub fn warm_drag(&self) {
        {
            let drag = &mut self.shared.lock().drag;
            if drag.warm || !self.may_overlay() {
                return;
            }
            drag.warm = true;
            drag.dpi = self.dpi();
            drag.dark = self.is_dark();
        }
        self.say_drag();
    }

    /// A drag is likely: the renderer can get ready.
    fn expect_drag(&self) {
        KillTimer(self.window(), DWELL_TIMER);
        let quiet = {
            let state = self.shared.lock();
            state.visible && state.drag.phase == DragPhase::None
        };
        if quiet && self.may_overlay() && self.note_frame() && self.shared.pass_phase(DragPhase::None, DragPhase::Near)
        {
            self.say_drag();
        }
    }

    pub fn on_drag_timer(&self, id: usize) {
        KillTimer(self.window(), id);
        if id == DWELL_TIMER && self.on_border.get() {
            self.expect_drag();
        }
        // The app hangs. Its window has to come back all the same.
        if id == OVER_TIMER && self.shared.pass_phase(DragPhase::Over, DragPhase::None) {
            self.cloak(false);
            let overlay = self.shared.lock().drag.overlay;
            ShowWindow(overlay, 0);
        }
    }

    /// Writes down where the window is and what's around its inside. False when that can't be drawn.
    fn note_frame(&self) -> bool {
        const WS_EX_LAYOUTRTL: isize = 0x40_0000;
        let window = self.window();
        let Some(seen) = seen_frame(window) else { return false };
        // A frame that reads from right to left
        if GetWindowLongPtrW(window, GWL_EXSTYLE) & WS_EX_LAYOUTRTL != 0 {
            return false;
        }
        let mut outer = Box32::default();
        GetWindowRect(window, &mut outer);
        let inside = inside_of(window);
        let insets = Box32 { l: inside.l - seen.l, t: inside.t - seen.t, r: seen.r - inside.r, b: seen.b - inside.b };
        if insets.l < 0 || insets.t < 0 || insets.r < 0 || insets.b < 0 {
            return false;
        }
        let mut overlay = self.shared.lock().drag.overlay;
        if overlay.is_none() {
            overlay = make_overlay();
        }
        if overlay.is_none() {
            return false;
        }
        // SM_XVIRTUALSCREEN and its three neighbors
        let (x, y) = (GetSystemMetrics(76), GetSystemMetrics(77));
        let desktop = Box32 { l: x, t: y, r: x + GetSystemMetrics(78), b: y + GetSystemMetrics(79) };
        let drag = &mut self.shared.lock().drag;
        drag.overlay = overlay;
        drag.desktop = desktop;
        drag.inside = inside;
        drag.insets = insets;
        drag.unseen = seen.l - outer.l;
        drag.dpi = self.dpi();
        drag.dark = self.is_dark();
        drag.titled = !self.how.own_bar;
        true
    }

    /// Over the desktop, and just above the app's window, so that whatever covers that covers its picture too.
    fn place_overlay(&self) {
        const GW_HWNDPREV: u32 = 3;
        let window = self.window();
        let (overlay, a) = {
            let drag = &self.shared.lock().drag;
            (drag.overlay, drag.desktop)
        };
        let mut above = GetWindow(window, GW_HWNDPREV);
        if above == overlay {
            above = GetWindow(above, GW_HWNDPREV);
        }
        if is_topmost(window) {
            let after = if above.is_none() { HWND_TOPMOST } else { above };
            SetWindowPos(overlay, after, a.l, a.t, a.r - a.l, a.b - a.t, SWP_NOACTIVATE);
            return;
        }
        SetWindowPos(overlay, HWND_NOTOPMOST, a.l, a.t, a.r - a.l, a.b - a.t, SWP_NOACTIVATE);
        if !above.is_none() && !is_topmost(above) {
            SetWindowPos(overlay, above, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// A border was pressed. The window is still as it was, so now the overlay takes over, before the pointer moves.
    pub fn ask_drag(&self, edge: u32) {
        let ready = {
            let mut state = self.shared.lock();
            state.drag.edge = edge;
            if !matches!(state.drag.phase, DragPhase::None | DragPhase::Near) {
                return;
            }
            state.visible && !state.closing && !state.late
        };
        KillTimer(self.window(), DWELL_TIMER);
        if !ready || !self.may_overlay() || !self.note_frame() {
            self.shared.lock().drag.phase = DragPhase::Refused;
            return;
        }
        self.place_overlay();
        {
            let drag = &mut self.shared.lock().drag;
            drag.phase = DragPhase::Asked;
            drag.let_go = false;
        }
        self.say_drag();
    }

    /// Before each step of a drag. Only the first may have to wait. One that the keyboard began wasn't asked for yet.
    pub fn on_sizing(&self, edge: u32) {
        self.ask_drag(edge);
        let begun = seconds();
        loop {
            let (now, closing) = {
                let state = self.shared.lock();
                (state.drag.phase, state.closing)
            };
            let most = match now {
                DragPhase::Asked => ASK_MS,
                DragPhase::Taken => ASK_MS + TAKE_MS,
                _ => return,
            };
            if closing {
                return;
            }
            let left = most - (seconds() - begun) * 1000.0;
            if left <= 0.0 && (now == DragPhase::Taken || self.shared.pass_phase(DragPhase::Asked, DragPhase::Refused))
            {
                return;
            }
            self.wait_presented(left.max(1.0).ceil() as u32);
        }
    }

    /// The window has a new size. True when the overlay shows it, so there's no need to wait for the app.
    pub fn dragged_to(&self) -> bool {
        let phase = self.shared.lock().drag.phase;
        if !matches!(phase, DragPhase::On | DragPhase::Over | DragPhase::Taken) {
            return false;
        }
        let inside = inside_of(self.window());
        self.shared.lock().drag.inside = inside;
        true
    }

    /// The user let go, or the overlay can't show what comes next.
    pub fn end_drag(&self) {
        if self.shared.pass_phase(DragPhase::On, DragPhase::Over) {
            self.timer(OVER_TIMER, OVER_MS);
            self.say_drag();
        }
    }

    pub fn on_drag_end(&self) {
        // When the app is putting the overlay up at this moment, it takes it down right after. This comes before the look
        // at `On`, so that one the app reaches in between isn't missed.
        {
            let drag = &mut self.shared.lock().drag;
            drag.let_go = drag.phase == DragPhase::Taken;
        }
        self.end_drag();
        if self.shared.lock().drag.let_go {
            self.timer(OVER_TIMER, OVER_MS);
        }
        let waiting = [DragPhase::Near, DragPhase::Asked, DragPhase::Refused];
        if waiting.into_iter().any(|phase| self.shared.pass_phase(phase, DragPhase::None)) {
            self.say_drag();
        }
        KillTimer(self.window(), DWELL_TIMER);
        self.on_border.set(false);
        self.no_overlay.set(false);
    }
}

/// The inside of a window in pixels of the desktop.
fn inside_of(window: Hwnd) -> Box32 {
    let c = client_rect(window);
    let mut p = Point32::default();
    ClientToScreen(window, &mut p);
    Box32 { l: p.x, t: p.y, r: p.x + c.r, b: p.y + c.b }
}

fn is_topmost(window: Hwnd) -> bool {
    const WS_EX_TOPMOST: isize = 8;
    GetWindowLongPtrW(window, GWL_EXSTYLE) & WS_EX_TOPMOST != 0
}

/// It can't belong to the app's window, because cloaking that would cloak it too.
fn make_overlay() -> Hwnd {
    const CLASS: [u16; 13] = ascii(b"oxblood-drag\0");
    /// To the shell a window that covers a monitor is an app in full screen, which silences notifications and puts the
    /// taskbar behind it. This says that it isn't one.
    const NOT_FULL_SCREEN: [u16; 12] = ascii(b"NonRudeHWND\0");
    let name = const { &CLASS }.as_ptr();
    let module = this_module();
    let class = WindowClass {
        size: 80,
        style: 0,
        proc: window_proc,
        class_extra: 0,
        window_extra: 0,
        module,
        icon: HIcon::NONE,
        cursor: HIcon::NONE,
        background: 0,
        menu: ptr::null(),
        name,
        small_icon: HIcon::NONE,
    };
    // SAFETY: the name ends in a 0, and `window_proc` is there for as long as the program
    if unsafe { RegisterClassExW(&class) } == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return Hwnd::NONE;
    }
    let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT;
    // SAFETY: the names end in a 0. Without an argument `window_proc` finds no pane.
    unsafe {
        let window =
            CreateWindowExW(ex, name, ptr::null(), WS_POPUP, 0, 0, 8, 8, Hwnd::NONE, Menu::NONE, module, ptr::null());
        if !window.is_none() {
            SetPropW(window, NOT_FULL_SCREEN.as_ptr(), 1);
        }
        window
    }
}

/// What the app's thread does.
impl Window {
    /// How far the user is with dragging a border.
    pub fn drag(&self) -> Drag {
        let d = self.shared.lock().drag;
        Drag {
            phase: d.phase,
            warm: d.warm,
            overlay: d.overlay,
            desktop: d.desktop,
            inside: d.inside,
            insets: d.insets,
            dpi: d.dpi,
            dark: d.dark,
            // WMSZ_LEFT, _TOPLEFT and _BOTTOMLEFT, then _TOP, _TOPLEFT and _TOPRIGHT
            from_right: matches!(d.edge, 1 | 4 | 7),
            from_bottom: matches!(d.edge, 3..=5),
        }
    }

    /// The overlay is ready to be shown. False when the window has stopped waiting for it.
    pub fn take_drag(&self) -> bool {
        self.shared.pass_phase(DragPhase::Asked, DragPhase::Taken)
    }

    /// The overlay is on the screen, or this drag goes on without.
    pub fn answer_drag(&self, on: bool) {
        {
            let drag = &mut self.shared.lock().drag;
            drag.phase = match drag.phase {
                DragPhase::Taken if on && drag.let_go => DragPhase::Over,
                DragPhase::Taken if on => DragPhase::On,
                DragPhase::Asked | DragPhase::Taken if !on && drag.let_go => DragPhase::None,
                DragPhase::Asked | DragPhase::Taken if !on => DragPhase::Refused,
                phase => phase,
            };
        }
        self.shared.presented.set();
    }

    /// The window is back in its place.
    pub fn end_drag(&self) {
        let drag = &mut self.shared.lock().drag;
        drag.phase = if drag.phase == DragPhase::On { DragPhase::Refused } else { DragPhase::None };
    }

    /// The window's title bar, or `None` when the app draws that or it can't be told.
    pub fn title_bar(&self) -> Option<TitleBar> {
        const SPI_GETNONCLIENTMETRICS: u32 = 0x29;
        let drag = self.shared.lock().drag;
        if !drag.titled {
            return None;
        }
        let dpi = drag.dpi;
        let looks = [0; 8];
        let font = LogFont { height: 0, width: 0, escapement: 0, orientation: 0, weight: 0, looks, face: [0; 32] };
        let mut metrics = FrameMetrics { size: 504, widths: [0; 5], caption: font, rest: [0; 97] };
        // SAFETY: it writes as much as `size` says, which is all of the struct
        let told =
            unsafe { SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, 504, (&raw mut metrics).cast(), 0, dpi) };
        if told == 0 {
            return None;
        }
        let font = metrics.caption;
        let mut face: Vec<u16> = font.face.into_iter().take_while(|unit| *unit != 0).collect();
        face.push(0);
        let mut text = vec![0; 512];
        // SAFETY: there's room for as many as it's told
        let len = unsafe { GetWindowTextW(self.handle(), text.as_mut_ptr(), text.len() as i32) };
        text.truncate(len.max(0) as usize);
        let metric = |n| GetSystemMetricsForDpi(n, dpi);
        // SM_CXFRAME, SM_CXPADDEDBORDER, SM_CXSMICON and SM_CYSIZE
        let (frame, padded, small, height) = (metric(32), metric(92), metric(49), metric(31));
        let [icon, icon_end, text_at, buttons] = title_columns(dpi, drag.unseen, frame + padded, padded, small, height);
        let size = 0.0 - font.height as f32;
        Some(TitleBar { text, face, size, weight: font.weight, icon, icon_end, text_at, buttons })
    }
}

/// Where Windows puts the icon, its end, the text, and how far the buttons reach in from the right. The icon is two sizing
/// borders in, and the text begins a padded border and the frame's line after it. The buttons are 49, 48 and 49 parts of
/// 22 of the height they're made for, and end a pixel before the frame's own margin.
fn title_columns(dpi: u32, unseen: i32, sizing: i32, padded: i32, icon: i32, height: i32) -> [i32; 4] {
    let line = ((dpi as i32 + 48) / 96).max(1);
    let base = (height as f32 * (21.0 / 22.0) + 0.5).floor();
    let side = (base * 49.0 / 22.0 + 0.5).floor() as i32;
    let middle = (base * 48.0 / 22.0 + 0.5).floor() as i32;
    let at = 2 * sizing - unseen;
    [at, at + icon, at + icon + padded + line, line - 1 + 2 * side + middle]
}

#[cfg(test)]
mod tests;
