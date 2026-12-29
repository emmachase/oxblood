//! The parts of the contract that hosts and widgets lean on.

use std::rc::Rc;

use crate::*;

fn bare_ui() -> Ui {
    Ui::new(Rc::new(MonoFonts))
}

fn new_ui() -> Ui {
    let mut ui = bare_ui();
    ui.start(style().key("window"));
    ui
}

/// The keys of the nodes in painting order.
fn painted(ui: &mut Ui) -> String {
    ui.open.clear();
    arrange(ui);
    ui.order.iter().map(|n| format!("{} ", ui.nodes[*n as usize].style.key)).collect()
}

fn pixel() -> Vec<u8> {
    vec![0; 4]
}

#[test]
fn z_orders_siblings_only_and_floats_come_last() {
    let mut ui = new_ui();
    ui.col(style().key("a").z(2), |ui| {
        ui.block(style().key("a1"));
        ui.block(style().key("pop").place(Place::Below));
        ui.block(style().key("a2").z(-1));
    });
    ui.block(style().key("b"));
    ui.block(style().key("c").z(1));
    ui.block(style().key("d"));
    assert_eq!(painted(&mut ui), "window b d c a a2 a1 pop ");
}

#[test]
fn a_float_inside_a_float_comes_after_it_and_brings_whats_inside() {
    let mut ui = new_ui();
    ui.col(style().key("menu").place(Place::Below), |ui| {
        ui.block(style().key("sub").place(Place::Below));
        ui.block(style().key("item"));
    });
    ui.block(style().key("toast").place(Place::Window));
    assert_eq!(painted(&mut ui), "window menu item toast sub ");
}

#[test]
fn pictures_are_uploaded_once_reuse_numbers_and_survive_a_lost_device() {
    let mut ui = bare_ui();
    let a = ui.images.add(1, 1, vec![1, 2, 3, 4], Keeping::DEFAULT);
    let b = ui.images.add(1, 1, vec![5, 6, 7, 8], Keeping { keep: false });
    assert!(a.n == 1 && b.n == 2);
    assert_eq!(ui.images.add(2, 2, vec![0], Keeping::DEFAULT).n, 0);
    assert_eq!(ui.images.size(a).x, 1.0);
    ui.scene.images = std::mem::take(&mut ui.images.changes);
    ui.sent();
    assert!(ui.scene.images.is_empty());
    ui.resend();
    assert!(ui.images.has(a) && !ui.images.has(b));
    assert_eq!(ui.images.changes.len(), 2);
    ui.images.drop(a);
    assert!(!ui.images.has(a));
    assert_eq!(ui.images.add(1, 1, pixel(), Keeping::DEFAULT).n, 1);
}

#[test]
fn a_picture_that_wasnt_uploaded_yet_isnt_sent_twice_when_the_device_is_lost() {
    let mut ui = bare_ui();
    let a = ui.images.add(1, 1, vec![1, 2, 3, 4], Keeping::DEFAULT);
    ui.resend();
    assert!(ui.images.has(a));
    assert_eq!(ui.images.changes.len(), 1);
}

#[test]
fn a_picture_that_was_painted_but_not_sent_survives_a_lost_device_too() {
    let mut ui = bare_ui();
    let a = ui.images.add(1, 1, vec![1, 2, 3, 4], Keeping { keep: false });
    ui.scene.images = std::mem::take(&mut ui.images.changes);
    ui.resend();
    assert!(ui.images.has(a) && ui.images.changes.is_empty() && ui.scene.images.len() == 1);
}

#[test]
fn there_are_only_as_many_pictures_as_the_renderers_have_room_for() {
    let mut ui = bare_ui();
    for i in 1..=MOST_PICTURES {
        assert_eq!(ui.images.add(1, 1, pixel(), Keeping::DEFAULT).n, i);
    }
    assert_eq!(ui.images.add(1, 1, pixel(), Keeping::DEFAULT).n, 0);
    ui.images.drop(ImageId { n: 7 });
    assert_eq!(ui.images.add(1, 1, pixel(), Keeping::DEFAULT).n, 7);
}

#[test]
fn the_earliest_wake_wins() {
    let mut ui = new_ui();
    ui.now = 10.0;
    ui.wake_in(5.0);
    ui.wake_in(2.0);
    ui.wake_in(3.0);
    assert_eq!(ui.wake_at, 12.0);
}

#[test]
fn an_answer_is_given_once_to_its_key() {
    let mut ui = bare_ui();
    ui.answers.push(Answered { key: "other".into(), answer: Answer::Cancelled });
    ui.answers.push(Answered { key: "export".into(), answer: Answer::Item(3) });
    assert!(matches!(ui.answer("export"), Some(Answer::Item(3))));
    assert!(ui.again);
    assert!(ui.answer("export").is_none());
    assert_eq!(ui.answers.len(), 1);
}

#[test]
fn rich_text_keeps_the_ranges_of_its_parts() {
    let mut ui = new_ui();
    ui.text("before", style());
    ui.rich(style().size(14.0), |p| {
        p.text("12:40 ", span().weight(Weight::Bold));
        p.text("hello", span());
    });
    let n = &ui.nodes[2];
    assert_eq!(&ui.text_pool[n.text_from as usize..n.text_to as usize], "12:40 hello");
    assert_eq!(n.spans_to - n.spans_from, 2);
    let s = &ui.spans[1];
    assert_eq!(&ui.text_pool[s.from as usize..s.to as usize], "hello");
}

#[test]
fn outlines_follow_the_size_of_their_box() {
    let zero = [0.0; 4];
    let o = OutlineOp::new(
        SdfOp { head: zero, a: [-8.0, 8.0, 6.0, 0.0], b: zero },
        SdfOp { head: zero, a: [1.0, 0.0, 0.0, 0.0], b: zero },
    );
    let at = o.at(rect(10.0, 20.0, 100.0, 50.0));
    assert_eq!(at.a[..3], [102.0, 28.0, 6.0]);
}

#[test]
fn oklch_and_back() {
    let red = rgb(0xff0000).to_oklch();
    assert!((red.l - 0.628).abs() < 0.001 && (red.c - 0.2577).abs() < 0.001 && (red.h * 360.0 - 29.23).abs() < 0.1);
    let c = oklch(red.l, red.c, red.h);
    assert!((c.r - 1.0).abs() < 0.002 && c.g < 0.01 && c.b < 0.01);
}

#[test]
fn text_can_be_read_in_both_themes() {
    let themes = [
        Theme::dark(),
        Theme::light(),
        Theme::dark().with_accent(rgb(0x3b82f6)),
        Theme::light().with_accent(rgb(0xffd400)),
    ];
    for t in themes {
        for behind in [t.bg, t.panel, t.raised, t.hover] {
            assert!(contrast(t.text, behind) >= 7.0);
        }
        for behind in [t.bg, t.panel, t.raised] {
            assert!(contrast(t.muted, behind) >= 4.5);
        }
        assert!(contrast(t.accent_text, t.accent) >= 4.5);
        assert!(contrast(t.danger, t.bg) >= 4.5 && contrast(t.good, t.bg) >= 4.5);
    }
}

#[test]
fn a_text_that_leaves_keeps_its_lines() {
    let mut ui = bare_ui();
    for i in 0..4 {
        ui.begin(Vec::new(), f64::from(i) * 0.016);
        if i < 2 {
            ui.text("going away", style().key("t").exit(look().opacity(0.0)));
        }
        ui.text("stays", style());
        ui.finish();
    }
    let ghost = (1..ui.nodes.len()).rfind(|n| ui.text_of(*n) == "going away").expect("it still leaves");
    assert_eq!(ui.texts.paras[ui.nodes[ghost].para as usize].lines.len(), 1);
}
