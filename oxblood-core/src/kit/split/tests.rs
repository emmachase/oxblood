use crate::{test_support::*, *};

defaults! {
    struct SplitApp {
        size: f32 = 100.0,
        after: bool = false,
        lying: bool = false,
        changes: u32 = 0,
    }
}

impl SplitApp {
    /// Two parts with a line of 1 between them in 300 by 200.
    fn view(&mut self, ui: &mut Ui) {
        let own = Len::Px(self.size);
        let (one, two) = if self.after { (Len::Fill, own) } else { (own, Len::Fill) };
        let lying = self.lying;
        let part = |key: &str, len: Len| if lying { style().key(key).h(len) } else { style().key(key).w(len) };
        ui.start(style().w(300.0).h(200.0).flow(if lying { Flow::Column } else { Flow::Row }));
        ui.block(part("one", one));
        let limits = range(50.0, 200.0, Steps::DEFAULT);
        let hit = ui.splitter("Side", &mut self.size, limits, Splitting::DEFAULT.after(self.after));
        self.changes += u32::from(hit);
        ui.block(part("two", two));
        ui.shut();
    }

    fn run(&mut self, ui: &mut Ui, events: Vec<Event>) {
        kit_frame(ui, events, ui.now + 0.1, |ui| self.view(ui));
    }
}

#[test]
fn a_splitter_is_dragged_within_its_limits_and_reset_by_pressing_twice() {
    let mut ui = kit_ui(400.0, 300.0);
    ui.reduced_motion = false;
    let mut app = SplitApp::DEFAULT;
    app.run(&mut ui, Vec::new());
    // Beside the line is near enough
    app.run(&mut ui, vec![kit_press(103.0, 50.0, Mods::DEFAULT)]);
    app.run(&mut ui, vec![Event::Move(vec2(133.0, 90.0))]);
    // At once, not by a spring
    assert!(app.size == 130.0 && tab_seen(&ui, "two", "").x == 131.0 && tab_seen(&ui, "one", "").w == 130.0);
    app.run(&mut ui, vec![Event::Move(vec2(290.0, 50.0))]);
    assert_eq!(app.size, 200.0);
    // Back by as much as it was beyond the limit first
    app.run(&mut ui, vec![Event::Move(vec2(193.0, 50.0)), kit_let_go(193.0, 50.0, Mods::DEFAULT)]);
    assert_eq!(app.size, 190.0);
    app.run(&mut ui, vec![press_at(190.0, 50.0, 2)]);
    app.run(&mut ui, vec![kit_let_go(190.0, 50.0, Mods::DEFAULT)]);
    app.run(&mut ui, Vec::new());
    assert!(app.size == 100.0 && app.changes >= 4);
}

#[test]
fn a_splitter_for_what_comes_after_it_goes_the_other_way() {
    let mut ui = kit_ui(400.0, 300.0);
    let mut app = SplitApp { after: true, lying: true, ..SplitApp::DEFAULT };
    app.run(&mut ui, Vec::new());
    assert_eq!(tab_seen(&ui, "two", "").y, 100.0);
    app.run(&mut ui, vec![kit_press(150.0, 99.0, Mods::DEFAULT)]);
    app.run(&mut ui, vec![Event::Move(vec2(150.0, 79.0)), kit_let_go(150.0, 79.0, Mods::DEFAULT)]);
    assert!(app.size == 120.0 && tab_seen(&ui, "two", "").y == 80.0);
    app.run(&mut ui, Vec::new());
    let steps = [
        (Key::Tab, 120.0),
        (Key::Up, 128.0),
        (Key::Down, 120.0),
        (Key::Left, 120.0),
        (Key::Home, 200.0),
        (Key::End, 50.0),
        (Key::Enter, 100.0),
    ];
    for (key, size) in steps {
        app.run(&mut ui, vec![type_key(key, Mods::DEFAULT)]);
        app.run(&mut ui, Vec::new());
        assert_eq!(app.size, size, "{key:?}");
    }
    let line = named(&ui, "Side");
    let said = &ui.said[line.said as usize].meaning;
    assert!(line.role == Role::Separator && said.now == 100.0 && said.max == 200.0);
}
