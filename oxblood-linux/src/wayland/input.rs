//! The seat: pointer, wheel and keyboard.

use std::ffi::CStr;
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

use oxblood_core::{Event, Mods, MouseButton, Phase, Vec2, vec2};

use super::keys::{is_typed, key_of};
use super::wire::{Incoming, NULL, Object};
use super::xkb::Xkb;
use super::{FOREVER, Failed, Window, seconds};

/// Points for a notch of a wheel, about three lines
pub const NOTCH: f32 = 48.0;
/// How far from the edges a press resizes a window without the system's border
const GRIP: f32 = 6.0;
const DOUBLE_CLICK: f64 = 0.4;

pub(super) struct Mouse {
    pub(super) at: Object,
    /// zwp_pointer_gesture_pinch_v1, and how far apart the fingers were the last time
    pub(super) pinch: Object,
    pinched: f32,
    pub(super) pos: Vec2,
    /// The serial of the last `enter`, for cursors, and of the last press, for dragging windows
    pub(super) enter_serial: u32,
    pub(super) press_serial: u32,
    /// Linux's codes of the buttons that are down
    pub(super) held: Vec<u32>,
    /// The edge under the pointer that would resize the window, see [`Window::drag_edge`]
    pub(super) edge: u32,

    // Double clicks
    clicks: u32,
    click_code: u32,
    click_time: f64,
    click_at: Vec2,

    // The wheel, until the pointer's `frame`
    scroll: Vec2,
    notches: Vec2,
    finger: bool,
    stopped: bool,

    // A touchpad goes on by itself after the fingers left. Compositors leave that to programs.
    speed: Vec2,
    scroll_time: f64,
    glide_from: f64,
    /// When it moves next, [`FOREVER`] when it doesn't
    pub(super) glide_at: f64,
}

impl Default for Mouse {
    fn default() -> Self {
        Self {
            at: Object::NONE,
            pinch: Object::NONE,
            pinched: 1.0,
            pos: Vec2::DEFAULT,
            enter_serial: 0,
            press_serial: 0,
            held: Vec::new(),
            edge: 0,
            clicks: 0,
            click_code: 0,
            click_time: 0.0,
            click_at: Vec2::DEFAULT,
            scroll: Vec2::DEFAULT,
            notches: Vec2::DEFAULT,
            finger: false,
            stopped: false,
            speed: Vec2::DEFAULT,
            scroll_time: 0.0,
            glide_from: 0.0,
            glide_at: FOREVER,
        }
    }
}

pub(super) struct Keyboard {
    pub(super) at: Object,
    /// None only in tests
    xkb: Option<Xkb>,
    mods: Mods,
    /// Seconds between repeats, 0 for never, and before the first
    pub(super) rate: f64,
    pub(super) delay: f64,
    /// The code of the key that repeats
    code: u32,
    pub(super) repeat_at: f64,
}

/// What the seat has.
impl Window {
    /// The pointer and keyboard are there from now on, if there are any.
    pub(super) fn seat_has(&mut self, what: u32) -> Result<(), Failed> {
        if (what & 1) != 0 && self.mouse.at.is_none() {
            self.mouse.at = self.wire.make(&self.seat, 0, "wl_pointer", self.seat_version, args![NULL])?;
            self.start_cursor()?;
            if self.gestures.is_some() {
                let args = args![NULL, &self.mouse.at];
                self.mouse.pinch = self.wire.make(&self.gestures, 1, "zwp_pointer_gesture_pinch_v1", 1, args)?;
            }
        } else if (what & 1) == 0 && self.mouse.at.is_some() {
            // It doesn't say goodbye
            self.pointer_left();
            self.stop_glide();
            self.cursor_gone();
            self.wire.end(&mut self.mouse.pinch, 0);
            self.wire.end(&mut self.mouse.at, 1);
        }
        if (what & 2) != 0 && self.keys.at.is_none() {
            self.keys.at = self.wire.make(&self.seat, 1, "wl_keyboard", self.seat_version, args![NULL])?;
        } else if (what & 2) == 0 && self.keys.at.is_some() {
            self.keys.repeat_at = FOREVER;
            self.wire.end(&mut self.keys.at, 0);
        }
        Ok(())
    }

    /// What needs the seat besides the pointer and keyboard.
    pub(super) fn start_seat(&mut self) -> Result<(), Failed> {
        if self.seat.is_some() && self.clip.manager.is_some() {
            let version = self.wire.version_of(&self.clip.manager);
            let args = args![NULL, &self.seat];
            self.clip.device = self.wire.make(&self.clip.manager, 1, "wl_data_device", version, args)?;
        }
        Ok(())
    }
}

/// The pointer.
impl Window {
    pub(super) fn mouse_event(&mut self, e: &Incoming) -> Result<(), Failed> {
        match e.op {
            0 => {
                self.mouse.enter_serial = e.uint(0);
                self.cursor.shown = None;
                self.moved(vec2(e.fixed(2), e.fixed(3)))?;
            }
            1 => self.pointer_left(),
            2 => self.moved(vec2(e.fixed(1), e.fixed(2)))?,
            3 => self.button(e.uint(0), e.uint(2), e.uint(3) == 1),
            4 => {
                let by = e.fixed(2);
                if e.uint(1) == 0 {
                    self.mouse.scroll.y += by
                } else {
                    self.mouse.scroll.x += by
                }
                if self.seat_version < 5 {
                    self.scrolled();
                }
            }
            5 => self.scrolled(),
            6 => self.mouse.finger = matches!(e.uint(0), 1 | 2),
            7 => self.mouse.stopped = true,
            // Whole notches, or in version 8 parts of them out of 120
            8 => self.notch(e.uint(0), e.int(1) as f32),
            9 => self.notch(e.uint(0), e.int(1) as f32 / 120.0),
            _ => {}
        }
        Ok(())
    }

    fn notch(&mut self, axis: u32, by: f32) {
        if axis == 0 { self.mouse.notches.y += by } else { self.mouse.notches.x += by }
    }

    fn moved(&mut self, to: Vec2) -> Result<(), Failed> {
        self.mouse.pos = to;
        if self.mouse.held.is_empty() {
            let grips = self.own_title_bar && !self.maximized && !self.fullscreen && !self.stuck;
            let edge = if grips { edge_at(to, self.size) } else { 0 };
            // The tree sees the pointer leave where the edge begins
            if edge != 0 && self.mouse.edge == 0 {
                self.events.push(Event::Leave);
            }
            self.mouse.edge = edge;
            self.show_cursor()?;
        }
        if self.mouse.edge == 0 {
            self.events.push(Event::Move(to));
        }
        Ok(())
    }

    pub(super) fn pointer_left(&mut self) {
        if self.mouse.edge == 0 {
            self.events.push(Event::Leave);
        }
        self.mouse.edge = 0;
        // Moving or resizing the window takes the release away from us, and so does whatever covers it in the middle of a
        // press. That's a release that hits nothing.
        for code in self.mouse.held.drain(..) {
            self.events.push(Event::Up { at: vec2(-1.0, -1.0), button: button_of(code), mods: self.keys.mods });
        }
    }

    fn button(&mut self, serial: u32, code: u32, down: bool) {
        self.clip.serial = serial;
        self.stop_glide();
        let (button, mods) = (button_of(code), self.keys.mods);
        let mouse = &mut self.mouse;
        if !down {
            if mouse.held.contains(&code) {
                mouse.held.retain(|c| *c != code);
                self.events.push(Event::Up { at: mouse.pos, button, mods });
            }
            return;
        }
        mouse.press_serial = serial;
        if mouse.edge != 0 {
            if button == MouseButton::Left {
                self.drag_edge(self.mouse.edge);
            }
            return;
        }
        let now = seconds();
        let near = mouse.pos.sub(mouse.click_at).length() < 5.0;
        let again = near && code == mouse.click_code && now - mouse.click_time < DOUBLE_CLICK;
        mouse.clicks = if again { mouse.clicks + 1 } else { 1 };
        mouse.click_code = code;
        mouse.click_time = now;
        mouse.click_at = mouse.pos;
        mouse.held.push(code);
        self.events.push(Event::Down { at: mouse.pos, button, clicks: mouse.clicks, mods });
    }

    /// Everything about the wheel since the last time belongs together.
    fn scrolled(&mut self) {
        let by = std::mem::take(&mut self.mouse.scroll);
        let notches = std::mem::take(&mut self.mouse.notches);
        let stopped = std::mem::take(&mut self.mouse.stopped);
        let now = seconds();
        if notches != Vec2::DEFAULT {
            self.stop_glide();
            self.wheel(notches.scale(NOTCH), false, Phase::Notch);
            return;
        }
        let finger = self.mouse.finger;
        if by != Vec2::DEFAULT {
            self.stop_glide();
            if finger {
                self.mouse.speed = speed_after(self.mouse.speed, by, now - self.mouse.scroll_time);
                self.mouse.scroll_time = now;
            }
            self.wheel(by, finger, if finger { Phase::Moving } else { Phase::Notch });
        }
        if !stopped || !finger {
            return;
        }
        if now - self.mouse.scroll_time < 0.05 && self.mouse.speed.length() > GLIDE_LEAST {
            self.mouse.glide_from = now;
            self.mouse.glide_at = now + GLIDE_STEP;
        } else {
            self.wheel(Vec2::DEFAULT, true, Phase::Ended);
        }
    }

    /// With Ctrl it zooms, a notch by a tenth.
    fn wheel(&mut self, by: Vec2, precise: bool, phase: Phase) {
        let (at, mods) = (self.mouse.pos, self.keys.mods);
        self.events.push(if mods.ctrl {
            Event::Pinch { at, scale: zoom_of(by.y), phase }
        } else {
            Event::Wheel { at, dx: by.x, dy: by.y, precise, mods, phase }
        });
    }

    pub(super) fn pinch_event(&mut self, e: &Incoming) {
        // begin, update, end
        if e.op == 0 {
            self.mouse.pinched = 1.0;
            return;
        }
        // Since the fingers came down, but the tree wants it since the last time
        let (now, phase) = if e.op == 1 { (e.fixed(3), Phase::Moving) } else { (self.mouse.pinched, Phase::Ended) };
        if now <= 0.0 {
            return;
        }
        self.events.push(Event::Pinch { at: self.mouse.pos, scale: now / self.mouse.pinched, phase });
        self.mouse.pinched = now;
    }

    /// Something else happened while a touchpad's scrolling ran out.
    fn stop_glide(&mut self) {
        if self.mouse.glide_at == FOREVER {
            return;
        }
        self.mouse.glide_at = FOREVER;
        self.wheel(Vec2::DEFAULT, true, Phase::Ended);
    }

    /// The next step of a touchpad's scrolling after the fingers left, if it's time.
    pub(super) fn glide(&mut self, now: f64) {
        if now < self.mouse.glide_at {
            return;
        }
        let (by, speed) = glide_step(self.mouse.speed, (now - self.mouse.glide_from) as f32);
        self.mouse.speed = speed;
        self.mouse.glide_from = now;
        self.mouse.glide_at = now + GLIDE_STEP;
        self.wheel(by, true, Phase::Coasting);
        if speed.length() <= GLIDE_LEAST {
            self.stop_glide();
        }
    }
}

/// Top 1, bottom 2, left 4, right 8.
pub(super) fn edge_at(p: Vec2, size: Vec2) -> u32 {
    let across = if p.x < GRIP {
        4
    } else if p.x >= size.x - GRIP {
        8
    } else {
        0
    };
    let down = if p.y < GRIP {
        1
    } else if p.y >= size.y - GRIP {
        2
    } else {
        0
    };
    across | down
}

/// BTN_LEFT and the ones after it
fn button_of(code: u32) -> MouseButton {
    match code {
        0x111 => MouseButton::Right,
        0x112 => MouseButton::Middle,
        0x113 | 0x116 => MouseButton::Back,
        0x114 | 0x115 => MouseButton::Forward,
        _ => MouseButton::Left,
    }
}

/// How much scrolling down by `dy` with Ctrl zooms.
pub(super) fn zoom_of(dy: f32) -> f32 {
    1.1f32.powf(0.0 - dy / NOTCH)
}

const GLIDE_STEP: f64 = 0.008;
/// Points a second below which it stops
const GLIDE_LEAST: f32 = 20.0;
/// Seconds until the speed is down to a third
const GLIDE_TIME: f32 = 0.325;

/// The speed in points a second after scrolling `by` in `secs`, smoothed over a few events. A pause starts over.
pub(super) fn speed_after(speed: Vec2, by: Vec2, secs: f64) -> Vec2 {
    if secs > 0.1 {
        return Vec2::DEFAULT;
    }
    let now = by.scale(1.0 / (secs as f32).max(0.001));
    speed.scale(0.6).add(now.scale(0.4))
}

/// How far it goes from one time to another after the fingers left at 0, and the speed at the end.
pub(super) fn glide_step(speed: Vec2, secs: f32) -> (Vec2, Vec2) {
    let left = (0.0 - secs / GLIDE_TIME).exp();
    (speed.scale(GLIDE_TIME * (1.0 - left)), speed.scale(left))
}

impl Keyboard {
    pub(super) fn new(xkb: Option<Xkb>) -> Self {
        Self { at: Object::NONE, xkb, mods: Mods::DEFAULT, rate: 0.04, delay: 0.6, code: 0, repeat_at: FOREVER }
    }

    /// None until the compositor has said which layout it is.
    fn layout(&mut self) -> Option<&mut Xkb> {
        self.xkb.as_mut().filter(|x| x.has_layout())
    }

    /// `rate` is how often in a second, 0 for never, and `delay` milliseconds before the first.
    pub(super) fn set_repeat(&mut self, rate: i32, delay: i32) {
        self.rate = if rate > 0 { 1.0 / f64::from(rate) } else { 0.0 };
        self.delay = f64::from(delay) / 1000.0;
        // Also for a key that's held right now
        if self.rate == 0.0 {
            self.repeat_at = FOREVER;
        }
    }

    /// The user's layout, as text in a file. One that can't be read or understood changes nothing.
    fn take_keymap(&mut self, format: u32, file: OwnedFd, size: usize) {
        if format != 1 {
            return;
        }
        let Some(text) = read_shared(&file.into(), size) else { return };
        if let (Some(xkb), Ok(text)) = (&mut self.xkb, CStr::from_bytes_until_nul(&text)) {
            xkb.set_keymap(text);
        }
    }

    fn take_mods(&mut self, e: &Incoming) {
        if let Some(xkb) = self.layout() {
            self.mods = xkb.set_mods(e.uint(1), e.uint(2), e.uint(3), e.uint(4));
        }
    }
}

/// The first `size` bytes of a file that other programs read too, so its position stays. A zero follows them.
fn read_shared(file: &File, size: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0; size + 1];
    let mut at = 0;
    while at < size {
        match file.read_at(&mut bytes[at..size], at as u64) {
            Ok(0) => break,
            Ok(n) => at += n,
            Err(_) => return None,
        }
    }
    Some(bytes)
}

/// The keyboard.
impl Window {
    pub(super) fn key_event(&mut self, e: &mut Incoming) {
        match e.op {
            0 => {
                if let Some(file) = e.file.take() {
                    self.keys.take_keymap(e.uint(0), file, e.uint(2) as usize);
                }
            }
            1 => {
                self.active = true;
                self.clip.serial = e.uint(0);
                self.events.push(Event::Focus(true));
            }
            2 => {
                self.active = false;
                self.keys.repeat_at = FOREVER;
                self.keys.mods = Mods::DEFAULT;
                self.events.push(Event::Focus(false));
            }
            3 => {
                self.clip.serial = e.uint(0);
                self.key(e.uint(2), e.uint(3) != 0);
            }
            4 => self.keys.take_mods(e),
            5 => self.keys.set_repeat(e.int(0), e.int(1)),
            _ => {}
        }
    }

    fn key(&mut self, code: u32, down: bool) {
        let mods = self.keys.mods;
        let Some(xkb) = self.keys.layout() else { return };
        // XKB counts from 8
        let symbol = xkb.symbol(code + 8);
        let key = key_of(xkb.plain(code + 8), symbol, code);
        let repeats = xkb.repeats(code + 8);
        if !down {
            if self.keys.code == code {
                self.keys.repeat_at = FOREVER;
            }
            self.events.push(Event::KeyUp { key, mods });
            return;
        }
        self.stop_glide();
        self.events.push(Event::KeyDown { key, mods, repeat: false });
        self.typed(code + 8, symbol);
        if self.keys.rate > 0.0 && repeats {
            self.keys.code = code;
            self.keys.repeat_at = seconds() + self.keys.delay;
        }
    }

    fn typed(&mut self, key: u32, symbol: u32) {
        let mods = self.keys.mods;
        if mods.ctrl || mods.alt || mods.super_key {
            return;
        }
        if let Some(text) = self.keys.layout().and_then(|xkb| xkb.typed(key, symbol)).filter(|t| is_typed(t)) {
            self.events.push(Event::Text(text));
        }
    }

    /// Presses the held key again as often as it's time to.
    pub(super) fn repeat_keys(&mut self, now: f64) {
        if now < self.keys.repeat_at {
            return;
        }
        // Doesn't catch up after the program was busy
        self.keys.repeat_at = (self.keys.repeat_at + self.keys.rate).max(now);
        let (code, mods) = (self.keys.code, self.keys.mods);
        let Some(xkb) = self.keys.layout() else { return };
        let symbol = xkb.symbol(code + 8);
        let key = key_of(xkb.plain(code + 8), symbol, code);
        self.events.push(Event::KeyDown { key, mods, repeat: true });
        self.typed(code + 8, symbol);
    }
}
