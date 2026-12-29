use oxblood::{
    Align, BLACK, CLEAR, Cap, Color, Edges, Ink, Justify, Len, Role, Shadow, Ui, Weight, linear, look, rgb, shadow,
    span, style, vec2,
};

pub struct App {
    picked: usize,
}

impl Default for App {
    fn default() -> Self {
        Self { picked: 1 }
    }
}

/// docs/logo.svg, by `ox svg`
const MARK: &str = "M13.56 11.232C13.68 10.728 14.376 9.192 14.208 8.28C14.064 7.32 13.08 6.336 12.6 5.592C12.12 4.848 11.52 4.344 11.352 3.744C11.184 3.144 11.52 2.352 11.568 2.064Q12.312 1.008 12.816 2.208C13.152 2.472 14.064 3.576 14.856 3.936C15.648 4.272 16.704 4.152 17.64 4.248C18.552 4.368 19.608 4.248 20.424 4.56C21.192 4.896 22.032 5.952 22.368 6.216Q22.92 7.392 21.672 7.008C21.336 7.008 20.424 6.744 19.728 7.056C19.056 7.344 18.192 8.16 17.64 8.784C17.064 9.384 16.8 10.152 16.368 10.656C15.936 11.184 15.504 11.64 15.072 11.808C14.616 12 13.992 11.784 13.752 11.784Q13.272 11.64 13.56 11.232ZM13.2 13.224C13.728 13.2 15.408 13.392 16.248 12.96C17.088 12.504 17.712 11.28 18.288 10.584C18.84 9.888 19.152 9.168 19.632 8.832C20.16 8.472 21.024 8.544 21.312 8.496Q22.56 8.88 21.6 9.768C21.408 10.176 20.616 11.352 20.544 12.216C20.472 13.08 20.928 14.064 21.12 14.952C21.288 15.888 21.72 16.848 21.648 17.712C21.6 18.552 20.856 19.656 20.688 20.088Q19.776 20.952 19.752 19.656C19.632 19.368 19.584 18.384 19.104 17.808C18.624 17.28 17.568 16.704 16.8 16.344C16.056 16.008 15.24 15.984 14.616 15.768C14.016 15.504 13.44 15.216 13.104 14.856C12.792 14.496 12.792 13.824 12.744 13.584Q12.72 13.104 13.2 13.224ZM11.208 13.536C11.376 14.016 11.712 15.648 12.408 16.32C13.08 16.992 14.448 17.208 15.288 17.52C16.128 17.856 16.896 17.928 17.376 18.312C17.856 18.672 18.072 19.536 18.192 19.776Q18.192 21.048 17.088 20.424C16.656 20.376 15.288 19.992 14.448 20.208C13.584 20.376 12.792 21.12 12 21.576C11.184 22.032 10.416 22.752 9.552 22.968C8.736 23.136 7.44 22.8 7.008 22.776Q5.904 22.128 7.104 21.72C7.368 21.528 8.304 21.192 8.664 20.544C9.024 19.896 9.24 18.744 9.36 17.928C9.432 17.088 9.192 16.32 9.24 15.648C9.288 14.976 9.408 14.352 9.624 13.92C9.888 13.536 10.536 13.344 10.704 13.2Q11.184 13.032 11.208 13.536ZM10.272 11.712C9.888 12.048 8.424 12.864 8.016 13.728C7.584 14.568 7.8 15.936 7.752 16.848C7.704 17.712 7.872 18.48 7.68 19.08C7.464 19.632 6.696 20.088 6.528 20.28Q5.304 20.688 5.568 19.464C5.472 19.032 5.424 17.616 4.944 16.848C4.512 16.08 3.576 15.576 2.88 14.952C2.208 14.304 1.272 13.8 0.84 13.056C0.408 12.336 0.312 10.992 0.216 10.584Q0.48 9.336 1.248 10.344C1.512 10.536 2.112 11.304 2.832 11.448C3.552 11.616 4.752 11.448 5.544 11.304C6.36 11.16 7.032 10.656 7.68 10.512C8.328 10.344 8.952 10.248 9.432 10.344C9.888 10.464 10.272 10.992 10.464 11.136Q10.776 11.544 10.272 11.712ZM11.736 10.272C11.304 10.008 10.08 8.856 9.12 8.736C8.184 8.592 6.96 9.216 6.072 9.456C5.232 9.696 4.56 10.104 3.936 10.08C3.336 10.056 2.664 9.48 2.4 9.36Q1.656 8.328 2.928 8.16C3.312 7.968 4.632 7.44 5.208 6.792C5.808 6.144 5.976 5.112 6.36 4.248C6.744 3.408 6.984 2.352 7.512 1.704C8.088 1.056 9.36 0.576 9.72 0.336Q10.968 0.192 10.248 1.248C10.152 1.56 9.6 2.4 9.696 3.12C9.768 3.84 10.272 4.92 10.656 5.64C11.064 6.36 11.712 6.864 12.072 7.416C12.432 7.992 12.72 8.568 12.768 9.048C12.816 9.504 12.408 10.08 12.336 10.248Q12.048 10.68 11.736 10.272Z";
const NAMES: [&str; 5] = ["Overview", "Donors", "Inventory", "Requests", "Settings"];

pub fn view(app: &mut App, ui: &mut Ui) {
    let t = ui.theme;
    ui.row(style().fill().bg(t.bg), |ui| {
        sidebar(app, ui);
        ui.col(style().fill().pad(28.0).gap(20.0), |ui| {
            ui.row(style().align(Align::Center).justify(Justify::Between), |ui| {
                greeting(ui);
                button(ui, "New request", true);
            });
            ui.row(style().gap(16.0), |ui| {
                card(ui, "O negative", "38", 0.38, rgb(0xff5c5c));
                card(ui, "A positive", "214", 0.82, rgb(0xd11f3a));
                card(ui, "AB positive", "97", 0.61, rgb(0xff8a5c));
            });
            chart(ui);
            ui.row(style().gap(12.0).align(Align::Center), |ui| {
                button(ui, "Less", false);
                button(ui, "More", false);
                let hello = "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{4f60}\u{597d} \u{1f9d1}\u{200d}\u{1f52c} \u{1fa78}";
                ui.text(hello, style().size(18.0));
            });
        });
    });
}

fn greeting(ui: &mut Ui) {
    let t = ui.theme;
    ui.col(style().gap(2.0), |ui| {
        ui.text("Good evening", style().size(28.0).bold());
        ui.rich(style().fg(t.muted), |p| {
            p.text("There are ", span());
            p.text("12 new requests", span().fg(t.text).weight(Weight::Semibold));
            p.text(" since yesterday, and ", span());
            p.text("one is urgent", span().fg(t.danger).underline(true));
            p.text(".", span());
        });
    });
}

fn sidebar(app: &mut App, ui: &mut Ui) {
    let t = ui.theme;
    let line = Edges { r: 1.0, ..Edges::DEFAULT };
    let bar = style().w(200.0).h(Len::Fill).bg(t.panel).pad(14.0).gap(4.0).borders(line).border_color(t.line);
    ui.col(bar, |ui| {
        ui.row(style().gap(10.0).align(Align::Center).pad(8.0).pad_b(18.0), |ui| {
            ui.icon(MARK, style().w(26.0).h(26.0).fg(t.accent));
            ui.text("oxblood", style().size(18.0).bold());
        });
        for (i, name) in NAMES.into_iter().enumerate() {
            let on = app.picked == i;
            let entry = style().key(name).pad_x(12.0).h(34.0).align(Align::Center).radius(8.0).pressable(true);
            ui.row(entry.bg(if on { t.accent.alpha(0.22) } else { CLEAR }).hover(look().bg(t.hover)), |ui| {
                if ui.clicked() {
                    app.picked = i;
                }
                let (fg, weight) = if on { (t.text, Weight::Semibold) } else { (t.muted, Weight::Regular) };
                ui.text(name, style().fg(fg).weight(weight));
            });
        }
    });
}

fn button(ui: &mut Ui, label: &str, main: bool) -> bool {
    let t = ui.theme;
    let button = style().key(label).role(Role::Button).pressable(true).h(36.0).pad_x(16.0).align(Align::Center);
    let button = button.radius(t.radius).border_color(t.line).hover(look().scale(1.04)).press(look().scale(0.97));
    let button = if main {
        let glow = shadow().y(4.0).blur(14.0).color(t.accent.alpha(0.45));
        button.bg(t.accent).fg(t.accent_text).border(0.0).shadow(glow)
    } else {
        button.bg(t.raised).fg(t.text).border(1.0).shadow(Shadow::DEFAULT)
    };
    let mut hit = false;
    ui.row(button, |ui| {
        hit = ui.clicked();
        ui.text(label, style().weight(Weight::Medium));
    });
    hit
}

fn card(ui: &mut Ui, name: &str, value: &str, part: f32, color: Color) {
    let t = ui.theme;
    let card = style().key(name).w(Len::Fill).bg(t.panel).radius(16.0).pad(18.0).border(1.0).border_color(t.line);
    let card = card.align(Align::Center).justify(Justify::Between).enter(look().opacity(0.0).y(24.0));
    ui.row(card.shadow(shadow().y(8.0).blur(24.0).color(BLACK.alpha(0.3))), |ui| {
        ui.col(style().gap(2.0), |ui| {
            ui.text(name, style().fg(t.muted).size(13.0));
            ui.text(value, style().size(30.0).bold().features("tnum"));
        });
        ui.canvas(style().w(56.0).h(56.0), |p| {
            let m = vec2(28.0, 28.0);
            let line = Ink::DEFAULT.width(7.0);
            p.arc(m, 23.0, 0.0, 1.0, line.color(t.raised));
            p.arc(m, 23.0, -0.25, part, line.color(color).cap(Cap::Round));
        });
    });
}

fn chart(ui: &mut Ui) {
    let t = ui.theme;
    let chart = style().key("chart").fill().radius(16.0).border(1.0).border_color(t.line).clip(true).pad(18.0).gap(8.0);
    ui.col(chart.gradient(linear(t.panel, t.accent.mix(t.panel, 0.8), 0.25)), |ui| {
        ui.text("Donations", style().weight(Weight::Semibold));
        ui.canvas(style().fill(), |p| {
            let points: Vec<_> = (0..60)
                .map(|i| {
                    let x = i as f32 / 59.0;
                    vec2(x * p.size.x, p.size.y * (0.55 - 0.3 * (x * 9.0).sin() * (1.0 - x * 0.5)))
                })
                .collect();
            p.polyline(&points, Ink::DEFAULT.width(3.0).color(t.accent));
        });
    });
}
