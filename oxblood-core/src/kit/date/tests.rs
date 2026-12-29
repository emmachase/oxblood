use crate::{test_support::*, *};

struct DueApp {
    due: Day,
    changes: u32,
    field: bool,
}

impl DueApp {
    fn new(due: Day, field: bool) -> Self {
        Self { due, changes: 0, field }
    }

    fn view(&mut self, ui: &mut Ui) {
        let hit = if self.field {
            ui.date_field("Due", &mut self.due, Calendar::DEFAULT)
        } else {
            let how = Calendar::DEFAULT.today(day(2026, 12, 23)).to(day(2027, 1, 20));
            ui.calendar("Due", &mut self.due, how)
        };
        self.changes += u32::from(hit);
    }

    fn run(&mut self, ui: &mut Ui, events: Vec<Event>) {
        kit_frame(ui, events, ui.now + 0.5, |ui| self.view(ui));
        kit_frame(ui, Vec::new(), ui.now + 0.5, |ui| self.view(ui));
    }

    fn press(&mut self, ui: &mut Ui, name: &str) {
        let events = click(ui, name);
        self.run(ui, events);
    }
}

fn click(ui: &Ui, name: &str) -> Vec<Event> {
    let p = named(ui, name).bounds.center();
    vec![kit_press(p.x, p.y, Mods::DEFAULT), kit_let_go(p.x, p.y, Mods::DEFAULT)]
}

fn said<'a>(ui: &'a Ui, name: &str) -> &'a Meaning {
    &ui.said[named(ui, name).said as usize].meaning
}

#[test]
fn days_are_counted() {
    assert_eq!(day(1970, 1, 1).number(), 0);
    assert_eq!(day(2000, 3, 1).number(), 11017);
    assert_eq!(day(1969, 12, 31).number(), -1);
    // A Wednesday, and the first day after a leap day in a year that has none by the rule of 100
    assert_eq!(day(2026, 12, 23).weekday(), 2);
    assert_eq!(day(1900, 2, 28).number() + 1, day(1900, 3, 1).number());
    assert_eq!([(2024, 2), (2100, 2), (2000, 2), (2026, 12)].map(|(y, m)| month_days(y, m)), [29, 28, 29, 31]);
    assert_eq!(day(2026, 1, 31).plus_months(1), day(2026, 2, 28));
    assert_eq!(day(2026, 1, 5).plus_months(-13), day(2024, 12, 5));
    for n in [-800000, -719468, -1, 0, 59, 60, 20810, 1000000] {
        assert_eq!(day_of(n).number(), n);
    }
    assert_eq!(day(2026, 3, 7).text(), "2026-03-07");
}

#[test]
fn a_day_is_chosen_by_pressing_it_in_other_months_too() {
    let mut ui = kit_ui(400.0, 300.0);
    let mut app = DueApp::new(day(2026, 12, 9), false);
    app.run(&mut ui, Vec::new());
    // The first is a Tuesday, so it begins on the last of November
    assert!(named(&ui, "2026-11-30").id != 0 && named(&ui, "2026-11-29").id == 0);
    assert_ne!(named(&ui, "2027-01-10").id, 0);
    app.press(&mut ui, "2026-12-24");
    assert!(app.due == day(2026, 12, 24) && app.changes == 1 && said(&ui, "2026-12-24").selected);
    app.press(&mut ui, "Next month");
    assert!(app.changes == 1 && named(&ui, "2027-01-20").id != 0 && named(&ui, "2027-01-21").disabled);
    app.press(&mut ui, "2027-01-21");
    assert_eq!(app.changes, 1);
    app.press(&mut ui, "2027-01-20");
    assert!(app.due == day(2027, 1, 20) && app.changes == 2);
}

#[test]
fn keys_go_through_days_and_months() {
    let mut ui = kit_ui(400.0, 300.0);
    let mut app = DueApp::new(day(2026, 12, 30), false);
    app.run(&mut ui, Vec::new());
    for _ in 0..3 {
        app.run(&mut ui, vec![type_key(Key::Tab, Mods::DEFAULT)]);
    }
    let steps = [
        (Key::Right, "2026-12-31"),
        (Key::Right, "2027-01-01"),
        (Key::Up, "2026-12-25"),
        (Key::Home, "2026-12-21"),
        (Key::End, "2026-12-27"),
        (Key::PageUp, "2026-11-27"),
        (Key::PageDown, "2026-12-27"),
        (Key::PageDown, "2027-01-20"),
    ];
    for (key, name) in steps {
        app.run(&mut ui, vec![type_key(key, Mods::DEFAULT)]);
        assert_eq!(ui.focus, named(&ui, name).id, "{name}");
    }
    assert_eq!(app.changes, 0);
    app.run(&mut ui, vec![type_key(Key::Enter, Mods::DEFAULT)]);
    assert!(app.due == day(2027, 1, 20) && app.changes == 1);
}

#[test]
fn a_date_field_closes_once_a_day_is_chosen() {
    let mut ui = kit_ui(400.0, 500.0);
    let mut app = DueApp::new(day(2026, 12, 9), true);
    app.run(&mut ui, Vec::new());
    assert!(said(&ui, "Due").value == "2026-12-09" && named(&ui, "2026-12-10").id == 0);
    app.press(&mut ui, "Due");
    app.press(&mut ui, "2026-12-10");
    for _ in 0..3 {
        app.run(&mut ui, Vec::new());
    }
    assert!(app.due == day(2026, 12, 10) && app.changes == 1 && named(&ui, "2026-12-11").id == 0);
}

#[test]
fn days_dont_fly_around_when_the_month_changes_and_one_of_the_next_month_keeps_the_focus() {
    let mut ui = kit_ui(400.0, 300.0);
    let mut app = DueApp::new(day(2026, 12, 9), false);
    app.run(&mut ui, Vec::new());
    let (events, now) = (click(&ui, "Next month"), ui.now + 0.1);
    kit_frame(&mut ui, events, now, |ui| app.view(ui));
    let now = ui.now + 0.004;
    kit_frame(&mut ui, Vec::new(), now, |ui| app.view(ui));
    let days: Vec<_> = ui.nodes.iter().filter(|n| n.style.key == "day").collect();
    assert!(days.iter().all(|n| !ui.kept[n.kept as usize].moving));
    assert!(days.len() == 42 && named(&ui, "2027-01-20").id != 0);
    app.press(&mut ui, "Previous month");
    app.press(&mut ui, "2027-01-02");
    assert!(app.due == day(2027, 1, 2) && ui.focus == named(&ui, "2027-01-02").id);
}

#[test]
fn a_date_field_with_a_day_that_isnt_one_shows_the_one_it_stands_for() {
    for d in [day(0, 0, 0), day(2026, 13, 1), day(2026, 2, 30)] {
        let mut ui = kit_ui(400.0, 300.0);
        let mut app = DueApp::new(d, true);
        app.run(&mut ui, Vec::new());
        assert_eq!(*said(&ui, "Due").value, day_of(d.number()).text());
        assert_eq!(app.changes, 0);
    }
}

#[test]
fn a_date_field_closes_when_the_same_day_is_chosen_again() {
    let mut ui = kit_ui(400.0, 500.0);
    let mut app = DueApp::new(day(2026, 12, 9), true);
    app.run(&mut ui, Vec::new());
    app.press(&mut ui, "Due");
    app.press(&mut ui, "2026-12-09");
    for _ in 0..3 {
        app.run(&mut ui, Vec::new());
    }
    assert!(named(&ui, "2026-12-11").id == 0 && app.changes == 0);
}
