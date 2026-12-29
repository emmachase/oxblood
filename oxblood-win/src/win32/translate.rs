//! From what Windows says to what the tree understands. Nothing here calls the system.

use oxblood_core::{Answer, Event, Key, Mods, MouseButton, Phase};

use super::shared::Area;
use super::sys::{Box32, HTCLIENT, HTTOP, HTTOPLEFT, HTTOPRIGHT, Point32};

/// Points a notch of an ordinary wheel scrolls per line, as browsers have it: 3 lines are 100 points.
const LINE: f32 = 33.333332;
/// `SPI_GETWHEELSCROLLLINES` when a notch scrolls a page
const PAGE_LINES: u32 = 0xffff_ffff;

/// The two signed halves of an `lParam` with a position.
pub(super) fn point_of(b: isize) -> Point32 {
    Point32 { x: (b as i16).into(), y: ((b >> 16) as i16).into() }
}

pub(super) fn high_word(a: usize) -> u32 {
    ((a >> 16) as u16).into()
}

pub(super) fn points(px: i32, dpi: u32) -> f32 {
    px as f32 * 96.0 / dpi as f32
}

pub(super) fn pixels(pt: f32, dpi: u32) -> i32 {
    (pt * dpi as f32 / 96.0).round() as i32
}

pub(super) const SHIFT: u32 = 1;
pub(super) const CTRL: u32 = 2;
pub(super) const ALT: u32 = 4;
pub(super) const SUPER: u32 = 8;

pub(super) fn mods_of(bits: u32) -> Mods {
    Mods { shift: bits & SHIFT != 0, ctrl: bits & CTRL != 0, alt: bits & ALT != 0, super_key: bits & SUPER != 0 }
}

/// AltGr arrives as the right Alt and a left Ctrl that nobody pressed, and types letters: it's neither here.
pub(super) fn mod_bits(
    shift: bool,
    left_ctrl: bool,
    right_ctrl: bool,
    left_alt: bool,
    right_alt: bool,
    super_key: bool,
) -> u32 {
    let alt_gr = right_alt && left_ctrl;
    let ctrl = right_ctrl || (left_ctrl && !alt_gr);
    let alt = left_alt || (right_alt && !alt_gr);
    u32::from(shift) * SHIFT + u32::from(ctrl) * CTRL + u32::from(alt) * ALT + u32::from(super_key) * SUPER
}

#[rustfmt::skip]
const LETTERS: [Key; 26] = [
    Key::A, Key::B, Key::C, Key::D, Key::E, Key::F, Key::G, Key::H, Key::I, Key::J, Key::K, Key::L, Key::M,
    Key::N, Key::O, Key::P, Key::Q, Key::R, Key::S, Key::T, Key::U, Key::V, Key::W, Key::X, Key::Y, Key::Z,
];
const DIGITS: [Key; 10] = [Key::D0, Key::D1, Key::D2, Key::D3, Key::D4, Key::D5, Key::D6, Key::D7, Key::D8, Key::D9];
#[rustfmt::skip]
const F_KEYS: [Key; 12] = [
    Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10, Key::F11, Key::F12,
];

/// Letters, digits and named keys are what the layout says, so Ctrl+Z is where Z is printed. The rest of the
/// punctuation differs too much between layouts and goes by its place on the keyboard.
fn key_of(vk: u32, scan: u32) -> Key {
    match vk {
        0x41..=0x5a => LETTERS[(vk - 0x41) as usize],
        0x30..=0x39 => DIGITS[(vk - 0x30) as usize],
        0x60..=0x69 => DIGITS[(vk - 0x60) as usize],
        0x70..=0x7b => F_KEYS[(vk - 0x70) as usize],
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0d => Key::Enter,
        0x1b => Key::Escape,
        0x20 => Key::Space,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::Left,
        0x26 => Key::Up,
        0x27 => Key::Right,
        0x28 => Key::Down,
        0x2d => Key::Insert,
        0x2e => Key::Delete,
        0x5d => Key::Menu,
        0x6b | 0xbb => Key::Equal,
        0x6d | 0xbd => Key::Minus,
        0x6e | 0xbe => Key::Period,
        0x6f => Key::Slash,
        0xbc => Key::Comma,
        0xba | 0xbf | 0xc0 | 0xdb | 0xdc | 0xdd | 0xde | 0xdf | 0xe2 => punctuation_at(scan),
        _ => Key::Unknown,
    }
}

/// Punctuation by the key's place, named after what's there on a US keyboard.
fn punctuation_at(scan: u32) -> Key {
    match scan {
        0x0c => Key::Minus,
        0x0d => Key::Equal,
        0x1a => Key::BracketLeft,
        0x1b => Key::BracketRight,
        0x27 => Key::Semicolon,
        0x28 => Key::Quote,
        0x29 => Key::Backquote,
        0x2b | 0x56 => Key::Backslash,
        0x33 => Key::Comma,
        0x34 => Key::Period,
        0x35 => Key::Slash,
        _ => Key::Unknown,
    }
}

/// A key from the two numbers of its message.
pub(super) fn key_event(down: bool, vk: u32, b: isize, mods: u32) -> Event {
    let key = key_of(vk, ((b >> 16) as u8).into());
    let mods = mods_of(mods);
    if down { Event::KeyDown { key, mods, repeat: (b >> 30) & 1 != 0 } } else { Event::KeyUp { key, mods } }
}

/// A character from units that come one at a time: 0 after the first half of a pair.
pub(super) fn next_char(high: &mut u32, unit: u32) -> u32 {
    let first = std::mem::take(high);
    match unit {
        0xd800..0xdc00 => {
            *high = unit;
            0
        }
        0xdc00..0xe000 if first == 0 => 0xfffd,
        0xdc00..0xe000 => 0x10000 + ((first - 0xd800) << 10) + (unit - 0xdc00),
        _ => unit,
    }
}

/// Keys like Enter and Ctrl+C also make characters, which aren't text.
pub(super) fn is_text(c: u32) -> bool {
    c >= 0x20 && c != 0x7f && !(0x80..0xa0).contains(&c)
}

/// How far to scroll in points. `turn` is 120 for a notch, `per_notch` lines or characters as set in Windows and
/// `page` the length of the window in points.
pub(super) fn wheel_points(turn: i32, per_notch: u32, page: f32) -> f32 {
    let notch = if per_notch == PAGE_LINES { page * 0.9 } else { per_notch as f32 * LINE };
    turn as f32 / 120.0 * notch
}

/// Wheel messages don't say when the fingers leave a touchpad, so nothing ever ends here.
pub(super) fn phase_of(fine: bool) -> Phase {
    if fine { Phase::Moving } else { Phase::Notch }
}

/// A notch away from the hand makes things a tenth larger.
pub(super) fn pinch_scale(turn: i32) -> f32 {
    1.1f32.powf(turn as f32 / 120.0)
}

/// The last press of a button, and how many there were at that place.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Clicks {
    pub button: u32,
    pub count: u32,
    pub x: i32,
    pub y: i32,
    pub time: u32,
}

/// 2 for the second press at about the same place in time, 3 for the third and so on.
pub(super) fn count_click(last: &mut Clicks, now: Clicks, limit: u32, slack: i32) -> u32 {
    let again = last.count > 0
        && last.button == now.button
        && now.time.wrapping_sub(last.time) <= limit
        && (now.x - last.x).abs() <= slack
        && (now.y - last.y).abs() <= slack;
    *last = Clicks { count: if again { last.count + 1 } else { 1 }, ..now };
    last.count
}

pub(super) const BUTTONS: [MouseButton; 5] =
    [MouseButton::Left, MouseButton::Right, MouseButton::Middle, MouseButton::Back, MouseButton::Forward];

/// UTF-16 with a 0 behind it.
pub(super) fn wide(text: &str) -> Vec<u16> {
    let mut units = Vec::with_capacity(text.len() + 1);
    units.extend(text.encode_utf16());
    units.push(0);
    units
}

pub(super) fn narrow(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// Bytes before the caret, which Windows counts in units of UTF-16.
pub(super) fn caret_bytes(units: &[u16], caret: usize) -> u32 {
    narrow(&units[..caret.min(units.len())]).len() as u32
}

/// Lines end in one character inside, and in two on the clipboard.
pub(super) fn from_clipboard(units: &[u16]) -> String {
    narrow(units).replace("\r\n", "\n").replace('\r', "\n")
}

pub(super) fn clipboard_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Paths that each have a 0 behind them.
fn split_paths(units: &[u16]) -> Vec<String> {
    let paths = units.split_inclusive(|unit| *unit == 0).filter_map(|path| path.strip_suffix(&[0]));
    paths.filter(|path| !path.is_empty()).map(narrow).collect()
}

/// What another instance gave: the key, a 0 and the paths with a 0 behind each.
pub(super) fn handed_event(units: &[u16]) -> Event {
    let end = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
    let rest = units.get(end + 1..).unwrap_or_default();
    Event::Answer { key: narrow(&units[..end]), answer: Answer::Paths(split_paths(rest)) }
}

/// Half a pair alone and other numbers that are no character become the one that says so.
pub(super) fn char_text(c: u32) -> String {
    char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER).into()
}

/// `r` moved into `room`, and made smaller if it has to be.
pub(super) fn fit_into(r: Box32, room: Box32) -> Box32 {
    let w = (r.r - r.l).min(room.r - room.l);
    let h = (r.b - r.t).min(room.b - room.t);
    let l = room.l.max(r.l.min(room.r - w));
    let t = room.t.max(r.t.min(room.b - h));
    Box32 { l, t, r: l + w, b: t + h }
}

/// Which part of a window with its own title bar `x`, `y` is in, in points from the window's top left. `edge` is
/// how high the strip on top is that resizes, 0 when it can't.
pub(super) fn hit_area(areas: &[Area], x: f32, y: f32, w: f32, edge: f32) -> isize {
    if y < edge {
        return if x < edge * 2.0 {
            HTTOPLEFT
        } else if x >= w - edge * 2.0 {
            HTTOPRIGHT
        } else {
            HTTOP
        };
    }
    let inside = |a: &&Area| x >= a.r.x && y >= a.r.y && x < a.r.x + a.r.w && y < a.r.y + a.r.h;
    areas.iter().rev().find(inside).map_or(HTCLIENT, |a| a.part.hit())
}

#[cfg(test)]
mod tests;
