//! These need macOS and somebody logged in. The windows never take the focus. They do nothing when tests run on another
//! thread than the first, and then the sample has to do.

use oxblood_core::Event;

use super::window::on_first_thread;
use super::*;
use crate::objc::{Flag, Obj, msg};

fn sizes(events: Vec<Event>) -> Vec<(f32, f32, f32)> {
    let size = |e| if let Event::Resize { w, h, scale } = e { Some((w, h, scale)) } else { None };
    events.into_iter().filter_map(size).collect()
}

#[test]
fn a_window_opens_has_a_size_hears_a_wake_and_closes_on_macos() {
    if !on_first_thread() {
        return;
    }
    let w = Window::open(Options { title: "Test".into(), w: 320.0, h: 200.0, ..Options::default() }).expect("it opens");
    // SAFETY: the type is CALayer's
    assert!(unsafe { msg!(Obj(w.layer()), c"isOpaque", fn() -> Flag) }.is_yes());
    let (width, height, scale) = *sizes(w.events()).last().expect("it has a size");
    assert_eq!((width, height), (320.0, 200.0));
    assert!(scale >= 1.0);
    w.resize(400.0, 240.0);
    let (width, height, _) = *sizes(w.events()).last().expect("it has another size");
    assert_eq!((width, height), (400.0, 240.0));
    // Sleeping takes as long as it was told to
    let start = seconds();
    while wait([&w], 0.2) == Woke::Events {
        w.events();
    }
    assert!(seconds() - start < 1.0);
    w.waker().wake();
    let start = seconds();
    while wait([&w], 5.0) != Woke::Poked && seconds() - start < 5.0 {
        w.events();
    }
    assert!(seconds() - start < 1.0);
}

#[test]
fn a_screens_refresh_comes_on_macos_14_and_later() {
    if !on_first_thread() {
        return;
    }
    let w = Window::open(Options { w: 200.0, h: 100.0, ..Options::default() }).expect("it opens");
    w.show(Show::Quiet);
    if !w.shared.state().link.is_nil() {
        assert!(w.wait_for_refresh(2.0));
    }
}

#[test]
fn methods_are_described_with_the_types_of_their_functions() {
    use super::api::{Method, Span};
    use crate::geometry::{Bounds, Pair};
    use crate::objc::Sel;

    fn types<F: Method>(_: F) -> String {
        F::types().into_string().expect("types are ASCII")
    }
    extern "C" fn plain(_: Obj, _: Sel) {}
    extern "C" fn mark(_: Obj, _: Sel, _: Obj, _: Span, _: Span) {}
    extern "C" fn caret(_: Obj, _: Sel, _: Span, _: *mut Span) -> Bounds {
        Bounds::default()
    }
    extern "C" fn index(_: Obj, _: Sel, _: Pair) -> u64 {
        0
    }
    assert_eq!(types(plain as extern "C" fn(_, _)), "v@:");
    assert_eq!(types(mark as extern "C" fn(_, _, _, _, _)), "v@:@{_NSRange=QQ}{_NSRange=QQ}");
    assert_eq!(
        types(caret as extern "C" fn(_, _, _, _) -> _),
        "{CGRect={CGPoint=dd}{CGSize=dd}}@:{_NSRange=QQ}^{_NSRange=QQ}"
    );
    assert_eq!(types(index as extern "C" fn(_, _, _) -> _), "Q@:{CGPoint=dd}");
}
