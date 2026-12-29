//! A task list without a window, to try `ox` on. It has a host's loop and does its own small layout and hit testing.

use std::{
    io::{self, Write},
    rc::Rc,
    thread,
    time::Duration,
};

use oxblood_core::{
    Checked, Color, Event, Len, Meaning, MonoFonts, NIL, Role, Ui, Vec2, WHITE, arrange, rect, rgb, style, vec2,
};
use oxblood_drive::{Drive, Picture, Turn, picture};

struct Task {
    id: u64,
    title: String,
    done: bool,
}

#[derive(Default)]
struct App {
    tasks: Vec<Task>,
    next: u64,
    /// What the last click went to
    clicked: u64,
    down: u64,
}

impl App {
    fn add(&mut self, title: &str) {
        self.next += 1;
        self.tasks.push(Task { id: self.next, title: title.to_owned(), done: false });
    }

    /// One frame: a click is seen by one more declaration, as with the real input.
    fn frame(&mut self, ui: &mut Ui, events: Vec<Event>, secs: f64) {
        self.clicked = 0;
        for event in events {
            match event {
                Event::Move(p) => ui.input.pointer = p,
                Event::Down { at, .. } => {
                    self.down = hit(ui, at);
                    ui.focus = self.down;
                }
                Event::Up { at, .. } if hit(ui, at) == self.down => self.clicked = self.down,
                Event::Resize { w, h, scale } => {
                    ui.size = vec2(w, h);
                    ui.scale = scale;
                }
                Event::Dark(on) => ui.dark = on,
                _ => {}
            }
        }
        ui.input.hot = hit(ui, ui.input.pointer);
        let again = self.clicked != 0;
        self.declare(ui, secs);
        if again {
            self.declare(ui, 0.0);
        }
    }

    fn declare(&mut self, ui: &mut Ui, secs: f64) {
        ui.begin(vec![], ui.now + secs);
        view(self, ui);
        ui.open.clear();
        place(ui, 0, 0.0, 0.0, ui.size.x, 0.0);
        arrange(ui);
        self.clicked = 0;
    }
}

fn button(clicked: u64, ui: &mut Ui, key: &str, label: &str, disabled: bool) -> bool {
    let mut id = 0;
    let look = style().key(key).role(Role::Button).pressable(true).focusable(true).disabled(disabled);
    ui.row(look.h(Len::Px(28.0)).bg(rgb(0x3b5bdb)), |ui| {
        id = ui.id();
        ui.text(label, style().fg(WHITE));
    });
    id == clicked && !disabled
}

fn view(app: &mut App, ui: &mut Ui) {
    let left = app.tasks.iter().filter(|t| !t.done).count();
    ui.text(&format!("{left} left"), style().key("left").role(Role::Heading).fg(rgb(0xe9ecef)));
    let clicked = app.clicked;
    ui.col(style().key("tasks").role(Role::List).label("Tasks"), |ui| {
        for t in &mut app.tasks {
            ui.each(t.id, |ui| {
                let row = style().key("task").role(Role::Checkbox).label(&t.title).pressable(true);
                ui.row(row.h(Len::Px(28.0)).bg(rgb(0x343a40)), |ui| {
                    if ui.id() == clicked {
                        t.done = !t.done;
                    }
                    let checked = if t.done { Checked::On } else { Checked::Off };
                    ui.describe(Meaning { checked, ..Meaning::DEFAULT });
                    ui.text(&t.title, style().fg(rgb(0xe9ecef)));
                });
            });
        }
    });
    if button(clicked, ui, "add", "Add", false) {
        app.add(&format!("Task {}", app.next + 1));
    }
    if button(clicked, ui, "clear", "Clear done", left == app.tasks.len()) {
        app.tasks.retain(|t| !t.done);
    }
}

/// Everything below each other in `w`, 20 high or as high as it says. `top` is where the parent is.
fn place(ui: &mut Ui, n: u32, x: f32, y: f32, w: f32, top: f32) -> f32 {
    let i = n as usize;
    let mut inside = 0.0;
    let mut at = ui.nodes[i].first;
    let gap = if matches!(ui.nodes[i].style.role, Role::List | Role::Window) { 8.0 } else { 0.0 };
    while at != NIL {
        if inside > 0.0 {
            inside += gap;
        }
        inside += place(ui, at, x + 8.0, y + 4.0 + inside, w - 16.0, y);
        at = ui.nodes[at as usize].next;
    }
    let h = match ui.nodes[i].style.h {
        _ if n == 0 => ui.size.y,
        Len::Px(h) => h,
        _ if inside > 0.0 => inside + 8.0,
        _ => 20.0,
    };
    let r = rect(x, y, w, h);
    ui.nodes[i].rect = if ui.nodes[i].parent == NIL { r } else { rect(8.0, y - top, w, h) };
    let k = &mut ui.kept[ui.nodes[i].kept as usize];
    k.shown = r;
    k.laid = r;
    k.visible = r.intersect(rect(0.0, 0.0, ui.size.x, ui.size.y));
    h
}

fn hit(ui: &Ui, p: Vec2) -> u64 {
    let on = |n: &&oxblood_core::Node| {
        n.style.pressable && !n.style.disabled && ui.kept[n.kept as usize].visible.contains(p)
    };
    ui.nodes.iter().rfind(on).map_or(0, |n| n.id)
}

fn pixel(c: Color) -> u32 {
    let byte = |x: f32| (x * 255.0).round() as u32;
    byte(c.r) << 24 | byte(c.g) << 16 | byte(c.b) << 8 | 0xff
}

/// Backgrounds only, which is enough to see that pictures arrive.
fn draw(ui: &Ui) -> Picture {
    let pixels = |points: f32| (points * ui.scale) as usize;
    let mut out = picture(pixels(ui.size.x), pixels(ui.size.y), 0x212529ff);
    for n in &ui.order {
        let node = &ui.nodes[*n as usize];
        let bg = node.style.bg;
        if !bg.is_set() || bg.a == 0.0 {
            continue;
        }
        let r = ui.kept[node.kept as usize].visible;
        out.paste(&picture(pixels(r.w), pixels(r.h), pixel(bg)), pixels(r.x), pixels(r.y));
    }
    out
}

fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("crash") {
        eprintln!("the disk is on fire");
        return Ok(());
    }
    let mut app = App::default();
    app.add("Buy bread");
    app.add("Water plants");
    let mut ui = Ui::new(Rc::new(MonoFonts));
    ui.size = vec2(320.0, 240.0);
    let mut d = Drive::new();
    let mut out = io::stdout().lock();
    writeln!(out, "printed by the app itself")?;
    app.frame(&mut ui, vec![], 0.0);
    let mut lines = io::stdin().lines();
    loop {
        match d.turn(&mut ui) {
            Turn::Listen => match lines.next() {
                Some(line) => d.hear(&line?),
                None => return Ok(()),
            },
            Turn::Frame { events, secs, real } => {
                if real {
                    thread::sleep(Duration::from_secs_f64(secs));
                }
                app.frame(&mut ui, events, secs);
            }
            Turn::Look => {
                let Picture { w, h, rgba } = draw(&ui);
                d.see(w, h, rgba);
            }
            Turn::Say(line) => writeln!(out, "{line}")?,
            Turn::Quit => return Ok(()),
        }
    }
}
