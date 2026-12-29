use oxblood::{Align, Checked, Justify, Len, Steps, Tone, Ui, Weight, look, range, style};

use crate::panel;

pub struct Controls {
    clicks: u64,
    bold: bool,
    italic: bool,
    news: bool,
    all: Checked,
    plan: usize,
    wifi: bool,
    gift: Gift,
    remind: bool,
    align: usize,
    volume: f32,
    low: f32,
    high: f32,
    guests: f32,
    gain: f32,
    stars: usize,
    tags: Vec<&'static str>,
    urgent: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            clicks: 0,
            bold: true,
            italic: false,
            news: true,
            all: Checked::Mixed,
            plan: 1,
            wifi: true,
            gift: Gift::Whole,
            remind: true,
            align: 0,
            volume: 0.6,
            low: 20.0,
            high: 70.0,
            guests: 2.0,
            gain: 0.3,
            stars: 4,
            tags: vec!["Plasma", "Platelets", "Whole"],
            urgent: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gift {
    Whole,
    Plasma,
    Platelets,
}

const DROP: &str = "M12 2.5C9 7 5.5 10.8 5.5 15a6.5 6.5 0 0 0 13 0C18.5 10.8 15 7 12 2.5z";
const FLASK: &str = "M9 3h6v2h-1v4.5l5 8.5a2 2 0 0 1-1.7 3H6.7A2 2 0 0 1 5 18l5-8.5V5H9z";
const DOTS: &str =
    "M8 5a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM17 8a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM11 14a3 3 0 1 0 0 6 3 3 0 0 0 0-6z";
const PLUS: &str = "M11 5h2v6h6v2h-6v6h-2v-6H5v-2h6z";

const GIFTS: [(Gift, &str, &str, &str); 3] = [
    (Gift::Whole, DROP, "Whole blood", "10 minutes"),
    (Gift::Plasma, FLASK, "Plasma", "45 minutes"),
    (Gift::Platelets, DOTS, "Platelets", "2 hours"),
];

pub fn page(c: &mut Controls, ui: &mut Ui) {
    panel(ui, "Buttons", |ui| buttons(c, ui));
    ui.grid(style().cols(2).gap(24.0), |ui| {
        panel(ui, "Choices", |ui| {
            ui.checkbox("Send me news", &mut c.news, style());
            ui.checkbox_mixed("Everything", &mut c.all, style());
            ui.switch("Wi-Fi", &mut c.wifi, style());
            ui.radio_group("Plan", &mut c.plan, &["Monthly", "Yearly", "For life"], style());
            ui.segmented("Align", &mut c.align, &["Left", "Center", "Right"], style());
        });
        panel(ui, "Amounts", |ui| {
            ui.slider("Volume", &mut c.volume, range(0.0, 1.0, Steps::DEFAULT), style());
            let prices = range(0.0, 100.0, Steps::DEFAULT.step(5.0));
            ui.range_slider("Price", &mut c.low, &mut c.high, prices, style());
            ui.row(style().gap(24.0).wrap(true).align(Align::Center), |ui| {
                ui.stepper("Guests", &mut c.guests, range(1.0, 9.0, Steps::DEFAULT.step(1.0)), style());
                ui.knob("Gain", &mut c.gain, range(0.0, 1.0, Steps::DEFAULT), style());
                ui.rating("Rating", &mut c.stars, 5, style());
            });
        });
        panel(ui, "Progress", |ui| {
            ui.progress("Upload", c.volume, style());
            ui.progress_busy("Searching", style());
            ui.row(style().gap(20.0).align(Align::Center), |ui| {
                ui.progress_ring("Storage", c.volume, style());
                ui.spinner("Loading", style());
                ui.skeleton(style().w(Len::Fill).h(18.0));
            });
        });
        panel(ui, "Choices with more in them", |ui| gifts(c, ui));
        panel(ui, "Small things", |ui| small_things(c, ui));
    });
}

fn buttons(c: &mut Controls, ui: &mut Ui) {
    ui.row(style().gap(10.0).wrap(true).align(Align::Center), |ui| {
        if ui.button("Donate", style().accent()) {
            c.clicks += 1;
        }
        if ui.button("Plain", style()) {
            c.clicks += 1;
        }
        if ui.button("Good", style().tone(Tone::Good)) {
            c.clicks += 1;
        }
        if ui.button("Danger", style().tone(Tone::Danger)) {
            c.clicks += 1;
        }
        if ui.button("Quiet", style().tone(Tone::Quiet)) {
            c.clicks += 1;
        }
        ui.button("Disabled", style().disabled(true));
        if ui.icon_button("Add", PLUS, style()) {
            c.clicks += 1;
        }
        ui.button_group(style(), |ui| {
            ui.toggle_button("Bold", &mut c.bold, style());
            ui.toggle_button("Italic", &mut c.italic, style());
        });
        if ui.link("A link", style()) {
            c.clicks += 1;
        }
        ui.badge(&c.clicks.to_string(), style().accent());
        ui.key_hint("Ctrl+K", style());
    });
}

fn gifts(c: &mut Controls, ui: &mut Ui) {
    let t = ui.theme;
    ui.choices("Donation", style().gap(8.0), |ui| {
        for (gift, icon, name, detail) in GIFTS {
            let on = c.gift == gift;
            let card = style().key(name).pad(10.0).border(1.0).hover(look().border_color(t.muted));
            let card = card.border_color(if on { t.accent } else { t.line }).bg(if on { t.picked() } else { t.panel });
            ui.choice(card, |ui| {
                ui.choose(&mut c.gift, gift);
                ui.icon(icon, style().w(22.0).h(22.0).fg(if on { t.ink(Tone::Accent) } else { t.muted }));
                ui.col(style().w(Len::Fill), |ui| {
                    ui.text(name, style().weight(Weight::Medium));
                    ui.text(detail, style().fg(t.muted).size(12.0));
                });
                ui.choice_mark();
            });
        }
    });
    ui.choice(style().w(Len::Fill).justify(Justify::Between), |ui| {
        ui.flip(&mut c.remind);
        ui.col(style(), |ui| {
            ui.text("Remind me", style());
            ui.text("A day before", style().fg(t.muted).size(12.0));
        });
        ui.choice_mark();
    });
}

fn small_things(c: &mut Controls, ui: &mut Ui) {
    let t = ui.theme;
    ui.row(style().gap(8.0).wrap(true).align(Align::Center), |ui| {
        let mut gone = None;
        for (i, tag) in c.tags.iter().enumerate() {
            if ui.tag(tag, style()) {
                gone = Some(i);
            }
        }
        if let Some(i) = gone {
            c.tags.remove(i);
        }
        ui.chip("Urgent", &mut c.urgent, style());
    });
    ui.separator(style());
    ui.row(style().gap(10.0).align(Align::Center), |ui| {
        ui.avatar("Mina Harker", style());
        ui.col(style(), |ui| {
            ui.text("Mina Harker", style().weight(Weight::Semibold));
            ui.text("O negative", style().fg(t.muted).size(12.0));
        });
    });
}
