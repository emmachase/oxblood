//! With [`MonoFonts`] at size 10: characters are 6 wide, the field is 224 x 32 and its buttons 24 x 24.

use super::*;
use crate::test_support::*;

const PLAIN: NumberOptions = NumberOptions::DEFAULT;

struct NumberTest {
    ui: Ui,
    value: f32,
    r: Range,
    log: String,
    options: NumberOptions,
}

impl NumberTest {
    fn new(value: f32, r: Range) -> Self {
        Self { ui: mono_ui(), value, r, log: String::new(), options: PLAIN }
    }

    fn play(&mut self, batches: impl IntoIterator<Item = Vec<Event>>) {
        self.play_at(1.0, batches);
    }

    /// With `apart` seconds between the batches.
    fn play_at(&mut self, apart: f64, batches: impl IntoIterator<Item = Vec<Event>>) {
        let Self { ui, value, r, log, options } = self;
        let mut now = ui.now;
        for batch in batches {
            now += apart;
            live_frame(ui, batch, now, |ui| {
                let was = *value;
                if ui.number_field("Width", value, *r, options.clone()) {
                    log.push_str(&r.text(*value));
                    log.push(' ');
                }
                assert!(!log.is_empty() || *value == was);
                test_button(ui, "ok", 0.0, 100.0, 40.0, 20.0);
            });
        }
    }

    fn said(&self) -> &Meaning {
        &self.ui.said[field_sem(&self.ui, "Width").said as usize].meaning
    }

    fn shows(&self) -> (&str, bool) {
        (&self.said().value, self.said().invalid)
    }

    fn has_focus(&self) -> bool {
        self.ui.focus == id_of(top_id("Width"), b"field")
    }

    fn button_off(&self, name: &str) -> bool {
        kit_sem(&self.ui, Role::Button, name, 0).disabled
    }
}

fn steps(from: f32, to: f32, step: f32) -> Range {
    range(from, to, Steps { step })
}

#[test]
fn a_number_is_typed_and_what_isnt_one_yet_changes_nothing() {
    let mut app = NumberTest::new(50.0, steps(10.0, 200.0, 1.0));
    app.play([vec![], vec![plain_key(Key::Tab)], vec![typed("1")]]);
    // Under the least one
    assert_eq!((app.value, app.shows()), (50.0, ("1", true)));
    app.play([vec![typed("2")]]);
    assert_eq!((app.value, app.shows()), (12.0, ("12", false)));
    app.play([vec![typed("x")]]);
    assert_eq!((app.value, app.shows()), (12.0, ("12x", true)));
    app.play([vec![plain_key(Key::Backspace)], vec![typed(",4")]]);
    // What's typed stays, the value is on a step
    assert_eq!((app.value, app.shows().0), (12.0, "12,4"));
    app.play([vec![plain_key(Key::Tab)]]);
    assert_eq!(app.ui.focus, top_id("ok"));
    assert_eq!((app.shows().0, app.log.as_str()), ("12", "12 "));
}

#[test]
fn leaving_a_number_or_enter_takes_the_nearest_one_or_the_last_that_was_right() {
    let mut app = NumberTest::new(5.0, steps(0.0, 100.0, 0.5));
    app.play([vec![], vec![plain_key(Key::Tab)], vec![typed("700")], vec![plain_key(Key::Enter)]]);
    assert_eq!((app.value, app.shows()), (100.0, ("100.0", false)));
    app.play([vec![type_key(Key::A, WITH_CTRL)], vec![typed("abc")]]);
    assert_eq!((app.value, app.shows().1), (100.0, true));
    app.play([click_on(vec2(5.0, 105.0))]);
    assert_eq!((app.value, app.shows()), (100.0, ("100.0", false)));
    assert_eq!(app.log, "100.0 ");
}

#[test]
fn a_number_typed_while_the_app_sets_another_one_is_dropped() {
    let mut app = NumberTest::new(5.0, steps(0.0, 100.0, 1.0));
    app.play([vec![], vec![plain_key(Key::Tab)], vec![typed("7x")]]);
    assert_eq!(app.value, 5.0);
    app.value = 30.0;
    app.play([vec![]]);
    assert_eq!((app.value, app.shows().0), (30.0, "30"));
}

#[test]
fn a_number_goes_in_steps_by_keys_and_by_the_wheel() {
    let wheel = |dy| vec![wheel_at(20.0, 10.0, dy, false)];
    let mut app = NumberTest::new(4.0, steps(0.0, 100.0, 2.0));
    // Without the focus the wheel is for the page
    app.play([vec![], wheel(-50.0)]);
    assert_eq!(app.value, 4.0);
    app.play([Key::Tab, Key::Up, Key::Up, Key::Down].map(|key| vec![plain_key(key)]));
    assert_eq!(app.value, 6.0);
    assert!(app.has_focus());
    app.play([vec![plain_key(Key::PageUp)], vec![type_key(Key::Up, WITH_SHIFT)]]);
    assert_eq!(app.value, 46.0);
    app.play([wheel(-50.0), wheel(-50.0), wheel(50.0)]);
    assert_eq!(app.value, 48.0);
    app.play([Key::PageUp; 3].map(|key| vec![plain_key(key)]));
    assert_eq!(app.value, 100.0);
    let m = app.said();
    assert_eq!((m.now, m.min, m.max, m.step), (100.0, 0.0, 100.0, 2.0));
    // A step from what's typed
    app.play([vec![type_key(Key::A, WITH_CTRL)], vec![typed("20")], vec![plain_key(Key::Down)]]);
    assert_eq!((app.value, app.shows().0), (18.0, "18"));
}

#[test]
fn the_buttons_of_a_number_go_on_while_theyre_held_and_not_past_the_end() {
    let mut app = NumberTest::new(5.0, steps(0.0, 10.0, 1.0));
    app.play([vec![], vec![plain_key(Key::Tab)]]);
    let more = button_at(&app.ui, "More");
    let less = button_at(&app.ui, "Less");
    assert_eq!(more.x, 224.0 - 10.0 - 12.0);
    assert_eq!(less.x, more.x - 24.0 - 6.0);
    app.play([click_on(more), vec![]]);
    assert_eq!(app.value, 6.0);
    assert!(app.has_focus());
    app.play([vec![press_at(less.x, less.y, 1)]]);
    assert_eq!(app.value, 5.0);
    // 0.4 s until it goes on, then every 0.06
    app.play_at(0.1, [vec![], vec![], vec![]]);
    assert_eq!(app.value, 5.0);
    assert!(app.ui.wake_at <= app.ui.now + 0.11);
    app.play_at(0.11, [vec![], vec![], vec![]]);
    assert_eq!(app.value, 2.0);
    app.play_at(0.11, [vec![], vec![], vec![], vec![release_at(less.x, less.y)], vec![]]);
    assert_eq!(app.value, 0.0);
    assert!(app.button_off("Less"));
    assert!(!app.button_off("More"));
    app.play([vec![], vec![]]);
    assert_eq!(app.value, 0.0);
}

#[test]
fn a_number_thats_disabled_or_read_only_stays_small_and_with_a_long_name_too() {
    let r = steps(0.0, 10.0, 1.0);
    for off in [false, true] {
        let mut app = NumberTest::new(5.0, r);
        app.options = PLAIN.read_only(!off).style(style().disabled(off));
        app.play([
            vec![],
            vec![plain_key(Key::Tab)],
            vec![typed("9")],
            vec![plain_key(Key::Up)],
            click_on(vec2(20.0, 10.0)),
            vec![wheel_at(20.0, 10.0, -50.0, false)],
        ]);
        assert_eq!((app.value, app.log.as_str()), (5.0, ""));
        assert_eq!(app.has_focus(), !off);
    }
    let mut ui = mono_ui();
    let mut value = 5.0;
    live_frame(&mut ui, vec![], 0.0, |ui| {
        let name = "A very long name that goes on and on and on and on and on";
        ui.number_field(name, &mut value, r, PLAIN.titled(true).style(style().w(8.0)));
    });
    assert_eq!(value, 5.0);
}

#[test]
fn a_number_that_isnt_one_yet_doesnt_change_by_itself() {
    let mut app = NumberTest::new(f32::NAN, steps(-10.0, 10.0, 1.0));
    for events in [vec![], vec![plain_key(Key::Tab)], vec![typed("-")]] {
        let now = app.ui.now + 1.0;
        live_frame(&mut app.ui, events, now, |ui| {
            assert!(!ui.number_field("Width", &mut app.value, app.r, PLAIN));
        });
    }
    app.play([vec![typed("5")]]);
    assert_eq!((app.value, app.log.as_str()), (-5.0, "-5 "));
}

#[test]
fn without_steps_a_number_stays_as_it_was_typed() {
    for (text, shown) in [("3.7", "3.7"), ("3.14159", "3.14"), ("12", "12")] {
        let mut app = NumberTest::new(5.0, range(0.0, 100.0, Steps::DEFAULT));
        app.play([vec![], vec![plain_key(Key::Tab)], vec![typed(text)], vec![plain_key(Key::Enter)]]);
        assert_eq!((Ok(app.value), app.shows().0), (text.parse(), shown));
    }
}

#[test]
fn a_number_thats_disabled_while_its_button_is_held_stops() {
    for off in [true, false] {
        let mut app = NumberTest::new(5.0, steps(0.0, 50.0, 1.0));
        app.play([vec![], vec![]]);
        let more = button_at(&app.ui, "More");
        app.play([vec![press_at(more.x, more.y, 1)]]);
        assert_eq!(app.value, 6.0);
        app.options = PLAIN.read_only(!off).style(style().disabled(off));
        app.play([vec![], vec![], vec![]]);
        // The first of them is before anybody knows
        assert!(app.value <= 7.0);
        let was = app.value;
        app.play([vec![], vec![], vec![]]);
        assert_eq!(app.value, was);
    }
}
