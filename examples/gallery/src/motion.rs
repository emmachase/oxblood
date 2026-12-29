use oxblood::{BOUNCY, Len, Ui, WHITE, linear, look, oklch, style};

use crate::panel;

pub struct Moving {
    cards: Vec<u64>,
    next: u64,
    wide: bool,
    open: bool,
    seed: usize,
}

impl Default for Moving {
    fn default() -> Self {
        Self { cards: vec![1, 2, 3, 4, 5, 6], next: 7, wide: false, open: true, seed: 1 }
    }
}

impl Moving {
    fn shuffle(&mut self) {
        for i in 0..self.cards.len() {
            self.seed = (self.seed * 48271) % 2147483647;
            let j = self.seed % self.cards.len();
            self.cards.swap(i, j);
        }
    }
}

pub fn page(m: &mut Moving, ui: &mut Ui) {
    let t = ui.theme;
    panel(ui, "Cards that come, go and find their place", |ui| cards(m, ui));
    ui.grid(style().cols(2).gap(24.0), |ui| {
        panel(ui, "Layouts change smoothly", |ui| {
            ui.switch("Wide", &mut m.wide, style());
            ui.row(style().h(90.0).gap(10.0).w(Len::Fill), |ui| {
                let (share, radius) = if m.wide { (Len::Share(3.0), 40.0) } else { (Len::Fill, 12.0) };
                ui.block(style().w(share).h(Len::Fill).radius(12.0).bg(t.accent));
                ui.block(style().fill().radius(radius).bg(t.raised));
            });
        });
        panel(ui, "Things fold away", |ui| {
            ui.switch("Details", &mut m.open, style());
            if m.open {
                let away = look().opacity(0.0).y(-10.0);
                let details = style().key("details").pad(14.0).radius(12.0).bg(t.raised).gap(4.0);
                ui.col(details.enter(away).exit(away), |ui| {
                    ui.text("What leaves is still painted until it's gone,", style().size(13.0));
                    ui.text("and what's below moves up meanwhile.", style().size(13.0).fg(t.muted));
                });
            }
            ui.text("This line follows.", style().fg(t.muted));
        });
    });
}

fn cards(m: &mut Moving, ui: &mut Ui) {
    let t = ui.theme;
    let about = "Add and Remove work on the middle, so the cards after it make room or close the gap.";
    ui.text(about, style().fg(t.muted));
    ui.row(style().gap(10.0), |ui| {
        if ui.button("Add", style().accent()) {
            m.cards.insert(m.cards.len() / 2, m.next);
            m.next += 1;
        }
        if ui.button("Remove", style().disabled(m.cards.is_empty())) {
            m.cards.remove(m.cards.len() / 2);
        }
        if ui.button("Shuffle", style()) {
            m.shuffle();
        }
    });
    ui.row(style().key("cards").gap(12.0).wrap(true), |ui| {
        for &id in &m.cards {
            ui.each(id, |ui| {
                let hue = id as f32 * 0.11;
                let colors = linear(oklch(0.62, 0.15, hue), oklch(0.45, 0.17, hue + 0.05), 0.125);
                let small = look().scale(0.3).opacity(0.0);
                let card = style().w(84.0).h(84.0).radius(16.0).center().gradient(colors);
                let card = card.enter(small).exit(small.blur(6.0)).hover(look().scale(1.08).rotate(0.01));
                ui.stack(card.layout_motion(BOUNCY), |ui| {
                    ui.text(&id.to_string(), style().size(26.0).bold().fg(WHITE));
                });
            });
        }
    });
}
