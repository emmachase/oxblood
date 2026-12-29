use oxblood::{
    Align, ComboOptions, ConfirmOptions, DialogOptions, FieldOptions, Justify, Len, MenuItem, Popover, SheetOptions,
    SuggestOptions, TipOptions, ToastOptions, Tone, Ui, Weight, style,
};

use crate::panel;

pub struct Floating {
    said: String,
    popover: bool,
    dialog: bool,
    sheet: bool,
    asking: bool,
    name: String,
    kind: usize,
    city: String,
    grid: bool,
    count: u64,
}

impl Default for Floating {
    fn default() -> Self {
        Self {
            said: "Nothing yet".into(),
            popover: false,
            dialog: false,
            sheet: false,
            asking: false,
            name: String::new(),
            kind: 2,
            city: String::new(),
            grid: true,
            count: 0,
        }
    }
}

const KINDS: [&str; 8] =
    ["O negative", "O positive", "A negative", "A positive", "B negative", "B positive", "AB negative", "AB positive"];
const CITIES: [&str; 9] =
    ["Berlin", "Bern", "Bergen", "Bistrița", "Brașov", "București", "Budapest", "Whitby", "London"];

pub fn page(f: &mut Floating, ui: &mut Ui) {
    panel(ui, "Menus", |ui| menus(f, ui));
    panel(ui, "Above everything", |ui| above(f, ui));
    dialogs(f, ui);
}

/// An item that only says it was chosen.
fn item(f: &mut Floating, ui: &mut Ui, label: &str, how: MenuItem) {
    if ui.menu_item(label, how) {
        f.said = label.into();
    }
}

fn menus(f: &mut Floating, ui: &mut Ui) {
    let t = ui.theme;
    ui.row(style().gap(10.0).align(Align::Center).wrap(true), |ui| {
        ui.menu_button("File", style(), |ui| {
            item(f, ui, "New", MenuItem::DEFAULT.keys("Ctrl+N"));
            item(f, ui, "Open", MenuItem::DEFAULT.keys("Ctrl+O"));
            ui.submenu("Recent", MenuItem::DEFAULT, |ui| {
                item(f, ui, "Whitby.txt", MenuItem::DEFAULT);
                item(f, ui, "Carfax.txt", MenuItem::DEFAULT);
            });
            ui.menu_line();
            ui.menu_check("Grid", &mut f.grid, MenuItem::DEFAULT);
            item(f, ui, "Delete", MenuItem::DEFAULT.tone(Tone::Danger));
        });
        ui.combo("Blood type", &mut f.kind, &KINDS, ComboOptions::DEFAULT);
        if ui.button("Popover", style()) {
            f.popover = !f.popover;
        }
        let by_button = Popover::DEFAULT.anchor(ui.last_id()).arrow(true);
        let closed = ui.popover(f.popover, by_button, |ui| {
            ui.col(style().pad(6.0).gap(8.0).w(220.0), |ui| {
                let about = "It stays by its button, flips when there's no room, and goes when you press outside.";
                ui.text("A popover", style().weight(Weight::Semibold));
                ui.text(about, style().fg(t.muted).size(13.0));
                if ui.button("Close", style()) {
                    ui.close();
                }
            });
        });
        if closed.is_some() {
            f.popover = false;
        }
        ui.button("Point at me", style());
        ui.tip("A tip, after a moment", TipOptions::DEFAULT.anchor(ui.last_id()));
    });
    let place = style().key("right").pad(22.0).radius(12.0).border(1.0).border_color(t.line);
    ui.row(place.justify(Justify::Center).bg(t.raised.alpha(0.4)), |ui| {
        ui.text("Right-click here", style().fg(t.muted));
        ui.context_menu(Popover::DEFAULT, |ui| {
            item(f, ui, "Copy", MenuItem::DEFAULT);
            item(f, ui, "Paste", MenuItem::DEFAULT);
        });
    });
    ui.text(&format!("Last chosen: {}", f.said), style().fg(t.muted).size(13.0).key("said"));
}

fn above(f: &mut Floating, ui: &mut Ui) {
    ui.row(style().gap(10.0), |ui| {
        if ui.button("Dialog", style().accent()) {
            f.dialog = true;
        }
        if ui.button("Sheet", style()) {
            f.sheet = true;
        }
        if ui.button("Delete ..", style().tone(Tone::Danger)) {
            f.asking = true;
        }
        if ui.button("Toast", style()) {
            f.count += 1;
            let saved = ToastOptions::DEFAULT.key("saved").action("Undo").tone(Tone::Good);
            let saved = saved.detail("You can still take it back").icon("~2 M4 12.5l5 5L20 6.5");
            ui.toast(&format!("Saved {}", f.count), saved);
        }
    });
    if ui.toast_pressed("saved") {
        f.said = "Undo".into();
    }
    ui.text_field("City", &mut f.city, FieldOptions::DEFAULT.titled(true).hint("Type a city, like B"));
    ui.suggest(ui.field_id("City"), &mut f.city, &CITIES, SuggestOptions::DEFAULT);
}

fn dialogs(f: &mut Floating, ui: &mut Ui) {
    let t = ui.theme;
    let closed = ui.dialog("New donor", f.dialog, DialogOptions::DEFAULT, |ui| {
        let name = FieldOptions::DEFAULT.titled(true).autofocus(true).style(style().w(Len::Fill));
        ui.text_field("Name", &mut f.name, name);
        ui.dialog_buttons(style(), |ui| {
            if ui.button("Cancel", style()) {
                ui.close();
            }
            if ui.button("Add", style().accent()) || ui.enter_pressed() {
                f.said = format!("Added {}", f.name);
                ui.close();
            }
        });
    });
    if closed.is_some() {
        f.dialog = false;
    }
    let closed = ui.sheet("Details", f.sheet, SheetOptions::DEFAULT, |ui| {
        ui.text("Slides in from the side, and can be dragged away.", style().fg(t.muted));
    });
    if closed.is_some() {
        f.sheet = false;
    }
    let sure = ConfirmOptions::DEFAULT.yes("Delete").tone(Tone::Danger);
    if let Some(yes) = ui.confirm("Delete the donor?", "This can't be undone.", &mut f.asking, sure) {
        f.said = if yes { "Deleted" } else { "Kept" }.into();
    }
}
