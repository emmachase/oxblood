use std::ptr;
use std::thread;

use oxblood_core::{Cursor, Key, MouseButton};

use super::cursor::shape_of;
use super::input::{edge_at, glide_step, speed_after, zoom_of};
use super::keys::{BY_CODE, is_typed, key_of};
use super::process::words_of;
use super::protocols::protocols;
use super::wire::Client;
use super::*;

#[test]
fn waylands_protocol_tables_have_what_the_code_counts_on() {
    let list = protocols();
    assert_eq!(list.len(), 18);
    // The numbers that Window sends are places in these lists
    assert_eq!((list[1].name, list[1].requests[4].name), ("xdg_surface", "ack_configure"));
    assert_eq!((list[2].name, list[2].version, list[2].requests.len()), ("xdg_toplevel", 6, 14));
    assert_eq!((list[2].requests[13].name, list[2].requests[13].signature), ("set_minimized", ""));
    assert_eq!((list[2].events[0].signature, list[3].events.len()), ("iia", 0));
}

#[test]
fn keys_go_by_the_layout_and_by_place_where_it_has_no_latin_letters() {
    let key = |plain: char, now: char, code| key_of(plain.into(), now.into(), code);
    // The key right of T, which types z on a German keyboard and y on an American one
    assert_eq!(key('z', 'z', 21), Key::Z);
    assert_eq!(key('y', 'y', 21), Key::Y);
    // Russian, where the same key types a letter outside of ASCII
    assert_eq!(key_of(0x6ce, 0x6ce, 21), Key::Y);
    // French digits need Shift, but the key is the digit's
    assert_eq!(key('&', '1', 2), Key::D1);
    assert_eq!(key_of(0xff51, 0xff51, 105), Key::Left);
    // 4 on the number pad, without and with Num Lock
    assert_eq!(key_of(0xff96, 0xff96, 75), Key::Left);
    assert_eq!(key_of(0xff96, 0xffb4, 75), Key::D4);
    assert_eq!(key_of(0xffc9, 0xffc9, 88), Key::F12);
    assert_eq!(key_of(0xffc8, 0xffc8, 87), Key::F11);
    assert_eq!(key_of(0xffe1, 0xffe1, 42), Key::Unknown);
    assert_eq!(key_of(0, 0, 500), Key::Unknown);
    assert_eq!((BY_CODE[57], BY_CODE[44], BY_CODE[53], BY_CODE[68]), (Key::Space, Key::Z, Key::Slash, Key::F10));
}

#[test]
fn ctrls_control_characters_arent_text() {
    assert!(is_typed("a") && is_typed("\u{e9}") && is_typed(" "));
    assert!(!is_typed("\u{16}") && !is_typed("\u{7f}") && !is_typed(""));
}

#[test]
fn edges_are_where_a_press_resizes() {
    let size = vec2(300.0, 200.0);
    assert_eq!(edge_at(vec2(100.0, 100.0), size), 0);
    assert_eq!(edge_at(vec2(2.0, 100.0), size), 4);
    assert_eq!(edge_at(vec2(299.0, 100.0), size), 8);
    assert_eq!(edge_at(vec2(0.0, 0.0), size), 5);
    assert_eq!(edge_at(vec2(299.0, 199.0), size), 10);
    assert_eq!(shape_of(Cursor::Default, 5), 29);
    assert_eq!(shape_of(Cursor::Default, 6), 28);
    assert_eq!(shape_of(Cursor::Text, 0), 9);
}

#[test]
fn half_pixels_are_rounded_up() {
    // 101 x 1.5 is 151.5
    assert_eq!(to_pixels(101.0, 1.5), 152);
    assert_eq!(to_pixels(100.0, 1.25), 125);
    assert_eq!(to_pixels(0.1, 1.0), 1);
}

#[test]
fn a_touchpad_runs_out_in_the_same_way_at_any_rate() {
    let whole = glide_step(vec2(0.0, 1000.0), 0.1);
    let half = glide_step(vec2(0.0, 1000.0), 0.05);
    let rest = glide_step(half.1, 0.05);
    assert!((whole.0.y - (half.0.y + rest.0.y)).abs() < 0.01 && (whole.1.y - rest.1.y).abs() < 0.01);
    // Forever, it goes speed x 0.325 s
    assert!((glide_step(vec2(0.0, 1000.0), 100.0).0.y - 325.0).abs() < 0.01);
    // 10 points in 10 ms are 1000 a second, of which two fifths count
    assert!((speed_after(Vec2::DEFAULT, vec2(0.0, 10.0), 0.01).y - 400.0).abs() < 0.01);
    assert_eq!(speed_after(vec2(0.0, 900.0), vec2(0.0, 10.0), 0.5).y, 0.0);
    // A notch up zooms in by a tenth
    assert!((zoom_of(-48.0) - 1.1).abs() < 0.0001);
    assert_eq!(zoom_of(0.0), 1.0);
}

#[test]
fn moves_right_after_each_other_become_one() {
    let mut events =
        vec![Event::Move(vec2(1.0, 1.0)), Event::Move(vec2(2.0, 2.0)), Event::Leave, Event::Move(vec2(3.0, 3.0))];
    join_moves(&mut events);
    assert_eq!(events.len(), 3);
    assert!(matches!(events[0], Event::Move(p) if p.x == 2.0) && matches!(events[1], Event::Leave));
}

#[test]
fn files_come_out_of_a_list_of_addresses() {
    let list = "# comment\r\nfile:///home/me/a%20b.txt\r\nfile://computer/%C3%BC\r\nhttp://x.y/z\r\nfile://\r\n";
    assert_eq!(file_paths(list), ["/home/me/a b.txt", "/\u{fc}"]);
}

#[test]
fn another_thread_wakes_a_wait() {
    let waker = Waker(Arc::new(sys::wake_counter().unwrap().into()));
    let mut fds = [PollFd { fd: waker.0.as_raw_fd(), events: 1, revents: 0 }];
    sleep_on(&mut fds, 0.0);
    assert_eq!(fds[0].revents, 0);
    let other = waker.clone();
    let thread = thread::spawn(move || other.wake());
    sleep_on(&mut fds, 2.0);
    assert_eq!(fds[0].revents, 1);
    thread.join().unwrap();
}

#[test]
fn a_command_line_is_words_that_end_with_a_zero() {
    assert_eq!(words_of(b"./app\0--drive\0\0two words\0"), ["./app", "--drive", "", "two words"]);
    assert!(words_of(&[]).is_empty());
}

/// One that isn't connected to anything.
fn unconnected() -> Window {
    unsafe extern "C" fn nothing(_: Id) {}
    unsafe extern "C" fn zero(_: Id) -> i32 {
        0
    }
    let client = Client {
        library: Library::open(c"libc.so.6").unwrap(),
        marshal: {
            unsafe extern "C" fn f(
                _: Id,
                _: u32,
                _: *const wire::Interface,
                _: u32,
                _: u32,
                _: *mut wire::Argument<'_>,
            ) -> Id {
                ptr::null_mut()
            }
            f
        },
        destroy: nothing,
        version: {
            unsafe extern "C" fn f(_: Id) -> u32 {
                0
            }
            f
        },
        add_dispatcher: {
            unsafe extern "C" fn f(_: Id, _: wire::Dispatcher, _: *const c_void, _: *mut c_void) -> i32 {
                0
            }
            f
        },
        dispatch_pending: zero,
        prepare_read: zero,
        read_events: zero,
        cancel_read: nothing,
        flush: zero,
        roundtrip: zero,
        disconnect: nothing,
    };
    let wire = Wire::new(client, ptr::null_mut(), -1);
    let options = Options { w: 300.0, h: 200.0, ..Options::default() };
    let mut window = Window::new(wire, sys::wake_counter().unwrap().into(), Keyboard::new(None), options);
    window.configured = true;
    window
}

#[test]
fn a_window_that_was_maximized_goes_back_to_its_own_size_when_the_compositor_doesnt_know_it() {
    let mut w = unconnected();
    w.resize(vec2(320.0, 210.0));
    w.maximized = true;
    w.next_w = 1920;
    w.next_h = 1080;
    w.take_configure(1);
    assert_eq!(w.size, vec2(1920.0, 1080.0));
    // Another one while it's maximized changes nothing about that
    w.take_configure(2);
    w.maximized = false;
    w.next_w = 0;
    w.next_h = 0;
    w.take_configure(3);
    assert_eq!(w.size, vec2(320.0, 210.0));
    // And in general 0 leaves it as it is
    w.resize(vec2(400.0, 300.0));
    w.take_configure(4);
    assert_eq!(w.size, vec2(400.0, 300.0));
}

#[test]
fn a_press_that_the_compositor_takes_away_hits_nothing() {
    let mut w = unconnected();
    w.mouse.pos = vec2(50.0, 60.0);
    w.mouse.held.push(0x110);
    w.pointer_left();
    let events = w.take_events();
    assert_eq!(events.len(), 2);
    assert!(matches!(events[0], Event::Leave));
    let Event::Up { at, button, .. } = events[1] else { panic!("{events:?}") };
    assert_eq!((at, button), (vec2(-1.0, -1.0), MouseButton::Left));
}

#[test]
fn keys_stop_repeating_when_the_compositor_turns_that_off() {
    let mut w = unconnected();
    w.keys.repeat_at = 5.0;
    w.keys.set_repeat(0, 600);
    assert_eq!(w.next_due(), FOREVER);
    w.keys.repeat_at = 5.0;
    w.keys.set_repeat(25, 600);
    assert_eq!((w.next_due(), w.keys.rate, w.keys.delay), (5.0, 0.04, 0.6));
}
