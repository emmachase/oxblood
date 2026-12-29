//! The usual font of a window, with fonts whose width says which one was asked for.

use std::rc::Rc;

use crate::{test_support::*, *};

/// Every character is 6 wide at size 10, and 1 more for each letter in the font's name.
struct TellingFonts;

impl Fonts for TellingFonts {
    fn shape(&self, text: &str, spec: &TextSpec, out: &mut Shaped) {
        let advance = 6.0 + spec.font.len() as f32;
        out.glyphs.extend(text.bytes().enumerate().map(|(i, b)| Glyph::new(b.into(), advance, i as u32)));
        let len = text.len() as u32;
        out.runs.push(TextRun::new(0, 0, len, 0, len, 8.0, 2.0, 2.0));
        out.missing = spec.font == "None";
    }

    fn raster(&self, _font: u32, _glyph: u32, _px: f32, _sub: u32, _out: &mut GlyphImage) {}

    fn add(&self, _file: &[u8]) -> Vec<String> {
        Vec::new()
    }
}

fn font_view(ui: &mut Ui) {
    ui.col(style().align(Align::Start), |ui| {
        ui.text("plain", style().key("plain"));
        ui.text("own", style().key("own").font("Serif"));
        ui.rich(style().key("rich"), |p| {
            p.text("ab", span());
            p.text("cd", span().font("None"));
        });
        ui.canvas(style().key("canvas").w(100.0).h(20.0), |p| p.text(vec2(0.0, 0.0), "abc", TextInk::DEFAULT));
    });
    // Outside of what the app calls its root
    ui.toast("late", ToastOptions::DEFAULT.key("late"));
}

/// The width of the node with this text.
fn font_width(ui: &Ui, text: &str) -> f32 {
    let n = (0..ui.nodes.len()).find(|n| ui.nodes[*n].para != NIL && ui.text_of(*n) == text);
    n.map_or(-1.0, |n| ui.texts.paras[ui.nodes[n].para as usize].natural_w)
}

#[test]
fn text_without_a_font_of_its_own_has_the_windows_wherever_it_is() {
    let mut ui = Ui::new(Rc::new(TellingFonts));
    ui.font = "Ab".into();
    let mut now = 0.0;
    float_go(&mut ui, Vec::new(), &mut now, font_view);
    assert_eq!(font_width(&ui, "plain"), 5.0 * 8.0);
    assert_eq!(font_width(&ui, "own"), 3.0 * 11.0);
    assert_eq!(font_width(&ui, "late"), 4.0 * 8.0);
    // The first two letters in the window's, the others in one nobody has
    let rich = test_node(&ui, "rich");
    assert_eq!(font_width(&ui, "abcd"), 2.0 * 8.0 + 2.0 * 10.0);
    assert!(ui.texts.paras[ui.nodes[rich].para as usize].shaped.missing);
    assert_eq!(ui.brush.labels.items.len(), 1);
    assert_eq!(ui.brush.labels.items[0].para.natural_w, 3.0 * 8.0);

    // Another one counts at once
    ui.font.clear();
    float_go(&mut ui, Vec::new(), &mut now, font_view);
    assert!(font_width(&ui, "plain") == 5.0 * 6.0 && font_width(&ui, "own") == 3.0 * 11.0);
    assert_eq!(ui.brush.labels.items.len(), 1);
    assert_eq!(ui.brush.labels.items[0].para.natural_w, 3.0 * 6.0);
}
