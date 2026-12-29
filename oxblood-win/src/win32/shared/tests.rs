use oxblood_core::{Key, Mods, MouseButton, Phase, vec2};

use super::super::sys::WaitForSingleObject;
use super::*;

const NO_MODS: Mods = Mods::DEFAULT;

fn next(shared: &Shared) -> Option<Event> {
    match shared.lock().events.pop()? {
        Said::Event(event) => Some(event),
        Said::Drag => panic!("nobody drags here"),
    }
}

fn wheel(dy: f32, ctrl: bool) -> Said {
    let mods = Mods { ctrl, ..NO_MODS };
    Said::Event(Event::Wheel { at: vec2(0.0, 0.0), dx: 0.0, dy, precise: false, mods, phase: Phase::Notch })
}

#[test]
fn a_ring_keeps_its_order_around_the_end_and_says_when_its_full() {
    let mut ring = Queue::new(4);
    for i in 0..3 {
        assert!(ring.push(i));
    }
    assert_eq!((ring.pop(), ring.pop()), (Some(0), Some(1)));
    for i in 3..6 {
        assert!(ring.push(i));
    }
    assert!(!ring.push(6));
    for i in 2..6 {
        assert_eq!(ring.pop(), Some(i));
    }
    assert_eq!(ring.pop(), None);
}

#[test]
fn moves_that_werent_seen_become_one_and_wheels_add_up() {
    let shared = Shared::new(None).unwrap();
    let move_to = |x| Said::Event(Event::Move(vec2(x, 0.0)));
    shared.say(move_to(1.0));
    shared.say(move_to(2.0));
    let at = vec2(0.0, 0.0);
    shared.say(Said::Event(Event::Down { at, button: MouseButton::Left, clicks: 1, mods: NO_MODS }));
    shared.say(move_to(3.0));
    shared.say(wheel(100.0, false));
    shared.say(wheel(50.0, false));
    shared.say(wheel(1.0, true));
    assert!(matches!(next(&shared), Some(Event::Move(at)) if at.x == 2.0));
    assert!(matches!(next(&shared), Some(Event::Down { .. })));
    assert!(matches!(next(&shared), Some(Event::Move(at)) if at.x == 3.0));
    assert!(matches!(next(&shared), Some(Event::Wheel { dy: 150.0, .. })));
    assert!(matches!(next(&shared), Some(Event::Wheel { dy: 1.0, .. })));
    assert!(next(&shared).is_none());
}

#[test]
fn an_app_that_hangs_loses_keys_but_no_releases() {
    let shared = Shared::new(None).unwrap();
    for _ in 0..3000 {
        shared.say(Said::Event(Event::KeyDown { key: Key::A, mods: NO_MODS, repeat: true }));
    }
    assert_eq!(shared.lock().events.len(), EVENTS - KEPT_FREE);
    shared.say(Said::Event(Event::Up { at: vec2(0.0, 0.0), button: MouseButton::Right, mods: NO_MODS }));
    shared.say(Said::Event(Event::Close));
    assert_eq!(shared.lock().events.len(), EVENTS - KEPT_FREE + 2);
}

/// 50000 events with rising numbers, never more than fit.
#[test]
fn events_from_another_thread_arrive_complete_and_in_order() {
    let shared = Shared::new(None).unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            for i in 0..50000u32 {
                while shared.lock().events.len() > 1500 {
                    thread::yield_now();
                }
                shared.answer(i.to_string(), Answer::Item(i ^ 0x5555));
            }
        });
        let mut count = 0u32;
        while count < 50000 {
            match next(&shared) {
                Some(Event::Answer { key, answer: Answer::Item(n) }) => {
                    assert_eq!((key, n), (count.to_string(), count ^ 0x5555));
                    count += 1;
                }
                Some(other) => panic!("{other:?}"),
                // SAFETY: the event is open for as long as `shared`
                None => assert_eq!(unsafe { WaitForSingleObject(shared.event.raw(), 5000) }, 0),
            }
        }
    });
}
