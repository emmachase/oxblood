//! What the counter leaves out: an own title bar, something that moves, another thread, a question to the system.

use std::thread;

use oxblood as ox;
use oxblood::{Answer, BAR, Justify, Len, Question, TrayIcon, Ui, WindowButtons, style};

/// How long the window moves something at first, in seconds.
const MOVING: f64 = 1.0;

fn main() {
    let mut win = ox::open(ox::window("Sample", 400.0, 200.0).own_bar(true));
    if !win.single("oxblood-sample") {
        return;
    }
    let (outbox, inbox) = win.inbox();
    let task = thread::spawn(move || outbox.send("from a task"));

    let start = win.ui.now;
    let mut count = 0;
    let mut told = false;
    let mut dark = true;
    let mut has_tray = false;
    while win.frame() {
        for message in inbox.take() {
            eprintln!("heard {message}");
        }
        for key in ["open", "menu", "tray", "oxblood-sample"] {
            let Some(answer) = win.ui.answer(key) else { continue };
            eprintln!("{key} {}", said(&answer));
            match (key, answer) {
                ("tray", Answer::Item(2)) => win.close(),
                ("tray" | "oxblood-sample", _) => win.show(),
                _ => {}
            }
        }
        // Closing it leaves the icon
        if win.closing && has_tray {
            win.keep_open();
            win.hide();
        }
        if win.ui.dark != dark {
            dark = win.ui.dark;
            eprintln!("dark {dark}");
        }
        count += 1;
        let secs = win.ui.now - start;
        if secs < MOVING {
            win.ui.awake = true;
        } else if !told {
            eprintln!("{count} frames");
            told = true;
        }
        match view(&mut win.ui, (secs / MOVING).min(1.0) as f32) {
            Wish::Tray => {
                win.tray("tray", "Sample", &["&Show", "", "Quit"], &TrayIcon::default());
                has_tray = true;
            }
            Wish::Notify => win.notify("Sample", "Press this"),
            Wish::Nothing => {}
        }
    }
    let _ = task.join();
}

/// What needs the window and not only the tree.
enum Wish {
    Nothing,
    Tray,
    Notify,
}

fn said(answer: &Answer) -> String {
    match answer {
        Answer::Paths(paths) => paths.join("|"),
        Answer::Item(n) => format!("item {n}"),
        Answer::Cancelled => "cancelled".into(),
    }
}

fn view(ui: &mut Ui, part: f32) -> Wish {
    let t = ui.theme;
    let mut wish = Wish::Nothing;
    ui.col(style().fill().bg(t.bg), |ui| {
        ui.row(style().key(BAR).w(Len::Fill).h(30.0).justify(Justify::End), |ui| {
            ui.window_buttons(WindowButtons::DEFAULT);
        });
        ui.block(style().w(400.0 * part).h(50.0).bg(t.accent));
        ui.row(style(), |ui| {
            if ui.button("Open", style().w(80.0)) {
                let (title, kinds, folder) = ("Open".into(), Vec::new(), String::new());
                ui.ask("open", Question::OpenFile { title, kinds, many: false, folder });
            }
            if ui.button("Menu", style().w(80.0)) {
                ui.ask("menu", Question::Menu { items: ["&Copy", "", "Paste"].map(String::from).into() });
            }
            if ui.button("Tray", style().w(80.0)) {
                wish = Wish::Tray;
            }
            if ui.button("Notify", style().w(80.0)) {
                wish = Wish::Notify;
            }
        });
    });
    wish
}
