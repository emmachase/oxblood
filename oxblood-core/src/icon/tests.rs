use std::rc::Rc;

use crate::{test_support::*, *};

#[test]
fn an_icon_has_parts_that_are_filled_or_lines_in_their_own_colors() {
    let mut icons = Icons::new();
    let text = "~2 M4 6h16|~1.5b M4 12h10|#ff0000 ! M0 0h8v8h-8z|M1 1h2v2z";
    let n = icons.find(text);
    let parts = &icons.read[n as usize];
    assert_eq!(parts.iter().map(|p| p.width).collect::<Vec<_>>(), [2.0, 1.5, 0.0, 0.0]);
    assert!(parts[0].cap == Cap::Round && parts[1].cap == Cap::Butt);
    assert!(parts[2].even_odd && parts[2].color.pack() == rgb(0xff0000).pack());
    assert!(!parts[3].even_odd && !parts[3].color.is_set());
    assert_eq!(parts.iter().map(|p| p.ops.len()).collect::<Vec<_>>(), [2, 2, 5, 4]);
    assert_eq!(icons.find("M0 0"), 1);
    assert_eq!(icons.find(text), n);
}

#[test]
fn an_icon_of_lines_is_painted_as_wide_as_it_grows() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    paint_view(&mut ui, |ui| ui.icon("~2 M4 12h16|#0000ff M0 0h24v2H0z", style().w(48.0).h(48.0).fg(RED)));
    // Twice as large: from 8 to 40 at 24, and 4 wide with a round end and a pixel for smoothing
    let q = &ui.scene.quads[0];
    assert!(q.shape == Shape::Segment && q.color == RED_PACKED);
    assert_eq!(q.rect, rect(5.0, 21.0, 38.0, 6.0));
    assert_eq!(ui.scene.data[q.a as usize + 2][0], 2.0);
    assert!(ui.scene.quads[1].shape == Shape::Path && ui.scene.quads[1].color == rgb(0x0000ff).pack());
}

#[test]
fn an_svg_file_becomes_an_icon() {
    // As icon sets have it: everything on the outside, and lines
    let menu = r#"<?xml version="1.0"?><!-- <path d="M0 0"/> -->
<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor"
  stroke-width="2" stroke-linecap="round"><line x1="4" x2="20" y1="6" y2="6"/><path d='M4 12h10'/><title>Menu > all</title></svg>"#;
    assert_eq!(svg(menu), "~2 M4 6L20 6|~2 M4 12L14 12");
    // Another view, moved inside of a group, holes, and what isn't drawn
    let boxed = r#"<svg viewBox="0 0 48 48"><defs><rect width="9" height="9"/></defs>
<g transform="translate(8 4) scale(2)" style="fill-rule: evenodd"><polygon points="0,0 4,0 4,4"/></g>
<rect x="2" y="2" width="4" height="6" stroke="black" stroke-width="4" fill="none"/></svg>"#;
    assert_eq!(svg(boxed), "! M4 2L8 2L8 6Z|#000000 ~2b M1 1L3 1L3 4L1 4Z");
    let turned =
        r##"<svg viewBox="0 0 24 24" fill="#d11f3a"><path transform="rotate(90 12 12)" d="M12 2L20 2"/></svg>"##;
    assert_eq!(svg(turned), "M22 12L22 20");
    for broken in ["not a file", "<svg", "<svg><path d="] {
        assert_eq!(svg(broken), "");
    }
}

#[test]
fn round_shapes_in_a_file() {
    let ops = shape_ops("circle", "circle cx=\"12\" cy=\"12\" r=\"10\"/");
    assert_eq!(ops.len(), 6);
    assert!(ops[0].c == vec2(22.0, 12.0) && near(ops[2].c.x, 2.0, 0.001) && ops[5].verb == PathVerb::Close);
    let ops = shape_ops("rect", "rect x='2' y='4' width='20' height='10' rx='3'");
    // A line and a curve for each side
    assert_eq!(ops.len(), 10);
    assert!(ops[0].c == vec2(5.0, 4.0) && near(ops[2].c.x, 22.0, 0.001) && near(ops[2].c.y, 7.0, 0.001));
    assert!(near(ops[8].c.x, 5.0, 0.001) && near(ops[8].c.y, 4.0, 0.001));
}

#[test]
fn hidden_layers_of_a_file_stay_hidden() {
    let file = r##"<svg viewBox="0 0 24 24"><g style="display:none"><g><path fill="#f00" d="M0 0h9v9z"/></g></g><g display="none"/><path d="M0 0h5v5z"/></svg>"##;
    assert_eq!(svg(file), "M0 0L5 0L5 5Z");
}

#[test]
fn an_icon_with_numbers_too_large_for_it_is_painted_somehow() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    paint_view(&mut ui, |ui| {
        for before in ["", "~2 "] {
            let icon = format!("{before}M1e60 2L4 1e60Q3 4 1e50 1e60C1 2 1e60 1e60 4 5a1e-30 1e60 0 0 1 5 5z");
            ui.icon(&icon, style().w(48.0).h(48.0).fg(RED));
        }
    });
}
