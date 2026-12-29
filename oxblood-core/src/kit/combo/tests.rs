use crate::{test_support::*, *};

defaults! {
    struct ComboApp {
        opens: SuggestOpens = SuggestOpens::Typed,
        fruit: usize = 1,
        city: String = String::new(),
        query: String = String::new(),
        changes: usize = 0,
        submits: usize = 0,
    }
}

const FRUITS: [&str; 6] = ["Apple", "Banana", "Blueberry", "Cherry", "Red banana", "Zucchini"];

fn combo_view(app: &mut ComboApp, ui: &mut Ui) {
    ui.col(style().pad(20.0).gap(10.0).align(Align::Start).w(Len::Fill).h(Len::Fill), |ui| {
        float_button(ui, "before");
        if ui.combo("Fruit", &mut app.fruit, &FRUITS, ComboOptions::DEFAULT) {
            app.changes += 1
        }
    });
}

/// What the box shows
fn combo_shown(ui: &Ui) -> String {
    let n = float_node(ui, "Fruit");
    let Some(said) = ui.said.iter().find(|s| s.node == n) else { return "?".to_string() };
    said.meaning.value.to_string()
}

/// A line of text that's typed into, nothing more.
fn combo_field(ui: &mut Ui, name: &str, text: &mut String) {
    ui.start(style().key(name).label(name).role(Role::TextField).w(200.0).h(30.0).focusable(true));
    if ui.focused() {
        for e in ui.take_keys(false, false) {
            match e {
                Event::Text(t) => text.push_str(&t),
                Event::KeyDown { key, .. } => {
                    if key == Key::Backspace {
                        text.clear()
                    }
                }
                _ => {}
            }
        }
    }
    ui.text(text, style());
    ui.shut();
}

#[test]
fn a_closed_combo_box_chooses_by_arrows_ends_typing_and_the_wheel() {
    let mut ui = float_ui();
    let mut app = ComboApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| combo_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::Tab)], &mut now, |ui| combo_view(&mut app, ui));
    assert!(float_focus(&ui) == "Fruit" && combo_shown(&ui) == "Banana");
    let steps =
        [(Key::Down, 2), (Key::Up, 1), (Key::Home, 0), (Key::Up, 0), (Key::End, 5), (Key::Down, 5), (Key::PageUp, 0)];
    for i in 0..steps.len() {
        float_go(&mut ui, vec![float_tap(steps[i].0)], &mut now, |ui| combo_view(&mut app, ui));
        assert!(app.fruit == steps[i].1);
    }
    assert!(app.changes == 5 && !float_there(&ui, "list"));
    float_go(&mut ui, vec![float_tap(Key::B), Event::Text("b".into())], &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 1);
    float_go(&mut ui, vec![float_tap(Key::L), Event::Text("l".into())], &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 2);
    // Space goes on with the name while typing
    now += 2.0;
    float_go(&mut ui, vec![Event::Text("red".into())], &mut now, |ui| combo_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Space), Event::Text(" ".into())], &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 4 && !float_there(&ui, "list"));
    let at = float_mid(&ui, "Fruit");
    let up: Event = Event::Wheel { at, dx: 0.0, dy: -100.0, precise: false, mods: Mods::DEFAULT, phase: Phase::Notch };
    float_go(&mut ui, vec![Event::Move(at), up], &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 3);
}

#[test]
fn an_open_list_marks_and_takes_with_enter_or_leaves_with_escape() {
    let mut ui = float_ui();
    let mut app = ComboApp::DEFAULT;
    let mut now = 0.0;
    let alt = Mods { alt: true, ..Mods::DEFAULT };
    float_go(&mut ui, vec![], &mut now, |ui| combo_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::Tab), float_key(Key::Down, alt)], &mut now, |ui| {
        combo_view(&mut app, ui)
    });
    assert!(float_there(&ui, "list") && float_focus(&ui) == "Fruit");
    float_go(&mut ui, vec![float_tap(Key::Down)], &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 1 && ui.floats.combo.at == 2);
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 1 && !float_there(&ui, "list") && float_focus(&ui) == "Fruit");
    for (opens, takes) in [
        (float_tap(Key::F4), float_tap(Key::Enter)),
        (float_tap(Key::Enter), float_tap(Key::Space)),
        (float_tap(Key::Space), float_key(Key::Up, alt)),
    ] {
        app.fruit = 1;
        float_go(&mut ui, vec![opens.clone()], &mut now, |ui| combo_view(&mut app, ui));
        assert!(float_there(&ui, "list"));
        float_go(&mut ui, vec![float_tap(Key::End)], &mut now, |ui| combo_view(&mut app, ui));
        float_go(&mut ui, vec![takes.clone()], &mut now, |ui| combo_view(&mut app, ui));
        assert!(app.fruit == 5 && !float_there(&ui, "list"));
    }
    // Typing marks in the open list, Tab takes it and goes on
    float_go(&mut ui, vec![float_tap(Key::F4)], &mut now, |ui| combo_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::C), Event::Text("c".into())], &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 5 && ui.floats.combo.at == 3);
    float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 3 && !float_there(&ui, "list") && float_focus(&ui) == "before");
}

#[test]
fn a_combo_box_by_pointer() {
    let mut ui = float_ui();
    let mut app = ComboApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| combo_view(&mut app, ui));
    let at = float_mid(&ui, "Fruit");
    let before = float_box(&ui, "Fruit");
    float_go(&mut ui, float_click(at), &mut now, |ui| combo_view(&mut app, ui));
    assert!(float_there(&ui, "list") && float_focus(&ui) == "Fruit");
    // At least as wide as the box, right below it
    let list = float_box(&ui, "list");
    assert!(list.w >= before.w && list.y == before.bottom() + 4.0);
    // Again on the box closes it, and it stays closed
    float_go(&mut ui, float_click(at), &mut now, |ui| combo_view(&mut app, ui));
    assert!(!float_there(&ui, "list"));
    float_go(&mut ui, float_click(at), &mut now, |ui| combo_view(&mut app, ui));
    let events = vec![Event::Move(float_mid(&ui, "Cherry"))];
    float_go(&mut ui, events, &mut now, |ui| combo_view(&mut app, ui));
    assert!(ui.floats.combo.at == 3);
    let events = float_click(float_mid(&ui, "Cherry"));
    float_go(&mut ui, events, &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 3 && !float_there(&ui, "list") && float_focus(&ui) == "Fruit");
    // The width doesn't follow the choice
    assert!(float_box(&ui, "Fruit").w == before.w);
    // A press elsewhere leaves the choice
    float_go(&mut ui, float_click(at), &mut now, |ui| combo_view(&mut app, ui));
    let events = vec![Event::Move(float_mid(&ui, "Apple"))];
    float_go(&mut ui, events, &mut now, |ui| combo_view(&mut app, ui));
    float_go(&mut ui, float_click(vec2(700.0, 500.0)), &mut now, |ui| combo_view(&mut app, ui));
    assert!(app.fruit == 3 && !float_there(&ui, "list"));
}

#[test]
fn a_long_list_declares_whats_seen_and_opens_with_the_choice_in_view() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut chosen: usize = 5000;
    let items: Vec<String> = (0..10000).map(|i| format!("Item {i}")).collect();
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.combo("Many", &mut chosen, &items, ComboOptions::DEFAULT);
    });
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::F4)], &mut now, |ui| {
        ui.combo("Many", &mut chosen, &items, ComboOptions::DEFAULT);
    });
    assert!(ui.nodes.len() < 120);
    let rows = float_box(&ui, "rows");
    let row = float_box(&ui, "Item 5001");
    assert!(row.y >= rows.y && row.bottom() <= rows.bottom());
    float_go(&mut ui, vec![float_tap(Key::End)], &mut now, |ui| {
        ui.combo("Many", &mut chosen, &items, ComboOptions::DEFAULT);
    });
    let last = float_box(&ui, "Item 9999");
    assert!(last.bottom() <= rows.bottom() + 0.5 && last.y >= rows.y && ui.nodes.len() < 120);
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| {
        ui.combo("Many", &mut chosen, &items, ComboOptions::DEFAULT);
    });
    assert!(chosen == 9999);
}

#[test]
fn a_combo_box_without_items_without_a_choice_or_disabled() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let none = [""; 0];
    let mut a = 0;
    let mut b = 99;
    let mut c = 0;
    float_go(&mut ui, vec![], &mut now, |ui| {
        assert!(!ui.combo("Empty", &mut a, &none, ComboOptions::DEFAULT.hint("Nothing")));
    });
    float_go(
        &mut ui,
        vec![
            float_tap(Key::Tab),
            float_tap(Key::Down),
            float_tap(Key::End),
            float_tap(Key::F4),
            float_tap(Key::Down),
            float_tap(Key::Enter),
        ],
        &mut now,
        |ui| {
            assert!(!ui.combo("Empty", &mut a, &none, ComboOptions::DEFAULT.hint("Nothing")));
        },
    );
    assert!(a == 0);
    let mut two = float_ui();
    float_go(&mut two, vec![], &mut now, |ui| {
        ui.combo("Open", &mut b, &FRUITS, ComboOptions::DEFAULT.hint("Choose"));
        ui.combo("Off", &mut c, &FRUITS, ComboOptions::DEFAULT.style(style().disabled(true)));
    });
    assert!(float_there(&two, "Choose"));
    let off = float_click(float_mid(&two, "Off"));
    float_go(&mut two, off, &mut now, |ui| {
        ui.combo("Open", &mut b, &FRUITS, ComboOptions::DEFAULT.hint("Choose"));
        ui.combo("Off", &mut c, &FRUITS, ComboOptions::DEFAULT.style(style().disabled(true)));
    });
    assert!(!float_there(&two, "list"));
    float_go(&mut two, vec![float_tap(Key::Tab), float_tap(Key::Up)], &mut now, |ui| {
        ui.combo("Open", &mut b, &FRUITS, ComboOptions::DEFAULT.hint("Choose"));
        ui.combo("Off", &mut c, &FRUITS, ComboOptions::DEFAULT.style(style().disabled(true)));
    });
    assert!(b == 5 && c == 0);
}

fn search_view(app: &mut ComboApp, ui: &mut Ui) {
    ui.col(style().pad(20.0).align(Align::Start).w(Len::Fill).h(Len::Fill), |ui| {
        ui.combo_search("Fruit", &mut app.fruit, &FRUITS, &mut app.query, ComboOptions::DEFAULT, |ui, query| {
            combo_field(ui, "Search", query)
        });
    });
}

#[test]
fn searching_in_a_combo_box() {
    let mut ui = float_ui();
    let mut app = ComboApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| search_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab), float_tap(Key::F4)], &mut now, |ui| search_view(&mut app, ui));
    assert!(float_focus(&ui) == "Search" && float_there(&ui, "Zucchini"));
    float_go(&mut ui, vec![Event::Text("ban".into())], &mut now, |ui| search_view(&mut app, ui));
    assert!(app.query == "ban" && !float_there(&ui, "Zucchini") && float_there(&ui, "Red banana"));
    float_go(&mut ui, vec![float_tap(Key::Down)], &mut now, |ui| search_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| search_view(&mut app, ui));
    assert!(app.fruit == 4 && !float_there(&ui, "list") && float_focus(&ui) == "Fruit");
    // It starts over, and nothing found is said
    float_go(&mut ui, vec![float_tap(Key::F4)], &mut now, |ui| search_view(&mut app, ui));
    assert!(app.query == "");
    float_go(&mut ui, vec![Event::Text("xyz".into())], &mut now, |ui| search_view(&mut app, ui));
    assert!(float_there(&ui, "Nothing found"));
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| search_view(&mut app, ui));
    assert!(app.fruit == 4);
    let events = float_click(float_mid(&ui, "Fruit"));
    float_go(&mut ui, events, &mut now, |ui| search_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| search_view(&mut app, ui));
    assert!(app.fruit == 4 && !float_there(&ui, "list"));
}

const CITIES: [&str; 4] = ["Berlin", "Bern", "New Bern", "Paris"];

fn suggest_view(app: &mut ComboApp, ui: &mut Ui) {
    ui.col(style().pad(20.0).align(Align::Start).w(Len::Fill).h(Len::Fill), |ui| {
        combo_field(ui, "City", &mut app.city);
        let field = ui.last_id();
        if ui.suggest(field, &mut app.city, &CITIES, SuggestOptions::DEFAULT.opens(app.opens)) {
            app.changes += 1
        }
        if ui.shortcut("Enter") {
            app.submits += 1
        }
        float_button(ui, "after");
    });
}

#[test]
fn suggestions_follow_a_text_field_that_keeps_the_focus() {
    let mut ui = float_ui();
    let mut app = ComboApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| suggest_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| suggest_view(&mut app, ui));
    assert!(!float_there(&ui, "list"));
    float_go(&mut ui, vec![Event::Text("ber".into())], &mut now, |ui| suggest_view(&mut app, ui));
    assert!(float_there(&ui, "New Bern") && !float_there(&ui, "Paris") && float_focus(&ui) == "City");
    // Nothing is marked, so Enter goes to the app
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| suggest_view(&mut app, ui));
    assert!(app.submits == 1 && app.city == "ber");
    float_go(&mut ui, vec![float_tap(Key::Down), float_tap(Key::Down)], &mut now, |ui| suggest_view(&mut app, ui));
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| suggest_view(&mut app, ui));
    assert!(app.city == "Bern" && app.changes == 1 && app.submits == 1 && !float_there(&ui, "list"));
    assert!(float_focus(&ui) == "City");
    // Escape closes until the text changes
    float_go(&mut ui, vec![float_tap(Key::Backspace), Event::Text("b".into())], &mut now, |ui| {
        suggest_view(&mut app, ui)
    });
    assert!(float_there(&ui, "list"));
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| suggest_view(&mut app, ui));
    assert!(!float_there(&ui, "list") && app.city == "b");
    float_go(&mut ui, vec![Event::Text("e".into())], &mut now, |ui| suggest_view(&mut app, ui));
    assert!(float_there(&ui, "list"));
    let events = float_click(float_mid(&ui, "Berlin"));
    float_go(&mut ui, events, &mut now, |ui| suggest_view(&mut app, ui));
    assert!(app.city == "Berlin" && float_focus(&ui) == "City" && !float_there(&ui, "list"));
    // It goes with the focus
    float_go(&mut ui, vec![float_tap(Key::Backspace), Event::Text("p".into())], &mut now, |ui| {
        suggest_view(&mut app, ui)
    });
    assert!(float_there(&ui, "list"));
    let events = float_click(float_mid(&ui, "after"));
    float_go(&mut ui, events, &mut now, |ui| suggest_view(&mut app, ui));
    assert!(!float_there(&ui, "list"));
}

#[test]
fn what_starts_with_the_search_comes_first() {
    let r = rows_for(&&FRUITS[..], " an");
    assert!(r.count == 2 && r.item(0) == 1 && r.item(1) == 4);
    let b = rows_for(&&FRUITS[..], "BAN");
    assert!(b.item(0) == 1 && b.item(1) == 4 && b.row_of(4) == 1 && b.row_of(0) == 2);
    assert!(fit_of("übung", "bung") == 2 && fit_of("New York", "york") == 1 && fit_of("New York", "xyz") == 3);
}

fn real_field_view(app: &mut ComboApp, ui: &mut Ui) {
    ui.col(style().pad(20.0).w(Len::Fill).h(Len::Fill), |ui| {
        ui.text_field("City", &mut app.city, FieldOptions::DEFAULT);
        if ui.suggest(ui.field_id("City"), &mut app.city, &CITIES, SuggestOptions::DEFAULT.opens(app.opens)) {
            app.changes += 1
        }
        ui.combo_search("Fruit", &mut app.fruit, &FRUITS, &mut app.query, ComboOptions::DEFAULT, |ui, query| {
            ui.search_field("Search", query, FieldOptions::DEFAULT);
        });
    });
}

/// The name of the marked suggestion
fn suggest_marked(ui: &Ui) -> String {
    let mut active = 0;
    for s in &ui.said {
        if s.meaning.active != 0 {
            active = s.meaning.active
        }
    }
    for n in &ui.nodes {
        if active != 0 && n.id == active {
            return n.style.label.to_string();
        }
    }
    String::new()
}

#[test]
fn the_pointer_marks_the_first_suggestion_too_also_when_its_the_only_one() {
    for (typed, first) in [("ber", "Berlin"), ("par", "Paris")] {
        let mut ui = float_ui();
        let mut app = ComboApp::DEFAULT;
        let mut now = 0.0;
        float_go(&mut ui, vec![], &mut now, |ui| suggest_view(&mut app, ui));
        float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| suggest_view(&mut app, ui));
        float_go(&mut ui, vec![Event::Text(typed.into())], &mut now, |ui| suggest_view(&mut app, ui));
        assert!(suggest_marked(&ui) == "");
        let at = float_mid(&ui, first);
        float_go(&mut ui, vec![Event::Move(at)], &mut now, |ui| suggest_view(&mut app, ui));
        assert!(suggest_marked(&ui) == first);
        // A list that opens under a pointer that rests marks nothing, so Enter stays the field's
        float_go(&mut ui, vec![float_tap(Key::Backspace)], &mut now, |ui| suggest_view(&mut app, ui));
        assert!(!float_there(&ui, "list"));
        float_go(&mut ui, vec![Event::Move(vec2(at.x + 3.0, at.y))], &mut now, |ui| suggest_view(&mut app, ui));
        float_go(&mut ui, vec![Event::Text(typed.into())], &mut now, |ui| suggest_view(&mut app, ui));
        float_go(&mut ui, vec![], &mut now, |ui| suggest_view(&mut app, ui));
        assert!(suggest_marked(&ui) == "");
        float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| suggest_view(&mut app, ui));
        assert!(app.submits == 1 && app.city == typed);
        float_go(&mut ui, vec![Event::Move(at)], &mut now, |ui| suggest_view(&mut app, ui));
        assert!(suggest_marked(&ui) == first);
        float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| suggest_view(&mut app, ui));
        assert!(app.city == first && app.submits == 1);
    }
}

/// The suggestions there are, from the top, or nothing when the list is closed
fn suggested(ui: &Ui) -> String {
    let mut out = String::new();
    for n in &ui.nodes {
        if n.style.role == Role::ListItem {
            if !out.is_empty() {
                out.push_str(", ")
            }
            out.push_str(&n.style.label)
        }
    }
    out
}

#[test]
fn a_press_of_the_field_opens_all_suggestions_when_its_asked_for() {
    let all = "Berlin, Bern, New Bern, Paris";
    let mut ui = float_ui();
    let mut app = ComboApp { opens: SuggestOpens::Pressed, city: "Paris".into(), ..ComboApp::DEFAULT };
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| real_field_view(&mut app, ui));
    // Tab only goes there
    float_go(&mut ui, vec![float_tap(Key::Tab)], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(float_focus(&ui) == "City" && suggested(&ui) == "");
    // Whatever the field says, and nothing is marked
    let field = float_mid(&ui, "City");
    float_go(&mut ui, float_click(field), &mut now, |ui| real_field_view(&mut app, ui));
    assert!(suggested(&ui) == all && suggest_marked(&ui) == "" && float_focus(&ui) == "City");
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(app.city == "Paris" && app.changes == 0);
    // Again leaves it open, for the caret
    now += 2.0;
    float_go(&mut ui, float_click(vec2(field.x - 5.0, field.y)), &mut now, |ui| real_field_view(&mut app, ui));
    assert!(suggested(&ui) == all);
    // Closed by Escape until it's pressed again
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(suggested(&ui) == "");
    now += 2.0;
    float_go(&mut ui, float_click(field), &mut now, |ui| real_field_view(&mut app, ui));
    assert!(suggested(&ui) == all);
    // Typing leaves what fits, and an empty field has all of it again
    float_go(
        &mut ui,
        vec![float_key(Key::A, Mods { ctrl: true, ..Mods::DEFAULT }), Event::Text("ber".into())],
        &mut now,
        |ui| real_field_view(&mut app, ui),
    );
    assert!(app.city == "ber" && suggested(&ui) == "Berlin, Bern, New Bern");
    float_go(
        &mut ui,
        vec![float_key(Key::A, Mods { ctrl: true, ..Mods::DEFAULT }), float_tap(Key::Backspace)],
        &mut now,
        |ui| real_field_view(&mut app, ui),
    );
    assert!(app.city == "" && suggested(&ui) == all);
    // One that's typed to its end has nothing to add, until it's pressed or Down asks
    for e in [float_click(field), vec![float_tap(Key::Down)]] {
        now += 2.0;
        float_go(
            &mut ui,
            vec![float_key(Key::A, Mods { ctrl: true, ..Mods::DEFAULT }), Event::Text("P".into())],
            &mut now,
            |ui| real_field_view(&mut app, ui),
        );
        float_go(&mut ui, vec![Event::Text("aris".into())], &mut now, |ui| real_field_view(&mut app, ui));
        assert!(app.city == "Paris" && suggested(&ui) == "");
        float_go(&mut ui, e.clone(), &mut now, |ui| real_field_view(&mut app, ui));
        assert!(suggested(&ui) == all && suggest_marked(&ui) == "");
    }
    let events = float_click(float_mid(&ui, "Bern"));
    float_go(&mut ui, events, &mut now, |ui| real_field_view(&mut app, ui));
    assert!(app.city == "Bern" && app.changes == 1 && suggested(&ui) == "" && float_focus(&ui) == "City");
    // It goes with the focus
    now += 2.0;
    float_go(&mut ui, float_click(field), &mut now, |ui| real_field_view(&mut app, ui));
    assert!(suggested(&ui) == all);
    let events = float_click(float_mid(&ui, "Fruit"));
    float_go(&mut ui, events, &mut now, |ui| real_field_view(&mut app, ui));
    assert!(!float_there(&ui, "Suggestions"));
}

#[test]
fn without_asking_for_it_only_typing_and_down_open_suggestions_and_down_has_all_of_them() {
    let mut ui = float_ui();
    let mut app = ComboApp { city: "Paris".into(), ..ComboApp::DEFAULT };
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| real_field_view(&mut app, ui));
    let events = float_click(float_mid(&ui, "City"));
    float_go(&mut ui, events, &mut now, |ui| real_field_view(&mut app, ui));
    assert!(float_focus(&ui) == "City" && suggested(&ui) == "");
    float_go(&mut ui, vec![float_tap(Key::Down)], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(suggested(&ui) == "Berlin, Bern, New Bern, Paris" && suggest_marked(&ui) == "");
    float_go(&mut ui, vec![float_tap(Key::Down)], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(suggest_marked(&ui) == "Berlin" && app.city == "Paris");
    float_go(&mut ui, vec![float_tap(Key::Escape)], &mut now, |ui| real_field_view(&mut app, ui));
    // An empty field closes it
    float_go(
        &mut ui,
        vec![float_key(Key::A, Mods { ctrl: true, ..Mods::DEFAULT }), Event::Text("p".into())],
        &mut now,
        |ui| real_field_view(&mut app, ui),
    );
    assert!(suggested(&ui) == "Paris");
    float_go(&mut ui, vec![float_tap(Key::Backspace)], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(app.city == "" && suggested(&ui) == "");
}

#[test]
fn suggestions_and_searching_work_with_the_librarys_own_fields() {
    let mut ui = float_ui();
    let mut app = ComboApp::DEFAULT;
    let mut now = 0.0;
    float_go(&mut ui, vec![], &mut now, |ui| real_field_view(&mut app, ui));
    for e in [float_tap(Key::Tab), Event::Text("ber".into()), float_tap(Key::Down), float_tap(Key::Down)] {
        float_go(&mut ui, vec![e.clone()], &mut now, |ui| real_field_view(&mut app, ui));
    }
    assert!(float_there(&ui, "list") && app.city == "ber" && float_focus(&ui) == "City");
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(app.city == "Bern" && app.changes == 1 && !float_there(&ui, "list"));
    // The caret is behind what was taken
    float_go(&mut ui, vec![Event::Text("x".into())], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(app.city == "Bernx");
    for e in [float_tap(Key::Tab), float_tap(Key::F4), Event::Text("red".into())] {
        float_go(&mut ui, vec![e.clone()], &mut now, |ui| real_field_view(&mut app, ui));
    }
    assert!(app.query == "red" && float_focus(&ui) == "Search");
    float_go(&mut ui, vec![float_tap(Key::Enter)], &mut now, |ui| real_field_view(&mut app, ui));
    assert!(app.fruit == 4 && float_focus(&ui) == "Fruit");
}

#[test]
fn a_combo_box_thats_disabled_while_its_open_closes_and_keeps_the_choice() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut c = 1;
    let mut off = false;
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.combo("Fruit", &mut c, &FRUITS, ComboOptions::DEFAULT.style(style().disabled(off)));
    });
    for key in [Key::Tab, Key::F4, Key::Down] {
        float_go(&mut ui, vec![float_tap(key)], &mut now, |ui| {
            ui.combo("Fruit", &mut c, &FRUITS, ComboOptions::DEFAULT.style(style().disabled(off)));
        });
    }
    assert!(float_there(&ui, "list"));
    off = true;
    float_go(&mut ui, vec![], &mut now, |ui| {
        ui.combo("Fruit", &mut c, &FRUITS, ComboOptions::DEFAULT.style(style().disabled(off)));
    });
    assert!(c == 1 && !float_there(&ui, "list"));
}

#[test]
fn a_combo_box_may_show_as_many_rows_as_there_are() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let mut c = 1;
    for keys in [[Key::Tab, Key::PageDown], [Key::Home, Key::F4], [Key::PageDown, Key::Enter]] {
        float_go(&mut ui, keys.map(float_tap).to_vec(), &mut now, |ui| {
            ui.combo("Fruit", &mut c, &FRUITS, ComboOptions::DEFAULT.rows(usize::MAX));
        });
        if keys[0] != Key::Home {
            assert!(c == 5)
        }
    }
}

#[test]
fn a_combo_box_is_as_wide_with_every_choice_whatever_script_its_in() {
    let mut ui = float_ui();
    let mut now = 0.0;
    let items = ["Русский", "English (US)"];
    let mut w = Vec::new();
    for i in 0..2 {
        let mut c = i;
        float_go(&mut ui, vec![], &mut now, |ui| {
            ui.row(style(), |ui| {
                ui.combo("Language", &mut c, &items, ComboOptions::DEFAULT);
            })
        });
        w.push(float_box(&ui, "Language").w)
    }
    assert!(w[0] == w[1]);
}
