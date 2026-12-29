//! `window [own]`: the loop of an app in its simplest form, on the three parts for macOS. It lists every event it gets and
//! has buttons for dialogs and a menu, for a person to try them. `own` draws into the title bar.

#[cfg(target_os = "macos")]
fn main() {
    if let Err(why) = sample::run() {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This needs macOS.");
}

#[cfg(target_os = "macos")]
mod sample {
    use std::error::Error;
    use std::rc::Rc;

    use oxblood_core::{
        Align, Answer, Event, FieldOptions, FileKind, Justify, Len, NEVER, Outcome, Phase, Question, Request, Theme,
        Tone, Ui, Weight, rect, style,
    };
    use oxblood_mac::cocoa::{self, Area, FOREVER, Part, Show, Window};
    use oxblood_mac::coretext::SystemFonts;
    use oxblood_mac::metal::{Gpu, Options};

    struct App {
        name: String,
        clicks: u32,
        dark: bool,
        /// What happened last, the newest first
        log: Vec<String>,
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        let own_bar = cocoa::started_with("own");
        let win = Window::open(cocoa::Options {
            title: "Sample".into(),
            w: 560.0,
            h: 520.0,
            min_w: 300.0,
            min_h: 200.0,
            own_bar,
            ..cocoa::Options::default()
        })?;
        // SAFETY: the layer lives as long as the window, which is dropped after this
        let gpu = unsafe { Gpu::window(win.layer(), 1, 1, Options { debug: true, ..Options::default() }) };
        let mut gpu = gpu.map_err(|e| format!("{}: {}", e.what, e.code))?;
        gpu.use_blur();
        gpu.use_images();
        gpu.set_text(1.0, 0.0);
        let fonts = Rc::new(SystemFonts::new());
        let mut app = App { name: "Type here".into(), clicks: 0, dark: false, log: Vec::new() };
        let mut ui = Ui::new(fonts.clone());
        let mut shown = false;
        let mut open = true;
        while open {
            let mut events = win.events();
            for e in &events {
                match e {
                    Event::Close => open = false,
                    Event::Dark(on) => app.dark = *on,
                    _ => {}
                }
                app.note(e);
            }
            ui.theme = if app.dark { Theme::dark() } else { Theme::light() };
            for _ in 0..3 {
                ui.begin(std::mem::take(&mut events), cocoa::seconds());
                app.view(&mut ui, own_bar);
                let outcome = ui.finish();
                for request in &ui.requests {
                    carry_out(&win, request);
                }
                if outcome != Outcome::Again {
                    break;
                }
            }
            ui.again = false;
            if !ui.scene.same {
                gpu.hidden = win.is_hidden();
                gpu.with_window = win.is_resizing();
                let drawn = gpu.render(&ui.scene).map_err(|e| format!("{}: {}", e.what, e.code))?;
                if drawn.lost {
                    ui.resend()
                } else {
                    ui.sent()
                }
                for message in gpu.messages() {
                    eprintln!("{message}");
                }
            }
            win.presented();
            if !shown {
                if own_bar {
                    win.areas(&[Area { part: Part::Bar, rect: rect(0.0, 0.0, 4000.0, 32.0) }]);
                }
                win.show(Show::Usual);
                shown = true;
            }
            if ui.awake && !win.is_hidden() {
                if !win.wait_for_refresh(0.1) {
                    gpu.wait_for_frame();
                }
            } else {
                let secs = if ui.wake_at >= NEVER { FOREVER } else { ui.wake_at - cocoa::seconds() };
                cocoa::wait([&win], secs);
            }
        }
        eprintln!("fonts: '{}'", fonts.failure());
        // It draws into the window
        drop(gpu);
        Ok(())
    }

    fn carry_out(win: &Window, request: &Request) {
        match request {
            Request::Copy(text) => win.to_clipboard(text),
            Request::Paste => win.ask_clipboard(),
            Request::Cursor(cursor) => win.cursor(*cursor),
            Request::Ime(caret) => win.ime(*caret),
            Request::OpenUrl(url) => win.open_url(url),
            Request::Title(text) => win.title(text),
            Request::Ask { key, question } => win.ask(key, question),
        }
    }

    const LINES_SHOWN: usize = 14;

    impl App {
        fn note(&mut self, e: &Event) {
            let first = |paths: &[String]| paths.first().cloned().unwrap_or_default();
            let line = match e {
                Event::Move(_) => return,
                Event::Leave => "leave".into(),
                Event::Down { at, clicks, .. } => format!("down {} {}, {clicks}", at.x, at.y),
                Event::Up { at, .. } => format!("up {} {}", at.x, at.y),
                Event::Wheel { dx, dy, precise, phase, .. } => {
                    let how = match phase {
                        Phase::Notch => "notch",
                        Phase::Moving => "moving",
                        Phase::Coasting => "coasting",
                        Phase::Ended => "ended",
                    };
                    format!("wheel {dx} {dy}, precise {precise}, {how}")
                }
                Event::Pinch { scale, .. } => format!("pinch {scale}"),
                Event::KeyDown { key, mods, repeat } => format!("key {}{}, again {repeat}", mods.text(), key.name()),
                Event::KeyUp { key, .. } => format!("key up {}", key.name()),
                Event::Text(text) => format!("text '{text}'"),
                Event::Compose { text, caret } => format!("compose '{text}' {caret}"),
                Event::Paste(text) => format!("paste '{text}'"),
                Event::Resize { w, h, scale } => format!("size {w} {h} at {scale}"),
                Event::Focus(on) => format!("focus {on}"),
                Event::Drop { paths, .. } => format!("drop {}: {}", paths.len(), first(paths)),
                Event::Dark(on) => format!("dark {on}"),
                Event::ReducedMotion(on) => format!("reduced motion {on}"),
                Event::Close => "close".into(),
                Event::Visible(on) => format!("visible {on}"),
                Event::Answer { key, answer: Answer::Paths(paths) } => {
                    format!("{key}: {} paths, {}", paths.len(), first(paths))
                }
                Event::Answer { key, answer: Answer::Item(n) } => format!("{key}: item {n}"),
                Event::Answer { key, answer: Answer::Cancelled } => format!("{key}: cancelled"),
            };
            self.log.insert(0, line);
            self.log.truncate(LINES_SHOWN);
        }

        fn view(&mut self, ui: &mut Ui, own_bar: bool) {
            let all = style().w(Len::Fill).h(Len::Fill);
            ui.col(all.clone().bg(ui.theme.bg), |ui| {
                if own_bar {
                    let bar = style().w(Len::Fill).h(32.0).align(Align::Center).justify(Justify::Center);
                    ui.row(bar, |ui| ui.text("An own title bar", style()));
                }
                ui.col(all.clone().pad(16.0).gap(10.0), |ui| {
                    let greeting = "\u{4f60}\u{597d} \u{1f600} \u{645}\u{631}\u{62d}\u{628}\u{627}";
                    ui.text(&format!("Sample {} {greeting}", self.clicks), style().size(24.0).weight(Weight::Bold));
                    ui.text_field("name", &mut self.name, FieldOptions::DEFAULT);
                    ui.row(style().gap(8.0), |ui| {
                        if ui.button("Count", style().tone(Tone::Accent)) {
                            self.clicks += 1;
                        }
                        ask_buttons(ui);
                    });
                    ui.col(all.clone().scroll_y(true).gap(2.0), |ui| {
                        for line in &self.log {
                            ui.text(line, style().size(12.0));
                        }
                        for i in 0..60 {
                            ui.text(&format!("Line {i} to scroll"), style().size(12.0));
                        }
                    });
                });
            });
        }
    }

    fn ask_buttons(ui: &mut Ui) {
        let nothing = String::new;
        if ui.button("Open", style()) {
            let pictures = FileKind { name: "Pictures".into(), endings: vec!["png".into(), "jpg".into()] };
            let title = "Any pictures?".into();
            ui.ask("open", Question::OpenFile { title, kinds: vec![pictures], many: true, folder: nothing() });
        }
        if ui.button("Save", style()) {
            let name = "sample.txt".into();
            ui.ask("save", Question::SaveFile { title: nothing(), kinds: Vec::new(), name, folder: nothing() });
        }
        if ui.button("Folder", style()) {
            ui.ask("folder", Question::PickFolder { title: nothing(), folder: nothing() });
        }
        if ui.button("Menu", style()) {
            ui.ask("menu", Question::Menu { items: vec!["One".into(), nothing(), "Two".into()] });
        }
    }
}
