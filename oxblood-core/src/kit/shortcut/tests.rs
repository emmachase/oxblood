use super::*;
use crate::test_support::*;

struct ShortcutTest {
    ui: Ui,
    keys: Option<Shortcut>,
    log: String,
    off: bool,
}

impl ShortcutTest {
    fn new(keys: Option<Shortcut>) -> Self {
        Self { ui: mono_ui(), keys, log: String::new(), off: false }
    }

    fn play(&mut self, batches: impl IntoIterator<Item = Vec<Event>>) {
        let Self { ui, keys, log, off } = self;
        let mut now = ui.now;
        for batch in batches {
            now += 1.0;
            live_frame(ui, batch, now, |ui| {
                if ui.shortcut("Ctrl+S") {
                    log.push_str("saved ");
                }
                if ui.shortcut_field("Save", keys, ShortcutOptions::DEFAULT.style(style().disabled(*off))) {
                    log.push_str("changed ");
                }
                test_button(ui, "ok", 0.0, 100.0, 40.0, 20.0);
            });
        }
    }

    fn press(&mut self, keys: impl IntoIterator<Item = Key>) {
        self.play(keys.into_iter().map(|key| vec![plain_key(key)]));
    }

    fn said(&self) -> &str {
        &self.ui.said[kit_sem(&self.ui, Role::Button, "Save", 0).said as usize].meaning.value
    }
}

#[test]
fn every_shortcut_can_be_written_and_read_again() {
    let signs = [
        Key::Minus,
        Key::Equal,
        Key::BracketLeft,
        Key::BracketRight,
        Key::Backslash,
        Key::Semicolon,
        Key::Quote,
        Key::Comma,
        Key::Period,
        Key::Slash,
        Key::Backquote,
    ];
    let named = KEY_NAMES.iter().map(|(_, key)| *key);
    for key in LETTER_KEYS.into_iter().chain(DIGIT_KEYS).chain(F_KEYS).chain(named).chain(signs) {
        for m in 0..16 {
            let mods = Mods { ctrl: m & 1 != 0, shift: m & 2 != 0, alt: m & 4 != 0, super_key: m & 8 != 0 };
            let s = Shortcut { key, mods };
            assert_eq!(Shortcut::parse(&s.text()), Some(s));
        }
    }
    let mods = Mods { ctrl: true, shift: true, ..Mods::DEFAULT };
    assert_eq!(Shortcut { key: Key::S, mods }.text(), "Ctrl+Shift+S");
    assert_eq!(Shortcut::new(Key::Escape).text(), "Escape");
    assert_eq!(Key::F11.name(), "F11");
    assert_eq!(Key::Slash.name(), "/");
}

#[test]
fn a_shortcut_is_chosen_by_pressing_it_even_one_thats_in_use() {
    let save = || vec![type_key(Key::S, WITH_CTRL)];
    let mut app = ShortcutTest::new(None);
    app.play([vec![], save()]);
    assert_eq!((app.log.as_str(), app.said()), ("saved ", "None"));
    app.play([click_on(vec2(20.0, 10.0))]);
    assert_eq!(app.said(), "Press keys");
    app.play([save()]);
    assert_eq!((app.log.as_str(), app.said()), ("saved changed ", "Ctrl+S"));
    assert_eq!(app.keys, Some(Shortcut { key: Key::S, mods: WITH_CTRL }));
    // It only listens once
    app.play([save()]);
    assert_eq!(app.log, "saved changed saved ");
}

#[test]
fn a_shortcut_by_keyboard_enter_starts_escape_keeps_backspace_empties_tab_leaves() {
    let mut app = ShortcutTest::new(Some(Shortcut::new(Key::F5)));
    let held = Event::KeyDown { key: Key::Enter, mods: Mods::DEFAULT, repeat: true };
    app.play([vec![], vec![plain_key(Key::Tab)], vec![plain_key(Key::Enter)], vec![held]]);
    assert_eq!(app.said(), "Press keys");
    app.press([Key::Escape]);
    assert_eq!((app.said(), app.log.as_str()), ("F5", ""));
    app.press([Key::Space, Key::Tab]);
    assert_eq!(app.ui.focus, top_id("ok"));
    assert_eq!(app.said(), "F5");
    app.play([vec![type_key(Key::Tab, WITH_SHIFT)]]);
    app.press([Key::Enter, Key::Backspace]);
    assert_eq!((app.keys, app.log.as_str()), (None, "changed "));
    app.press([Key::Enter, Key::K]);
    assert_eq!(app.said(), "K");
    let clear = button_at(&app.ui, "Clear");
    app.play([click_on(clear)]);
    assert_eq!((app.keys, app.said()), (None, "None"));
}

#[test]
fn a_shortcut_field_that_lost_the_focus_or_is_disabled_doesnt_listen() {
    let field = || click_on(vec2(20.0, 10.0));
    let mut app = ShortcutTest::new(None);
    app.play([vec![], field(), click_on(vec2(5.0, 105.0)), vec![plain_key(Key::K)]]);
    assert_eq!((app.keys, app.said()), (None, "None"));
    let mut off = ShortcutTest::new(None);
    off.off = true;
    off.play([vec![], field(), vec![plain_key(Key::K)]]);
    assert_eq!((off.keys, off.said()), (None, "None"));
    assert!(kit_sem(&off.ui, Role::Button, "Save", 0).disabled);
}
