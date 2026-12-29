use super::desk::greeting;
use super::files::{chosen_files, file_call};
use super::login::{entry_counts, file_name, in_entry, login_entry, quoted};
use super::notes::note_call;
use super::reveal::file_address;
use super::single::single_name;
use super::tray::{Icon, Tray, menu_label};
use super::value::{Reader, Writer};
use oxblood_core::{FileKind, Question};

fn tray_with(items: &[&str], icon: Icon) -> Tray {
    Tray {
        key: "tray".into(),
        id: "oxblood".into(),
        tip: String::new(),
        items: items.iter().map(|&item| item.into()).collect(),
        icon,
        revision: 1,
    }
}

#[test]
fn the_bus_is_told_who_we_are() {
    // 1000 is 31 30 30 30 in hexadecimal
    assert_eq!(greeting(1000), b"\x00AUTH EXTERNAL 31303030\r\nBEGIN\r\n");
}

#[test]
fn a_dialog_is_asked_for_with_all_it_needs() {
    let q = Question::OpenFile {
        title: "Open".into(),
        kinds: vec![
            FileKind { name: "Pictures".into(), endings: vec!["png".into(), "7z".into()] },
            FileKind { name: "All".into(), endings: vec![] },
        ],
        many: true,
        folder: "/a".into(),
    };
    let w = file_call(&q, "wayland:x", "t1");
    let mut r = Reader::new(&w.bytes);
    assert_eq!(r.text(), "wayland:x");
    assert_eq!(r.text(), "Open");
    let end = r.open(8);
    let mut names = Vec::new();
    let mut patterns = Vec::new();
    let mut folder = Vec::new();
    while r.more(end) {
        r.align(8);
        let name = r.text();
        match &*name {
            "filters" => {
                assert!(r.holds("a(sa(us))"));
                let kinds = r.open(8);
                while r.more(kinds) {
                    r.align(8);
                    patterns.push(r.text());
                    let list = r.open(8);
                    while r.more(list) {
                        r.align(8);
                        assert_eq!(r.uint(), 0);
                        patterns.push(r.text());
                    }
                }
            }
            "current_folder" => {
                assert!(r.holds("ay"));
                let bytes = r.open(1);
                while r.more(bytes) {
                    folder.push(r.byte());
                }
            }
            _ => _ = r.holds(""),
        }
        names.push(name);
    }
    assert!(!r.broken);
    assert_eq!(r.at, r.bytes.len());
    assert_eq!(names, ["handle_token", "modal", "current_folder", "filters", "multiple"]);
    assert_eq!(patterns, ["Pictures", "*.[pP][nN][gG]", "*.7[zZ]", "All", "*"]);
    assert_eq!(folder, b"/a\0");
}

/// What the portal says at the end of a dialog.
fn answer_with(code: u32) -> Writer {
    let mut w = Writer::new();
    w.uint(code);
    let all = w.open(8);
    w.entry("choices", "a(ss)");
    let none = w.open(8);
    w.close(none);
    w.entry("uris", "as");
    w.texts(&["file:///home/me/a%20b.txt", "https://x.y/z", "file:///c"]);
    w.close(all);
    w
}

#[test]
fn what_was_chosen_comes_out_of_the_answer() {
    assert_eq!(chosen_files(&Reader::new(&answer_with(0).bytes)), ["/home/me/a b.txt", "/c"]);
    assert!(chosen_files(&Reader::new(&answer_with(1).bytes)).is_empty());
    assert!(chosen_files(&Reader::default()).is_empty());
}

#[test]
fn a_menu_has_its_keys_lines_and_numbers() {
    assert_eq!(menu_label("&Open my_file"), "_Open my__file");
    assert_eq!(menu_label("This && that"), "This & that");
    let t = tray_with(&["&Show", "", "Quit"], Icon::default());
    let mut w = Writer::new();
    w.menu_node(&t, 0, true);
    let mut r = Reader::new(&w.bytes);
    assert_eq!(r.int(), 0);
    r.skip("a{sv}");
    let end = r.open(1);
    let mut seen = Vec::new();
    while r.more(end) {
        assert!(r.holds("(ia{sv}av)"));
        r.align(8);
        seen.push(r.int().to_string());
        let looks = r.open(8);
        while r.more(looks) {
            r.align(8);
            seen.push(r.text().into_owned());
            assert!(r.holds("s"));
            seen.push(r.text().into_owned());
        }
        let inside = r.open(1);
        assert!(!r.more(inside));
    }
    assert!(!r.broken);
    assert_eq!(seen, ["1", "label", "_Show", "2", "type", "separator", "3", "label", "Quit"]);
}

#[test]
fn an_icon_has_its_alpha_first() {
    let icon = Icon { w: 1, h: 2, rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] };
    let t = tray_with(&[], icon.clone());
    let mut w = Writer::new();
    assert!(w.item_property(&t, "IconPixmap") && !w.item_property(&t, "Nothing"));
    assert!(w.bytes.ends_with(&[4, 1, 2, 3, 8, 5, 6, 7]));
    // Pixels that aren't there make no icon
    let wrong = tray_with(&[], Icon { w: 9, ..icon });
    let mut empty = Writer::new();
    assert!(empty.item_property(&wrong, "IconPixmap"));
    assert_eq!(empty.bytes, b"\x07a(iiay)\0\0\0\0\0\0\0\0");
}

#[test]
fn a_notification_is_no_html() {
    let w = note_call("app", "A < B", "<b> & co", &["Undo"]);
    let mut r = Reader::new(&w.bytes);
    assert_eq!(r.text(), "app");
    assert_eq!(r.uint(), 0);
    assert_eq!(r.text(), "");
    assert_eq!(r.text(), "A < B");
    assert_eq!(r.text(), "&lt;b&gt; &amp; co");
    assert_eq!(r.texts(), ["default", "", "0", "Undo"]);
    r.skip("a{sv}");
    assert_eq!(r.int(), -1);
    assert_eq!(r.at, r.bytes.len());
}

#[test]
fn any_name_of_an_app_is_a_name_on_the_bus() {
    assert_eq!(single_name("my-app"), "oxblood.Single._my-app");
    assert_eq!(single_name("7 \u{fc}"), "oxblood.Single._7_32_195_188");
    assert_eq!(single_name(&"a".repeat(400)).len(), 255);
}

#[test]
fn a_path_is_an_address() {
    assert_eq!(file_address("/a b/100%#\u{fc}.txt"), "file:///a%20b/100%25%23%C3%BC.txt");
}

#[test]
fn starting_at_login_is_a_file_with_a_command() {
    assert_eq!(
        login_entry("My app", "/opt/my app/100%", "--hidden \"a b\""),
        "[Desktop Entry]\nType=Application\nName=My app\nExec=\"/opt/my app/100%%\" --hidden \"a b\"\n"
    );
    // Escaped for the command, and then again for the file
    assert_eq!(quoted("a\"b$c\\d"), "\"a\\\"b\\$c\\\\d\"");
    assert_eq!(in_entry("a\\b\nc"), "a\\\\b\\nc");
    assert!(login_entry("a", "/a", "").ends_with("Exec=\"/a\"\n"));
    assert_eq!(file_name("a/b"), "a-b.desktop");
    assert!(entry_counts("[Desktop Entry]\nExec=/a\n") && !entry_counts(""));
    assert!(!entry_counts("Exec=/a\nHidden = true\n") && !entry_counts("X-GNOME-Autostart-enabled=false\n"));
}

#[test]
fn a_press_with_any_number_is_one_of_an_item_or_nothing() {
    let t = tray_with(&["&Show", "", "Quit"], Icon::default());
    assert_eq!(t.pressed(1), Some(0));
    assert_eq!(t.pressed(3), Some(2));
    for id in [0, 2, 4, -1, i32::MIN, i32::MAX] {
        assert_eq!(t.pressed(id), None);
    }
}
