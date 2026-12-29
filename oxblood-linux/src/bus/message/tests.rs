use super::*;

#[test]
fn a_call_is_written_as_the_specification_says() {
    let bus = "org.freedesktop.DBus";
    let route = Route { path: "/org/freedesktop/DBus", interface: bus, member: "Hello", to: bus, ..Route::EMPTY };
    let bytes = write_message(CALL, 1, 0, route, "", &Writer::new());
    // Fields of 30 + 2, 29 + 3, 14 + 2 and 29 bytes, filled up to 112
    assert_eq!(bytes.len(), 128);
    assert_eq!(&bytes[0..16], b"l\x01\x00\x01\x00\x00\x00\x00\x01\x00\x00\x00\x6d\x00\x00\x00");
    assert_eq!(&bytes[16..48], b"\x01\x01o\x00\x15\x00\x00\x00/org/freedesktop/DBus\x00\x00\x00");
    assert_eq!(&bytes[80..96], b"\x03\x01s\x00\x05\x00\x00\x00Hello\x00\x00\x00");
    assert_eq!(&bytes[96..104], b"\x06\x01s\x00\x14\x00\x00\x00");
    assert_eq!(message_size(&bytes[0..16]), Some(128));
}

#[test]
fn a_message_comes_back_as_it_was() {
    let mut w = Writer::new();
    w.text("gr\u{fc}n");
    w.int(-7);
    let bytes = write_message(ERROR, 5, 77, Route { error: "a.b.C", to: ":1.2", ..Route::EMPTY }, "si", &w);
    let mut m = read_message(&bytes);
    assert_eq!((m.kind, m.reply_to, m.serial), (ERROR, 77, 5));
    assert!(m.is_silent());
    assert_eq!(m.field(F_ERROR), "a.b.C");
    assert_eq!(m.field(F_SIGNATURE), "si");
    assert_eq!(m.field(F_PATH), "");
    assert_eq!(m.field(F_TO), ":1.2");
    assert_eq!(m.body.text(), "gr\u{fc}n");
    assert_eq!(m.body.int(), -7);
    assert!(!m.body.broken);
    // Nothing is left
    assert_eq!(m.body.byte(), 0);
    assert!(m.body.broken);
    assert_eq!(message_size(&bytes[0..16]), Some(bytes.len()));
}

#[test]
fn values_are_at_multiples_of_their_size() {
    let mut w = Writer::new();
    w.byte(1);
    w.uint(2);
    let list = w.open(8);
    w.entry("ab", "b");
    w.flag(true);
    w.close(list);
    // 1 and three zeros, 2, the size, four zeros, then 4 + 3, 1 + 1 + 1, two zeros and the flag
    assert_eq!(&w.bytes[0..12], b"\x01\x00\x00\x00\x02\x00\x00\x00\x10\x00\x00\x00");
    assert_eq!(&w.bytes[12..], b"\x00\x00\x00\x00\x02\x00\x00\x00ab\x00\x01b\x00\x00\x00\x01\x00\x00\x00");
    let mut r = Reader::new(&w.bytes);
    assert_eq!((r.byte(), r.uint()), (1, 2));
    let end = r.open(8);
    assert!(r.more(end));
    r.align(8);
    assert_eq!(r.text(), "ab");
    assert!(r.holds("b") && r.flag() && !r.more(end) && !r.broken);
}

#[test]
fn values_nobody_wants_are_passed_over() {
    let mut w = Writer::new();
    // a(sa(us)) with one kind of file, a v with an ay in it, a v with (ddd), an empty a{sv} and the text behind them
    let all = w.open(8);
    w.align(8);
    w.text("Pictures");
    let inner = w.open(8);
    for ending in ["*.png", "*.jpg"] {
        w.align(8);
        w.uint(0);
        w.text(ending);
    }
    w.close(inner);
    w.close(all);
    w.kind("ay");
    let bytes = w.open(1);
    for &b in b"abc" {
        w.byte(b);
    }
    w.close(bytes);
    w.kind("(ddd)");
    w.align(8);
    w.bytes.extend([0; 24]);
    let none = w.open(8);
    w.close(none);
    w.text("end");
    let mut r = Reader::new(&w.bytes);
    r.skip("a(sa(us))vva{sv}");
    assert_eq!(r.text(), "end");
    assert!(!r.broken);
}

#[test]
fn whats_cut_off_or_wrong_ends_in_nothing_instead_of_a_crash() {
    let mut r = Reader::new(b"\xff\xff\xff\xff");
    assert_eq!(r.text(), "");
    assert!(r.broken);
    assert_eq!(r.uint(), 0);
    let mut list = Reader::new(b"\x10\x00\x00\x00ab");
    let end = list.open(1);
    assert!(!list.more(end) && list.broken);
    let mut unknown = Reader::new(b"\x01!\x00");
    assert!(!unknown.holds("s") && unknown.broken);
    assert_eq!(message_size(b"B\x01\x00\x01"), None);
    assert_eq!(message_size(b"l\x01\x00\x01\xff\xff\xff\xff\x01\x00\x00\x00\x00\x00\x00\x00\x00"), None);
    let m = read_message(b"l\x01\x00\x01\x00\x00\x00\x00\x01\x00\x00\x00\xff\x00\x00\x00\x01");
    assert_eq!(m.field(F_PATH), "");
    assert!(m.body.broken);
    // A v in a v in a v ..
    let bytes = b"\x01v\0".repeat(1000);
    let mut deep = Reader::new(&bytes);
    deep.skip("v");
    assert!(deep.broken);
}

#[test]
fn a_zero_in_a_text_doesnt_get_to_the_bus() {
    let mut w = Writer::new();
    w.text("a\0b");
    assert_eq!(w.bytes, b"\x02\x00\x00\x00ab\x00");
}

#[test]
fn the_bus_is_where_the_address_says() {
    assert_eq!(socket_names("unix:path=/run/user/1000/bus"), ["/run/user/1000/bus"]);
    assert_eq!(
        socket_names("tcp:host=x,port=1;unix:abstract=/tmp/dbus-a%2db,guid=12;unix:guid=1,path=/b"),
        ["\0/tmp/dbus-a-b", "/b"]
    );
    assert!(socket_names("").is_empty() && socket_names("unix:tmpdir=/tmp").is_empty());
}
