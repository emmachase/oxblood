use std::rc::Rc;

use crate::{test_support::*, *};

fn mono() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

defaults! {
    struct InkApp {
        color: Color = rgb(0xff0000),
        changes: u32 = 0,
        alpha: bool = false,
        field: bool = false,
    }
}

impl InkApp {
    /// 200 wide: an area of 160, then strips of 24 with 4 between them.
    fn view(&mut self, ui: &mut Ui) {
        let how = Coloring::DEFAULT.alpha(self.alpha);
        let hit = if self.field {
            ui.color_field("Ink", &mut self.color, how)
        } else {
            let how = how.swatches(vec![rgb(0x00ff00), rgb(0x0000ff)]).style(style().w(200.0));
            ui.color_picker("Ink", &mut self.color, how)
        };
        self.changes += u32::from(hit);
    }

    fn run(&mut self, ui: &mut Ui, events: Vec<Event>) {
        kit_frame(ui, events, ui.now + 0.5, |ui| self.view(ui));
    }

    fn press(&mut self, ui: &mut Ui, x: f32, y: f32) {
        self.run(ui, vec![kit_press(x, y, Mods::DEFAULT)]);
        self.run(ui, vec![kit_let_go(x, y, Mods::DEFAULT)]);
        self.run(ui, Vec::new());
    }

    fn key(&mut self, ui: &mut Ui, key: Key) {
        self.run(ui, vec![type_key(key, Mods::DEFAULT)]);
    }

    fn hex(&self) -> String {
        color_hex(self.color, true)
    }
}

fn said<'a>(ui: &'a Ui, name: &str) -> &'a Meaning {
    &ui.said[named(ui, name).said as usize].meaning
}

#[test]
fn colors_to_hue_saturation_and_brightness_and_back() {
    let k = rgb(0x336699).to_hsv();
    // 153 is the most, 102 less is 2/3, and blue to cyan by half
    assert!(near_to(k.h * 360.0, 210.0) && near_to(k.s, 0.6667) && near_to(k.v, 0.6));
    for hex in [0x336699, 0xd11f3a, 0xffffff, 0x000000, 0x808080, 0x00ff00, 0xff00ff, 0x123456] {
        assert_eq!(color_hex(rgb(hex).to_hsv().color(), false), color_hex(rgb(hex), false));
    }
}

#[test]
fn colors_are_written_and_read_as_hex() {
    assert_eq!(color_hex(rgb(0xd11f3a), true), "#d11f3a");
    assert_eq!(color_hex(rgba(0xd11f3a80), true), "#d11f3a80");
    assert_eq!(color_hex(rgba(0xd11f3a80), false), "#d11f3a");
    let good = [("#D11F3A", "#d11f3a"), ("  d11f3a80 ", "#d11f3a80"), ("#fa0", "#ffaa00"), ("fa08", "#ffaa0088")];
    for (text, hex) in good {
        assert_eq!(color_hex(parse_color(text).unwrap(), true), hex);
    }
    for text in ["", "#", "12", "12345", "#12345g", "1#23456", "1234567", "é12345"] {
        assert!(parse_color(text).is_none());
    }
}

#[test]
fn pressing_the_area_and_the_strips_chooses_a_color() {
    let mut ui = kit_ui(400.0, 300.0);
    let mut app = InkApp::DEFAULT;
    app.run(&mut ui, Vec::new());
    assert_eq!(app.changes, 0);
    app.press(&mut ui, 100.0, 80.0);
    // Half of both: 127.5, and half of that less
    assert_eq!(app.hex(), "#804040");
    assert_eq!(app.changes, 1);
    let thumb = tab_seen(&ui, "thumb", "").center();
    assert!(near_to(thumb.x, 100.0) && near_to(thumb.y, 80.0));
    // Green is at a third
    app.press(&mut ui, 66.7, 176.0);
    assert_eq!(app.hex(), "#408040");
    // Dragged beyond the corner it's grey, which keeps the hue
    app.run(&mut ui, vec![kit_press(100.0, 80.0, Mods::DEFAULT)]);
    app.run(&mut ui, vec![Event::Move(vec2(-50.0, 40.0)), kit_let_go(-50.0, 40.0, Mods::DEFAULT)]);
    assert_eq!(app.hex(), "#bfbfbf");
    app.press(&mut ui, 199.99, 0.0);
    assert_eq!(app.hex(), "#00ff00");
}

#[test]
fn the_keyboard_changes_a_color_by_hex_too() {
    let mut ui = kit_ui(400.0, 300.0);
    let mut app = InkApp { alpha: true, ..InkApp::DEFAULT };
    app.run(&mut ui, Vec::new());
    app.key(&mut ui, Key::Tab);
    app.key(&mut ui, Key::PageDown);
    app.run(&mut ui, Vec::new());
    assert_eq!(app.hex(), "#e60000");
    assert_eq!(ui.focus, named(&ui, "Saturation and brightness").id);
    app.key(&mut ui, Key::Tab);
    for _ in 0..60 {
        app.key(&mut ui, Key::Right);
    }
    assert_eq!(app.hex(), "#e6e600");
    assert_eq!(said(&ui, "Hue").now, 60.0);
    app.key(&mut ui, Key::Tab);
    app.key(&mut ui, Key::Home);
    app.run(&mut ui, Vec::new());
    assert_eq!(app.color.a, 0.0);
    // Typing over the text, which is all selected
    app.key(&mut ui, Key::Tab);
    assert_eq!(ui.focus, named(&ui, "Hex").id);
    app.run(&mut ui, vec![type_key(Key::A, WITH_CTRL)]);
    for c in ["#", "1", "2", "3"] {
        app.run(&mut ui, vec![Event::Text(c.into())]);
    }
    app.run(&mut ui, Vec::new());
    assert_eq!(app.hex(), "#112233");
    // And the first swatch
    app.key(&mut ui, Key::Tab);
    app.key(&mut ui, Key::Enter);
    app.run(&mut ui, Vec::new());
    assert_eq!(app.hex(), "#00ff00");
    assert_eq!(said(&ui, "#00ff00").checked, Checked::On);
}

#[test]
fn a_color_field_opens_a_picker_that_escape_closes() {
    let mut ui = kit_ui(400.0, 500.0);
    let mut app = InkApp { field: true, ..InkApp::DEFAULT };
    app.run(&mut ui, Vec::new());
    let b = named(&ui, "Ink");
    assert!(b.role == Role::Button && said(&ui, "Ink").value == "#ff0000" && named(&ui, "Hue").id == 0);
    let at = b.bounds.center();
    app.press(&mut ui, at.x, at.y);
    let hue = named(&ui, "Hue");
    assert_ne!(hue.id, 0);
    app.press(&mut ui, hue.bounds.x + hue.bounds.w / 3.0, hue.bounds.center().y);
    assert_eq!(app.hex(), "#00ff00");
    assert_eq!(app.changes, 1);
    app.key(&mut ui, Key::Escape);
    for _ in 0..3 {
        app.run(&mut ui, Vec::new());
    }
    assert_eq!(named(&ui, "Hue").id, 0);
}

#[test]
fn no_color_and_one_thats_too_bright_stay_until_another_is_chosen() {
    for mut ink in [NO_COLOR, Color { r: 2.0, g: 0.5, b: 0.0, a: 1.0 }] {
        let mut ui = mono();
        let mut changes = 0;
        let view = |ui: &mut Ui, ink: &mut Color, changes: &mut u32| {
            *changes += u32::from(ui.color_picker("Ink", ink, Coloring::DEFAULT));
        };
        kit_run(&mut ui, Vec::new(), |ui| view(ui, &mut ink, &mut changes));
        assert_eq!(changes, 0);
        let at = kit_sem(&ui, Role::Slider, "Saturation and brightness", 0).bounds.center();
        kit_run(&mut ui, vec![press_at(at.x, at.y, 1)], |ui| view(ui, &mut ink, &mut changes));
        assert!(changes == 1 && ink.a == 1.0 && ink.r <= 1.0);
    }
}
