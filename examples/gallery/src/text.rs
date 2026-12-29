use oxblood::{Len, MONO, Rows, Tone, Ui, Weight, span, style};

use crate::panel;

const WEIGHTS: [Weight; 5] = [Weight::Light, Weight::Regular, Weight::Medium, Weight::Semibold, Weight::Bold];

const LINES: usize = 5000;
const EVENTS: [&str; 5] =
    ["donor signed in", "sample taken", "sample labeled", "stored at 4 degrees", "sent to the lab"];

const SCRIPTS: [&str; 8] = [
    "The quick brown fox",
    "Съешь же ещё этих мягких булок",
    "مرحبا بالعالم",
    "שלום עולם",
    "你好，世界。こんにちは",
    "안녕하세요 세계",
    "नमस्ते दुनिया",
    "👩‍🔬 🩸 🦇 🏴‍☠️",
];

fn log_line(i: usize) -> String {
    format!("{}  {}", i + 1, EVENTS[i * 7 % EVENTS.len()])
}

pub fn page(ui: &mut Ui) {
    let t = ui.theme;
    panel(ui, "Paragraphs", |ui| {
        ui.rich(style().selectable(true).w(Len::Fill), |p| {
            p.text("Text is shaped by the system's own engine and drawn on the graphics card. It can be ", span());
            p.text("bold", span().weight(Weight::Bold));
            p.text(", ", span());
            p.text("italic", span().italic(true));
            p.text(", ", span());
            p.text("underlined", span().underline(true));
            p.text(", in ", span());
            p.text("another color", span().fg(t.ink(Tone::Accent)).weight(Weight::Semibold));
            p.text(" or ", span());
            p.text("another font", span().font(MONO));
            p.text(", it wraps, and all of it can be selected and copied.", span());
        });
        let long = "One line that is much too long for the place it has gets an ellipsis at its end instead of running \
                    out of the window, however narrow that is made by whoever holds the mouse";
        ui.text(long, style().lines(1).fg(t.muted));
    });
    panel(ui, "A log to copy from", |ui| {
        let about = "Drag over several lines, also past the edge, then copy with Ctrl+C.";
        ui.text(about, style().fg(t.muted).size(13.0));
        let log = style().w(Len::Fill).h(154.0).selectable(true).label("Log");
        ui.list("log", LINES, 22.0, Rows::DEFAULT.style(log), |ui, i| {
            ui.text(&log_line(i), style().font(MONO).size(13.0).lines(1));
        });
        ui.copy_rows("log", log_line);
    });
    ui.grid(style().cols(2).gap(24.0), |ui| {
        panel(ui, "Scripts", |ui| {
            for line in SCRIPTS {
                ui.text(line, style().size(17.0));
            }
        });
        panel(ui, "Weights and sizes", |ui| {
            for (i, weight) in WEIGHTS.into_iter().enumerate() {
                ui.text(&format!("Weight {}", i + 1), style().weight(weight).size(13.0 + i as f32 * 5.0));
            }
            ui.text("0123456789 tabular", style().features("tnum"));
            for (i, weight) in WEIGHTS.into_iter().enumerate() {
                ui.text(&format!("let mono = {}", i + 1), style().font(MONO).weight(weight));
            }
        });
    });
}
