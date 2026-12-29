//! The view of a window, a class made while the program runs. It's also its window's delegate, and everything AppKit has
//! to say arrives here.

use oxblood_core::{Cursor, Event, MouseButton, Phase, Vec2, vec2};

use super::VIEW;
use super::api::{NewClass, app, array_of, bounds_of, defaults, get_by_name, has, items, workspace};
use super::dialogs::{paths_of, picked};
use super::frame::Part;
use super::keys::mods_of;
use super::process::seconds;
use super::pump::{Why, wake_app};
use super::scroll::{LINE, MAY_COAST, Turned, is_over, pinch_scale, turned};
use super::state::{LooseScroll, POINTER, Shared, shared_of};
use super::typing::{add_typing, on_key};
use crate::geometry::Pair;
use crate::objc::{Flag, NsString, Obj, Receiver, Sel, class, msg, text_of};

/// The class of the app's delegate
pub const KEEPER: &std::ffi::CStr = c"OxbloodKeeper";

type Told = extern "C" fn(Obj, Sel, Obj);

/// The class of the views, made at its first use. Nil when macOS doesn't take it.
pub fn view_class() -> Obj {
    let made = class(VIEW);
    if !made.is_nil() {
        return made;
    }
    let Some(c) = NewClass::new(VIEW, c"NSView") else { return Obj::NIL };
    c.pointer(POINTER);
    // SAFETY: these are the types the headers have for the methods of NSView, NSResponder, NSWindowDelegate and
    // NSDraggingDestination, and for selectors of notifications, display links and menu items
    unsafe {
        for name in [c"isFlipped", c"acceptsFirstResponder", c"wantsUpdateLayer"] {
            c.method(name, yes as extern "C" fn(_, _) -> _);
        }
        c.method(c"makeBackingLayer", make_layer as extern "C" fn(_, _) -> _);
        for name in [
            c"mouseDown:",
            c"mouseUp:",
            c"mouseMoved:",
            c"mouseDragged:",
            c"mouseEntered:",
            c"mouseExited:",
            c"cursorUpdate:",
            c"rightMouseDown:",
            c"rightMouseUp:",
            c"rightMouseDragged:",
            c"otherMouseDown:",
            c"otherMouseUp:",
            c"otherMouseDragged:",
            c"scrollWheel:",
            c"magnifyWithEvent:",
            c"keyDown:",
            c"keyUp:",
        ] {
            c.method(name, input as Told);
        }
        for name in [c"viewDidChangeBackingProperties", c"viewDidChangeEffectiveAppearance"] {
            c.method(name, changed as extern "C" fn(_, _));
        }
        // Methods of the delegate and of notifications, whose argument isn't needed
        for name in [
            c"windowDidResize:",
            c"windowDidMove:",
            c"windowDidBecomeKey:",
            c"windowDidResignKey:",
            c"windowDidMiniaturize:",
            c"windowDidDeminiaturize:",
            c"windowDidEnterFullScreen:",
            c"windowDidExitFullScreen:",
            c"windowDidChangeOcclusionState:",
            c"windowDidChangeScreen:",
            c"oxbloodOptions:",
        ] {
            c.method(name, noted as Told);
        }
        c.method(c"windowShouldClose:", should_close as extern "C" fn(_, _, _) -> _);
        c.method(c"oxbloodTick:", tick as Told);
        c.method(c"oxbloodPick:", picked as Told);
        for name in [c"draggingEntered:", c"draggingUpdated:"] {
            c.method(name, drag as extern "C" fn(_, _, _) -> _);
        }
        c.method(c"performDragOperation:", dropped as extern "C" fn(_, _, _) -> _);
    }
    add_typing(&c);
    c.register()
}

/// The app's delegate, which only knows how to quit. Nil when macOS doesn't take it.
pub fn keeper_class() -> Obj {
    let Some(c) = NewClass::new(KEEPER, c"NSObject") else { return Obj::NIL };
    // SAFETY: these are the types NSApplicationDelegate has for it
    unsafe { c.method(c"applicationShouldTerminate:", should_quit as extern "C" fn(_, _, _) -> _) };
    c.register()
}

/// Compares the window with what the app was told last, and tells it the rest.
pub fn refresh(shared: &Shared) {
    let before = shared.state();
    let window = before.window;
    if window.is_nil() {
        return;
    }
    // SAFETY: the types are those of NSView, NSWindow and NSWorkspace. Window and view exist until they're nil here.
    let (inside, frame, scale, focused, minimized, visible, full, zoomed, reduced) = unsafe {
        (
            bounds_of(before.view, "bounds"),
            bounds_of(window, "frame"),
            msg!(window, c"backingScaleFactor", fn() -> f64) as f32,
            msg!(window, c"isKeyWindow", fn() -> Flag).is_yes(),
            msg!(window, c"isMiniaturized", fn() -> Flag).is_yes(),
            // NSWindowOcclusionStateVisible
            msg!(window, c"occlusionState", fn() -> u64) & 2 != 0,
            // NSWindowStyleMaskFullScreen
            msg!(window, c"styleMask", fn() -> u64) & 0x4000 != 0,
            msg!(window, c"isZoomed", fn() -> Flag).is_yes(),
            msg!(workspace(), c"accessibilityDisplayShouldReduceMotion", fn() -> Flag).is_yes(),
        )
    };
    let maximized = !full && zoomed;
    let dark = is_dark();
    let (w, h) = (inside.w as f32, inside.h as f32);
    shared.with(|s| {
        s.told = true;
        (s.w, s.h, s.scale) = (w, h, scale);
        s.focused = focused;
        s.visible = visible;
        s.was_visible |= visible;
        s.minimized = minimized;
        s.full = full;
        s.maximized = maximized;
        s.dark = dark;
        s.reduced = reduced;
        if !maximized && !full && !minimized {
            s.usual = frame;
        }
    });
    if !before.told || w != before.w || h != before.h || scale != before.scale {
        // SAFETY: the type is CALayer's, and the layer exists as long as the view
        unsafe { msg!(before.layer, c"setContentsScale:", fn(f64), scale.into()) };
        if w > 0.0 && h > 0.0 {
            shared.send(Event::Resize { w, h, scale });
        }
    }
    if !before.told || dark != before.dark {
        shared.send(Event::Dark(dark));
    }
    if !before.told || reduced != before.reduced {
        shared.send(Event::ReducedMotion(reduced));
    }
    if focused != before.focused {
        shared.send(Event::Focus(focused));
    }
    if visible != before.visible {
        shared.send(Event::Visible(visible));
    }
}

/// The system's theme. A window can have another one, see [`Window::look`](super::Window::look).
fn is_dark() -> bool {
    let dark = NsString::new("NSAppearanceNameDarkAqua");
    // SAFETY: the types are those of NSArray, NSAppearance and NSString
    unsafe {
        let names = array_of(NsString::new("NSAppearanceNameAqua").obj());
        let names = msg!(names, c"arrayByAddingObject:", fn(Obj) -> Obj, dark.obj());
        let appearance = msg!(app(), c"effectiveAppearance", fn() -> Obj);
        let best = msg!(appearance, c"bestMatchFromAppearancesWithNames:", fn(Obj) -> Obj, names);
        msg!(best, c"isEqualToString:", fn(Obj) -> Flag, dark.obj()).is_yes()
    }
}

// ---- Input ----

// NSEventType
pub const LEFT_DOWN: u64 = 1;
pub const LEFT_UP: u64 = 2;
const RIGHT_DOWN: u64 = 3;
const RIGHT_UP: u64 = 4;
pub const LEFT_DRAGGED: u64 = 6;
const EXITED: u64 = 9;
const KEY_DOWN: u64 = 10;
pub const KEY_UP: u64 = 11;
pub const APP_DEFINED: u64 = 15;
const CURSOR: u64 = 17;
const SCROLL: u64 = 22;
const OTHER_DOWN: u64 = 25;
const OTHER_UP: u64 = 26;
const MAGNIFY: u64 = 30;

fn on_input(shared: &Shared, view: Obj, event: Obj) {
    // SAFETY: the type is NSEvent's
    let kind = unsafe { msg!(event, c"type", fn() -> u64) };
    match kind {
        KEY_DOWN | KEY_UP => return on_key(shared, view, event, kind == KEY_DOWN),
        CURSOR => return show_cursor(shared),
        _ => {}
    }
    let s = shared.state();
    // From the window's lower left corner, which is also the view's
    // SAFETY: the type is NSEvent's
    let p = unsafe { msg!(event, c"locationInWindow", fn() -> Pair) };
    let at = vec2(p.x as f32, s.h - p.y as f32);
    let outside = at.x < 0.0 || at.y < 0.0 || at.x >= s.w || at.y >= s.h;
    match kind {
        LEFT_DOWN | RIGHT_DOWN | OTHER_DOWN => on_press(shared, event, kind, at),
        LEFT_UP | RIGHT_UP | OTHER_UP => {
            on_release(shared, event, kind, at);
            // The view isn't told that the pointer left while a button was down
            if outside {
                left(shared);
            }
        }
        EXITED => {
            // SAFETY: a class method of NSEvent with this type
            if unsafe { msg!(class(c"NSEvent"), c"pressedMouseButtons", fn() -> u64) } == 0 {
                left(shared);
            }
        }
        SCROLL => on_scroll(shared, event, at),
        MAGNIFY => {
            // SAFETY: the types are those of NSEvent
            let (phase, more) =
                unsafe { (msg!(event, c"phase", fn() -> u64), msg!(event, c"magnification", fn() -> f64) as f32) };
            let phase = if is_over(phase) { Phase::Ended } else { Phase::Moving };
            shared.send(Event::Pinch { at, scale: 1.0 + more, phase });
        }
        _ => {
            if !s.pointer_inside && !outside {
                shared.with(|s| s.pointer_inside = true);
                show_cursor(shared);
            }
            shared.send(Event::Move(at));
        }
    }
}

/// The pointer isn't over the window anymore.
pub fn left(shared: &Shared) {
    let hidden = shared.state().cursor_hidden;
    shared.with(|s| {
        s.pointer_inside = false;
        s.cursor_hidden = false;
    });
    if hidden {
        // SAFETY: a class method of NSCursor without arguments
        unsafe { msg!(class(c"NSCursor"), c"unhide", fn()) };
    }
    shared.send(Event::Leave);
}

fn button_of(shared: &Shared, event: Obj, kind: u64) -> MouseButton {
    match kind {
        LEFT_DOWN | LEFT_UP if shared.state().as_right => MouseButton::Right,
        LEFT_DOWN | LEFT_UP => MouseButton::Left,
        RIGHT_DOWN | RIGHT_UP => MouseButton::Right,
        // SAFETY: the type is NSEvent's
        _ => match unsafe { msg!(event, c"buttonNumber", fn() -> i64) } {
            0 => MouseButton::Left,
            1 => MouseButton::Right,
            2 => MouseButton::Middle,
            3 => MouseButton::Back,
            _ => MouseButton::Forward,
        },
    }
}

/// `NSEvent.modifierFlags`
///
/// # Safety
///
/// It has to be an NSEvent.
pub unsafe fn flags_of(event: Obj) -> u64 {
    // SAFETY: the type is NSEvent's
    unsafe { msg!(event, c"modifierFlags", fn() -> u64) }
}

fn on_press(shared: &Shared, event: Obj, kind: u64, at: Vec2) {
    // SAFETY: it's an event for the mouse
    let mods = mods_of(unsafe { flags_of(event) });
    // People with one button have Control for the other
    if kind == LEFT_DOWN {
        shared.with(|s| s.as_right = mods.ctrl);
    }
    let button = button_of(shared, event, kind);
    // SAFETY: the type is NSEvent's
    let clicks = unsafe { msg!(event, c"clickCount", fn() -> i64) } as u32;
    let s = shared.state();
    let part = if button == MouseButton::Left && s.own_bar { shared.part_at(at) } else { Part::Inside };
    shared.with(|s| s.bar_pressed = part);
    if part != Part::Bar {
        shared.send(Event::Down { at, button, clicks, mods });
    } else if clicks == 2 {
        bar_double_clicked(s.window);
    } else {
        // SAFETY: the type is NSWindow's, and it's the event that's being handled
        unsafe { msg!(s.window, c"performWindowDragWithEvent:", fn(Obj), event) };
    }
}

fn on_release(shared: &Shared, event: Obj, kind: u64, at: Vec2) {
    // SAFETY: it's an event for the mouse
    let mods = mods_of(unsafe { flags_of(event) });
    let button = button_of(shared, event, kind);
    let is_left = button == MouseButton::Left;
    let pressed = shared.state().bar_pressed;
    if is_left {
        shared.with(|s| s.bar_pressed = Part::Inside);
        if pressed == Part::Bar {
            return;
        }
    }
    shared.send(Event::Up { at, button, mods });
    // The app sees the presses for its looks, the window acts by itself
    if !is_left || shared.part_at(at) != pressed {
        return;
    }
    let window = shared.state().window;
    match pressed {
        // SAFETY: the types are those of NSWindow
        Part::Minimize => unsafe { msg!(window, c"miniaturize:", fn(Obj), Obj::NIL) },
        // SAFETY: as before
        Part::Maximize => unsafe { msg!(window, c"zoom:", fn(Obj), Obj::NIL) },
        Part::Close => shared.send(Event::Close),
        Part::Inside | Part::Bar => {}
    }
}

/// The user can choose in System Settings what this does.
fn bar_double_clicked(window: Obj) {
    // SAFETY: the types are those of NSUserDefaults and NSWindow
    unsafe {
        let name = NsString::new("AppleActionOnDoubleClick");
        match text_of(msg!(defaults(), c"stringForKey:", fn(Obj) -> Obj, name.obj())).as_str() {
            "None" => {}
            "Minimize" => msg!(window, c"miniaturize:", fn(Obj), Obj::NIL),
            _ => msg!(window, c"zoom:", fn(Obj), Obj::NIL),
        }
    }
}

fn on_scroll(shared: &Shared, event: Obj, at: Vec2) {
    // SAFETY: the types are those of NSEvent, for one that scrolls
    let (mods, precise, x, y, phase, momentum) = unsafe {
        (
            mods_of(flags_of(event)),
            msg!(event, c"hasPreciseScrollingDeltas", fn() -> Flag).is_yes(),
            msg!(event, c"scrollingDeltaX", fn() -> f64) as f32,
            msg!(event, c"scrollingDeltaY", fn() -> f64) as f32,
            msg!(event, c"phase", fn() -> u64),
            msg!(event, c"momentumPhase", fn() -> u64),
        )
    };
    if !precise && mods.ctrl {
        shared.send(Event::Pinch { at, scale: pinch_scale(y), phase: Phase::Notch });
        return;
    }
    let phase = match turned(precise, phase, momentum) {
        Turned::Now(phase) => phase,
        Turned::Maybe => {
            let ends = seconds() + MAY_COAST;
            shared.with(|s| s.scroll = Some(LooseScroll { ends, at }));
            return;
        }
        Turned::Not => return,
    };
    shared.with(|s| s.scroll = None);
    let line = if precise { 1.0 } else { LINE };
    // The contents follow these, so they go the other way than the view of them
    let (dx, dy) = ((0.0 - x) * line, (0.0 - y) * line);
    shared.send(Event::Wheel { at, dx, dy, precise, mods, phase });
}

/// Ends a scroll that didn't coast.
pub fn settle(shared: &Shared, now: f64) {
    let Some(LooseScroll { at, .. }) = shared.state().scroll.filter(|scroll| now >= scroll.ends) else { return };
    shared.with(|s| s.scroll = None);
    let mods = mods_of(0);
    shared.send(Event::Wheel { at, dx: 0.0, dy: 0.0, precise: true, mods, phase: Phase::Ended });
}

// ---- The pointer ----

pub fn show_cursor(shared: &Shared) {
    let s = shared.state();
    if !s.pointer_inside {
        return;
    }
    let cursors = class(c"NSCursor");
    let hide = s.cursor == Cursor::Hidden;
    if hide != s.cursor_hidden {
        shared.with(|s| s.cursor_hidden = hide);
        // They are counted
        // SAFETY: class methods of NSCursor without arguments
        unsafe { if hide { msg!(cursors, c"hide", fn()) } else { msg!(cursors, c"unhide", fn()) } }
    }
    // Those for corners have a method since macOS 15. The number is the corner, as `NSCursorFrameResizePosition` has it.
    let corner = |position: u64| {
        let both = 3;
        // SAFETY: these are the types of the class methods, and the first is there
        unsafe {
            if has(cursors, c"frameResizeCursorFromPosition:inDirections:") {
                msg!(cursors, c"frameResizeCursorFromPosition:inDirections:", fn(u64, u64) -> Obj, position, both)
            } else {
                msg!(cursors, c"crosshairCursor", fn() -> Obj)
            }
        }
    };
    let name = match s.cursor {
        Cursor::Hidden => return,
        Cursor::Default => c"arrowCursor",
        Cursor::Pointer => c"pointingHandCursor",
        Cursor::Text => c"IBeamCursor",
        Cursor::Move | Cursor::Grab => c"openHandCursor",
        Cursor::Grabbing => c"closedHandCursor",
        Cursor::NotAllowed => c"operationNotAllowedCursor",
        Cursor::Crosshair => c"crosshairCursor",
        Cursor::ResizeX => c"resizeLeftRightCursor",
        Cursor::ResizeY => c"resizeUpDownCursor",
        Cursor::ResizeNwse => return set_cursor(corner(3)),
        Cursor::ResizeNesw => return set_cursor(corner(9)),
    };
    // SAFETY: these are class methods of NSCursor that return one
    set_cursor(unsafe { get_by_name(cursors, name) });
}

fn set_cursor(cursor: Obj) {
    // SAFETY: it's an NSCursor
    unsafe { msg!(cursor, c"set", fn()) }
}

// ---- The methods ----

extern "C" fn yes(_: Obj, _: Sel) -> bool {
    true
}

extern "C" fn make_layer(_: Obj, _: Sel) -> Obj {
    // SAFETY: a class method of CALayer with this type
    unsafe { msg!(class(c"CAMetalLayer"), c"layer", fn() -> Obj) }
}

extern "C" fn input(view: Obj, _: Sel, event: Obj) {
    if let Some(shared) = shared_of(view) {
        on_input(&shared, view, event);
    }
}

extern "C" fn changed(view: Obj, _: Sel) {
    if let Some(shared) = shared_of(view) {
        refresh(&shared);
    }
}

extern "C" fn noted(view: Obj, name: Sel, _: Obj) {
    changed(view, name);
}

/// The app decides whether it closes.
extern "C" fn should_close(view: Obj, _: Sel, _window: Obj) -> bool {
    if let Some(shared) = shared_of(view) {
        shared.send(Event::Close);
    }
    false
}

/// Quitting closes all windows, and with the last of them the app ends by itself.
extern "C" fn should_quit(_: Obj, _: Sel, application: Obj) -> u64 {
    // SAFETY: the types are those of NSApplication and NSWindow, and nothing here changes the array
    unsafe {
        for window in items(msg!(application, c"windows", fn() -> Obj)) {
            if let Some(shared) = shared_of(msg!(window, c"contentView", fn() -> Obj)) {
                shared.send(Event::Close);
            }
        }
    }
    // So that waiting ends
    wake_app(app(), Why::Poked);
    // NSTerminateCancel
    0
}

/// The screen refreshes.
extern "C" fn tick(view: Obj, _: Sel, link: Obj) {
    let Some(shared) = shared_of(view) else { return };
    let wanted = shared.state().tick_wanted;
    shared.with(|s| {
        s.ticked = true;
        s.tick_wanted = false;
    });
    if wanted {
        wake_app(app(), Why::Ticked);
    } else {
        // Nobody waited since the last one, so it can sleep
        // SAFETY: the type is CADisplayLink's
        unsafe { msg!(link, c"setPaused:", fn(bool), true) };
    }
}

extern "C" fn drag(_: Obj, _: Sel, _info: Obj) -> u64 {
    // NSDragOperationCopy
    1
}

extern "C" fn dropped(view: Obj, _: Sel, info: Obj) -> bool {
    let Some(shared) = shared_of(view) else { return false };
    // SAFETY: the types are those of NSDraggingInfo and NSPasteboard, and the array has only NSURLs
    let (paths, p) = unsafe {
        let clipboard = msg!(info, c"draggingPasteboard", fn() -> Obj);
        let kinds = array_of(class(c"NSURL"));
        let urls = msg!(clipboard, c"readObjectsForClasses:options:", fn(Obj, Obj) -> Obj, kinds, Obj::NIL);
        (paths_of(items(urls)), msg!(info, c"draggingLocation", fn() -> Pair))
    };
    if paths.is_empty() {
        return false;
    }
    shared.send(Event::Drop { at: vec2(p.x as f32, shared.state().h - p.y as f32), paths });
    true
}
