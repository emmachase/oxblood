use std::rc::Rc;

use crate::*;

#[test]
fn nodes_keep_their_id_when_an_unnamed_sibling_comes_before_them() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut first = 0;
    let mut second = 0;
    ui.begin(Vec::new(), 0.0);
    ui.row(style().key("a"), |ui| first = ui.id());
    ui.finish();
    ui.begin(Vec::new(), 0.016);
    ui.text("new", style());
    ui.row(style().key("a"), |ui| second = ui.id());
    ui.finish();
    assert!(first == second && first != 0);
}

#[derive(Default)]
struct Toggle {
    times: u32,
}

#[test]
fn state_lives_as_long_as_its_node() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut times = 0;
    for _ in 0..3 {
        ui.begin(Vec::new(), 0.0);
        ui.row(style().key("a"), |ui| {
            let t = ui.state(Toggle::default());
            t.times += 1;
            times = t.times;
        });
        ui.finish();
    }
    assert_eq!(times, 3);
}
