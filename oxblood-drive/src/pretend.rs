//! Building trees by hand for the tests of this crate: what layout, motion and input fill in is given.

use std::rc::Rc;

use oxblood_core::{
    Answer, Event, Meaning, MonoFonts, NIL, Phase, Place, Question, Rect, Request, Role, Style, Theme, Ui, Vec2,
    arrange, rect, style, vec2,
};

use crate::*;

/// Declares one frame. Everything after declaring is left out: the body gives nodes their place with [`put`].
pub(crate) fn hand_made(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ui.begin(vec![], ui.now + 0.016);
    put_open(ui, 0.0, 0.0, ui.size.x, ui.size.y);
    body(ui);
    ui.open.clear();
    arrange(ui);
    ui.again = false;
}

/// Puts the node declared last at a place in the window, all of it visible.
pub(crate) fn put(ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) {
    put_node(ui, ui.nodes.len() - 1, rect(x, y, w, h));
}

/// Puts the open node somewhere.
pub(crate) fn put_open(ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) {
    put_node(ui, ui.here() as usize, rect(x, y, w, h));
}

fn put_node(ui: &mut Ui, n: usize, r: Rect) {
    let parent = ui.nodes[n].parent;
    let origin = if parent == NIL { Rect::DEFAULT } else { kept(ui, parent).shown };
    ui.nodes[n].rect = rect(r.x - origin.x, r.y - origin.y, r.w, r.h);
    let k = &mut ui.kept[ui.nodes[n].kept as usize];
    k.shown = r;
    k.laid = r;
    k.visible = r;
}

/// The kept half of the open node.
pub(crate) fn kept_here(ui: &mut Ui) -> &mut Kept {
    let k = node(ui, ui.here()).kept;
    &mut ui.kept[k as usize]
}

/// An app with everything the driver has to deal with, and the parts of a host and a router it needs.
#[derive(Default)]
pub(crate) struct Pretend {
    pub count: u64,
    pub dialog: bool,
    pub name: String,
    /// Slides in from this far left
    pub slide: f32,
    /// Awake for ever without going anywhere, like a spinner
    pub spin: bool,
    /// On its way for ever
    pub stuck: bool,
    /// The view changes something each time
    pub dirty: bool,
    /// It doesn't care for the system's theme
    pub always_dark: bool,
    /// Has a picture without a name in windows between these widths
    pub breaks: Vec2,
    pub clicked: u64,
    pub down: u64,
    pub typed: String,
    /// Events in short
    pub heard: String,
    pub dragged: Vec2,
    pub pictures: usize,
    /// Copies something and wants it back
    pub asks: bool,
    pub question: Option<Question>,
    /// A toast that goes away at this time, 0 for none
    pub toast_until: f64,
}

fn pretend_scroll(ui: &Ui) -> f32 {
    ui.kept.iter().find(|k| k.scroll_max.y > 0.0).map_or(0.0, |k| k.scroll.y)
}

/// What's on top there and reacts, the last one declared.
fn pretend_hit(ui: &Ui, p: Vec2) -> Option<&Node> {
    all_nodes(ui).rfind(|n| node(ui, *n).style.pressable && kept(ui, *n).visible.contains(p)).map(|n| node(ui, n))
}

impl Pretend {
    fn view(&mut self, ui: &mut Ui) {
        ui.theme = if ui.dark || self.always_dark { Theme::dark() } else { Theme::light() };
        if self.dirty {
            self.count += 1;
        }
        ui.text(&self.count.to_string(), style().key("count").size(48.0));
        put(ui, 20.0, 10.0, 60.0, 50.0);
        if ui.size.x > self.breaks.x && ui.size.x < self.breaks.y {
            ui.block(style().key("pic").role(Role::Image));
            put(ui, 100.0, 10.0, 20.0, 20.0);
        }
        ui.row(style().key("bar").gap(8.0), |ui| {
            put_open(ui, 20.0, 70.0, 300.0, 32.0);
            if self.button(ui, "less", "Less", 20.0, 70.0, self.count == 0) {
                self.count -= 1;
            }
            if self.button(ui, "more", "More", 110.0, 70.0, false) {
                self.count += 1;
            }
            if self.button(ui, "ask", "Ask", 200.0, 70.0, false) {
                self.dialog = true;
                self.slide = 60.0;
            }
        });
        let field = style().key("name").label("Name").role(Role::TextField).focusable(true).pressable(true);
        ui.row(field, |ui| {
            put_open(ui, 20.0, 120.0, 200.0, 30.0);
            self.name += &std::mem::take(&mut self.typed);
            ui.describe(Meaning { value: (&self.name).into(), placeholder: "Your name".into(), ..Meaning::DEFAULT });
        });
        let scrolled = pretend_scroll(ui);
        ui.col(style().key("list").role(Role::List).label("Lines").scroll_y(true), |ui| {
            put_open(ui, 20.0, 170.0, 200.0, 100.0);
            kept_here(ui).scroll_max.y = 100.0;
            for i in 0..5 {
                let line = style().key(format!("l{i}")).role(Role::ListItem).label(format!("Line {i}"));
                ui.row(line.pressable(true), |ui| {
                    let r = rect(20.0, 170.0 + i as f32 * 40.0 - scrolled, 200.0, 40.0);
                    put_open(ui, r.x, r.y, r.w, r.h);
                    kept_here(ui).visible = r.intersect(rect(20.0, 170.0, 200.0, 100.0));
                });
            }
        });
        if self.dialog {
            let dialog = style().key("dlg").role(Role::Dialog).label("Sure?").modal(true).pressable(true);
            ui.col(dialog.place(Place::Center), |ui| {
                put_open(ui, 100.0 - self.slide, 50.0, 200.0, 100.0);
                kept_here(ui).moving = self.slide > 0.0;
                if self.button(ui, "yes", "Yes", 120.0, 100.0, false) {
                    self.dialog = false;
                }
            });
        }
        if self.toast_until > ui.now {
            ui.text("Saved", style().key("toast").role(Role::Status));
            put(ui, 300.0, 270.0, 80.0, 20.0);
            ui.wake_in(self.toast_until - ui.now);
        }
        self.slide = (self.slide - 10.0).max(0.0);
        ui.unsettled = self.slide > 0.0 || self.stuck;
        ui.awake = ui.unsettled || self.spin;
    }

    fn button(&self, ui: &mut Ui, key: &str, label: &str, x: f32, y: f32, disabled: bool) -> bool {
        let look = style().key(key).role(Role::Button).pressable(true).focusable(true).disabled(disabled);
        ui.row(look, |ui| {
            put_open(ui, x, y, 80.0, 32.0);
            ui.text(label, Style::DEFAULT);
            put(ui, x + 10.0, y + 8.0, 40.0, 16.0);
        });
        ui.nodes[ui.nodes.len() - 2].id == self.clicked
    }

    fn route(&mut self, ui: &mut Ui, events: Vec<Event>) {
        self.clicked = 0;
        for event in events {
            match event {
                Event::Move(p) => ui.input.pointer = p,
                Event::Down { clicks, .. } => {
                    let hit = pretend_hit(ui, ui.input.pointer).map(|n| (n.id, n.style.focusable));
                    self.down = hit.map_or(0, |(id, _)| id);
                    if let Some((id, focusable)) = hit {
                        ui.focus = if focusable { id } else { 0 };
                    }
                    self.heard += &format!("down{clicks} ");
                }
                Event::Up { at, .. } => {
                    self.dragged = at;
                    if pretend_hit(ui, at).is_some_and(|n| n.id == self.down) {
                        self.clicked = self.down;
                    }
                    self.heard += "up ";
                }
                Event::KeyDown { mods, .. } => self.heard += if mods.ctrl { "ctrl+key " } else { "key " },
                Event::Text(text) => {
                    self.typed += &text;
                    self.heard += &format!("'{text}' ");
                }
                Event::Wheel { dy, .. } => {
                    for k in ui.kept.iter_mut().filter(|k| k.scroll_max.y > 0.0) {
                        k.scroll.y = (k.scroll.y + dy).clamp(0.0, k.scroll_max.y);
                        k.scroll_to = k.scroll;
                    }
                }
                Event::Resize { w, h, scale } => {
                    ui.size = vec2(w, h);
                    ui.scale = scale;
                }
                Event::Dark(on) => ui.dark = on,
                Event::Answer { key, answer } => {
                    self.heard += &match answer {
                        Answer::Paths(paths) => format!("{key}: {} ", paths.join("|")),
                        Answer::Item(i) => format!("{key}: item {i} "),
                        Answer::Cancelled => format!("{key}: cancelled "),
                    };
                }
                Event::Pinch { scale, phase: Phase::Moving, .. } => self.heard += &format!("pinch {} ", num(scale)),
                Event::Paste(text) => self.heard += &format!("paste '{text}' "),
                _ => {}
            }
        }
        ui.input.hot = pretend_hit(ui, ui.input.pointer).map_or(0, |n| n.id);
    }

    fn frame(&mut self, ui: &mut Ui, events: Vec<Event>, secs: f64) {
        self.route(ui, events);
        let hot = ui.input.hot;
        ui.begin(vec![], ui.now + secs);
        ui.input.hot = hot;
        put_open(ui, 0.0, 0.0, ui.size.x, ui.size.y);
        self.view(ui);
        if std::mem::take(&mut self.asks) {
            ui.requests.push(Request::Copy("abc".into()));
            ui.requests.push(Request::Paste);
        }
        if let Some(question) = self.question.take() {
            ui.requests.push(Request::Ask { key: "file".into(), question });
        }
        ui.open.clear();
        ui.again = false;
        // What the click changed is declared again before anything is told
        if self.clicked != 0 {
            self.clicked = 0;
            self.frame(ui, vec![], 0.0);
        }
    }

    /// Plays the host until the command is answered, and gives the answer.
    pub(crate) fn does(&mut self, d: &mut Drive, ui: &mut Ui, line: &str) -> String {
        if ui.frame == 0 {
            self.frame(ui, vec![], 0.0);
        }
        let mut answer = String::new();
        let mut asked = false;
        loop {
            match d.turn(ui) {
                Turn::Listen if asked => return answer,
                Turn::Listen => {
                    asked = true;
                    d.hear(line);
                }
                Turn::Quit => return "quit".into(),
                Turn::Say(text) => answer = text,
                Turn::Look => {
                    self.pictures += 1;
                    let (w, h) = ((ui.size.x * ui.scale) as usize, (ui.size.y * ui.scale) as usize);
                    d.see(w, h, picture(w, h, 0x204060ff).rgba);
                }
                Turn::Frame { events, secs, .. } => self.frame(ui, events, secs),
            }
        }
    }

    /// The text of the answer, or `refused: ` and why.
    pub(crate) fn says(&mut self, d: &mut Drive, ui: &mut Ui, line: &str) -> String {
        let a = Answered::parse(&self.does(d, ui, line)).expect("an answer");
        if a.ok { a.text } else { format!("refused: {}", a.text) }
    }
}

pub(crate) fn small_window() -> Ui {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    ui.size = vec2(400.0, 300.0);
    ui
}

/// A button at a place in the window.
pub(crate) fn press(ui: &mut Ui, key: &str, x: f32, y: f32, w: f32, h: f32) {
    ui.row(style().key(key).label("Go").role(Role::Button).pressable(true), |ui| put_open(ui, x, y, w, h));
}
