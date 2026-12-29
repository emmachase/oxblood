use crate::{test_support::*, *};

#[test]
fn window_buttons_know_whether_the_window_is_maximized_and_theres_nothing_to_maximize_with_one_size() {
    for one_size in [false, true] {
        for full in [false, true] {
            let mut ui = kit_ui(400.0, 300.0);
            ui.maximized = full;
            if one_size {
                ui.least_size = ui.size;
                ui.most_size = ui.size;
            }
            kit_frame(&mut ui, Vec::new(), 0.1, |ui| {
                ui.row(style().key(BAR).w(Len::Fill).h(32.0), |ui| {
                    ui.block(style().w(Len::Fill));
                    ui.bar_buttons(WindowButtons::DEFAULT);
                });
            });
            let buttons = ui.nodes.iter().filter(|n| n.style.role == Role::Button);
            let found: String = buttons.map(|n| format!("{}={} ", n.style.key, n.style.label)).collect();
            let middle = match (one_size, full) {
                (true, _) => "",
                (false, true) => "window:maximize=Restore ",
                (false, false) => "window:maximize=Maximize ",
            };
            assert_eq!(found, format!("window:minimize=Minimize {middle}window:close=Close "));
            assert_eq!(named(&ui, "Close").bounds, rect(354.0, 0.0, 46.0, 32.0));
        }
    }
}
