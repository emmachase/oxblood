//! The smallest app: a number and two buttons.

use oxblood as ox;
use oxblood::{Ui, style};

#[derive(Default)]
struct App {
    count: i64,
}

fn view(app: &mut App, ui: &mut Ui) {
    let t = ui.theme;
    ui.col(style().fill().center().gap(16.0).bg(t.bg), |ui| {
        ui.text(&app.count.to_string(), style().size(48.0).bold());
        ui.row(style().gap(8.0), |ui| {
            if ui.button("Less", style()) {
                app.count -= 1;
            }
            if ui.button("More", style().accent()) {
                app.count += 1;
            }
        });
    });
}

fn main() {
    let mut app = App::default();
    let mut win = ox::open(ox::window("Counter", 420.0, 280.0));
    while win.frame() {
        view(&mut app, &mut win.ui);
    }
}
