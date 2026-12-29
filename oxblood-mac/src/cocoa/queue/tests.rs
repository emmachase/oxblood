use oxblood_core::{Key, Mods, MouseButton, Phase, Vec2, vec2};

use super::*;

fn key(key: Key) -> Option<Event> {
    Some(Event::KeyDown { key, mods: Mods::DEFAULT, repeat: false })
}

fn wheel(dy: f32, phase: Phase) -> Option<Event> {
    Some(Event::Wheel { at: Vec2::default(), dx: 0.0, dy, precise: true, mods: Mods::DEFAULT, phase })
}

#[test]
fn events_come_out_in_their_order_and_moves_become_one() {
    let mut queue = Queue::new();
    for x in [1.0, 2.0, 3.0] {
        assert!(queue.push(Some(Event::Move(vec2(x, 0.0)))));
    }
    let down = Event::Down { at: Vec2::default(), button: MouseButton::Left, clicks: 1, mods: Mods::DEFAULT };
    assert!(queue.push(Some(down)));
    assert!(queue.push(wheel(5.0, Phase::Moving)));
    assert!(queue.push(wheel(7.0, Phase::Moving)));
    // Another phase stays apart
    assert!(queue.push(wheel(9.0, Phase::Coasting)));
    assert_eq!(queue.events.len(), 4);
    let read = queue.take();
    assert!(matches!(
        read[..],
        [
            Event::Move(Vec2 { x: 3.0, .. }),
            Event::Down { .. },
            Event::Wheel { dy: 12.0, phase: Phase::Moving, .. },
            Event::Wheel { dy: 9.0, phase: Phase::Coasting, .. },
        ]
    ));
    assert!(queue.is_empty());
}

#[test]
fn a_full_queue_still_takes_what_must_not_get_lost() {
    let mut queue = Queue::new();
    let taken = (0..MOST).filter(|_| queue.push(key(Key::A))).count();
    assert_eq!(taken, MOST - KEPT_FREE);
    assert!(queue.push(Some(Event::Close)));
    assert_eq!(queue.events.len(), taken + 1);
}

#[test]
fn a_key_that_an_input_method_took_is_nothing() {
    let mut queue = Queue::new();
    assert_eq!(queue.newest(), None);
    assert!(queue.push(key(Key::A)));
    queue.take_back(queue.newest().expect("there's one"));
    // It's still there to wake the app
    assert_eq!(queue.events.len(), 1);
    assert!(queue.take().is_empty());
}

#[test]
fn words_become_events() {
    assert!(typed("\r").is_none());
    assert!(matches!(typed("\u{e9}"), Some(Event::Text(t)) if t == "\u{e9}"));
    // The caret after a letter outside of the first 65536, which is two units and four bytes, and one of three bytes
    assert!(matches!(composed("\u{20000}\u{4f60}a".into(), 3), Event::Compose { caret: 7, .. }));
    assert!(matches!(pasted("a\r\nb\rc"), Event::Paste(p) if p == "a\nb\nc"));
}

#[test]
fn answers_have_their_key() {
    let all = || vec!["/a".to_owned(), "/b".to_owned()];
    let paths = chosen("open".into(), all());
    assert!(matches!(paths, Event::Answer { key, answer: Answer::Paths(p) } if key == "open" && p == all()));
    let none = chosen("open".into(), Vec::new());
    assert!(matches!(none, Event::Answer { key, answer: Answer::Cancelled } if key == "open"));
    let nameless = chosen(String::new(), all());
    assert!(matches!(nameless, Event::Answer { key, answer: Answer::Paths(_) } if key.is_empty()));
}
