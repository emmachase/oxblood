//! Keys, text and input methods. The view is an NSTextInputClient without a text of its own: input methods see an empty
//! one, so what needs the text around the caret, like the menu of accents for a held key, isn't there.

use oxblood_core::Event;

use super::api::{NOT_FOUND, NewClass, Span, array_of};
use super::keys::{key_of, mods_of};
use super::queue::{composed, typed};
use super::state::{Marked, Shared, shared_of};
use super::view::flags_of;
use crate::geometry::{Bounds, Pair};
use crate::objc::{Flag, Obj, Sel, class, msg, text_of};

pub fn add_typing(c: &NewClass) {
    c.protocol(c"NSTextInputClient");
    // SAFETY: these are the types of the protocol's methods
    unsafe {
        c.method(c"insertText:replacementRange:", insert as extern "C" fn(_, _, _, _));
        c.method(c"setMarkedText:selectedRange:replacementRange:", mark as extern "C" fn(_, _, _, _, _));
        c.method(c"unmarkText", unmark as extern "C" fn(_, _));
        c.method(c"selectedRange", selected as extern "C" fn(_, _) -> _);
        c.method(c"markedRange", marked as extern "C" fn(_, _) -> _);
        c.method(c"hasMarkedText", has_marked as extern "C" fn(_, _) -> _);
        c.method(c"attributedSubstringForProposedRange:actualRange:", no_text as extern "C" fn(_, _, _, _) -> _);
        c.method(c"validAttributesForMarkedText", attributes as extern "C" fn(_, _) -> _);
        c.method(c"firstRectForCharacterRange:actualRange:", caret as extern "C" fn(_, _, _, _) -> _);
        c.method(c"characterIndexForPoint:", index as extern "C" fn(_, _, _) -> _);
        c.method(c"doCommandBySelector:", command as extern "C" fn(_, _, _));
    }
}

/// A key and then the text it types, as on other systems. A key that an input method takes isn't told to the app.
pub fn on_key(shared: &Shared, view: Obj, event: Obj, down: bool) {
    // SAFETY: the types are those of NSEvent, for a key
    let (mods, code, plain) = unsafe {
        let plain = text_of(msg!(event, c"charactersByApplyingModifiers:", fn(u64) -> Obj, 0));
        (mods_of(flags_of(event)), msg!(event, c"keyCode", fn() -> u16), plain.chars().next().unwrap_or_default())
    };
    let key = key_of(plain, code & 0xff);
    if !down {
        shared.send(Event::KeyUp { key, mods });
        return;
    }
    // SAFETY: the type is NSEvent's, for a key that goes down
    let repeat = unsafe { msg!(event, c"isARepeat", fn() -> Flag) }.is_yes();
    let was_composing = shared.is_composing();
    let at = shared.send_for_now(Event::KeyDown { key, mods, repeat });
    if shared.state().typing {
        // With Command it's a shortcut, never text
        if !mods.super_key {
            // SAFETY: the type is NSResponder's. It calls the methods below.
            unsafe { msg!(view, c"interpretKeyEvents:", fn(Obj), array_of(event)) };
        }
        if let Some(at) = at
            && (was_composing || shared.is_composing())
        {
            shared.take_back(at);
        }
    } else if !mods.super_key && !mods.ctrl {
        // SAFETY: the type is NSEvent's, for a key
        shared.send_or_wake(typed(&unsafe { text_of(msg!(event, c"characters", fn() -> Obj)) }));
    }
}

/// What an input method gives is a string, or one with attributes.
fn plain_string(text: Obj) -> Obj {
    // SAFETY: every object has the first method, and an NSAttributedString the second
    unsafe {
        if msg!(text, c"isKindOfClass:", fn(Obj) -> Flag, class(c"NSAttributedString")).is_yes() {
            msg!(text, c"string", fn() -> Obj)
        } else {
            text
        }
    }
}

/// Ends a composition. The text itself, if it's kept, comes after this.
pub fn end_marked(shared: &Shared) {
    if shared.marked.take().is_some() {
        shared.send(composed(String::new(), 0));
    }
}

extern "C" fn insert(view: Obj, _: Sel, text: Obj, _replace: Span) {
    let Some(shared) = shared_of(view) else { return };
    end_marked(&shared);
    // SAFETY: it's a string
    shared.send_or_wake(typed(&unsafe { text_of(plain_string(text)) }));
}

extern "C" fn mark(view: Obj, _: Sel, text: Obj, selected: Span, _replace: Span) {
    let Some(shared) = shared_of(view) else { return };
    let string = plain_string(text);
    // SAFETY: it's a string, and the type is NSString's
    let (text, length) = unsafe { (text_of(string), msg!(string, c"length", fn() -> u64)) };
    if length == 0 {
        end_marked(&shared);
        return;
    }
    let caret = selected.at + selected.count;
    shared.marked.replace(Some(Marked { text: text.clone(), length, caret }));
    shared.send(composed(text, caret));
}

/// What was composed stays as it is.
extern "C" fn unmark(view: Obj, _: Sel) {
    let Some(shared) = shared_of(view) else { return };
    let text = shared.marked.borrow_mut().as_mut().map(|marked| std::mem::take(&mut marked.text));
    if let Some(text) = text {
        end_marked(&shared);
        shared.send_or_wake(typed(&text));
    }
}

extern "C" fn selected(view: Obj, _: Sel) -> Span {
    let Some(shared) = shared_of(view) else { return Span::default() };
    let at = shared.marked.borrow().as_ref().map_or(0, |marked| marked.caret);
    Span { at, count: 0 }
}

extern "C" fn marked(view: Obj, _: Sel) -> Span {
    let length = shared_of(view).and_then(|shared| shared.marked.borrow().as_ref().map(|marked| marked.length));
    match length {
        Some(count) => Span { at: 0, count },
        None => Span { at: NOT_FOUND, count: 0 },
    }
}

extern "C" fn has_marked(view: Obj, _: Sel) -> bool {
    shared_of(view).is_some_and(|shared| shared.is_composing())
}

extern "C" fn no_text(_: Obj, _: Sel, _range: Span, _actual: *mut Span) -> Obj {
    Obj::NIL
}

extern "C" fn attributes(_: Obj, _: Sel) -> Obj {
    // SAFETY: a class method of NSArray with this type
    unsafe { msg!(class(c"NSArray"), c"array", fn() -> Obj) }
}

/// Where the caret is on the desktop, for the input method's list.
extern "C" fn caret(view: Obj, _: Sel, _range: Span, _actual: *mut Span) -> Bounds {
    let Some(shared) = shared_of(view) else { return Bounds::default() };
    let s = shared.state();
    let corner = Pair { x: s.caret.x, y: f64::from(s.h) - s.caret.y - s.caret.h };
    // SAFETY: the types are those of NSWindow
    let on_screen = unsafe { msg!(s.window, c"convertPointToScreen:", fn(Pair) -> Pair, corner) };
    Bounds { x: on_screen.x, y: on_screen.y, ..s.caret }
}

extern "C" fn index(_: Obj, _: Sel, _at: Pair) -> u64 {
    NOT_FOUND
}

/// Keys that do something instead of typing. The tree has them as keys already, and without this AppKit beeps.
extern "C" fn command(_: Obj, _: Sel, _what: Sel) {}
