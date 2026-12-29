//! Everything oxblood has, to look at and to try.

mod collections;
mod controls;
mod drawing;
mod fields;
mod months;
mod motion;
mod overlays;
mod shaders;
mod shading;
mod text;

use oxblood as ox;
use oxblood::{Align, Checked, Edges, Len, Meaning, Place, Role, Theme, Ui, Weight, Window, look, rgb, style};

use crate::{
    collections::Shelf, controls::Controls, drawing::Drawing, fields::Form, motion::Moving, overlays::Floating,
    shading::Shading,
};

struct App {
    page: usize,
    /// Counts the changes of `page`, so that each comes in anew
    turn: u64,
    dark: bool,
    accent: usize,
    controls: Controls,
    form: Form,
    shelf: Shelf,
    floating: Floating,
    drawing: Drawing,
    shading: Shading,
    motion: Moving,
}

impl App {
    fn new(win: &mut Window) -> Self {
        let drawing = Drawing::new(win);
        let shading = Shading::new(win, drawing.photo);
        Self {
            page: 0,
            turn: 0,
            dark: true,
            accent: 0,
            controls: Controls::default(),
            form: Form::default(),
            shelf: Shelf::default(),
            floating: Floating::default(),
            drawing,
            shading,
            motion: Moving::default(),
        }
    }
}

struct Page {
    name: &'static str,
    icon: &'static str,
    about: &'static str,
}

const PAGES: [Page; 8] = [
    Page {
        name: "Controls",
        icon: "M4 7h10a3 3 0 1 0 0-2H4zm16 10H10a3 3 0 1 0 0 2h10z",
        about: "Buttons, switches, sliders and progress",
    },
    Page { name: "Fields", icon: "M3 6h18v12H3zm2 2v8h14V8zm2 2h2v4H7z", about: "Text, numbers and shortcuts" },
    Page {
        name: "Collections",
        icon: "M4 5h16v3H4zm0 5.500h16v3H4zM4 16h16v3H4z",
        about: "Tables, trees, tabs, tiles, colors and days",
    },
    Page {
        name: "Overlays",
        icon: "M4 4h12v3h4v13H8v-3H4zm2 2v9h2V7h6V6zm4 3v9h8V9z",
        about: "Menus, dialogs, tips and what else floats",
    },
    Page { name: "Drawing", icon: "M12 3l9 16H3zm0 4.2L6.4 17h11.2z", about: "Shapes, light, pictures and shaders" },
    Page {
        name: "Shaders",
        icon: "M12 2.500C9 7 5.500 10.800 5.500 15a6.500 6.500 0 0 0 13 0C18.500 10.800 15 7 12 2.500zM12 18.500A3.500 3.500 0 0 1 8.500 15H12z",
        about: "What an app's own shaders are good for",
    },
    Page {
        name: "Motion",
        icon: "M3 12c3-9 6-9 9 0s6 9 9 0l-2-.7c-2 6-3 6-5 0-3.500-10.500-8.500-10.500-13 0z",
        about: "Everything moves unless told not to",
    },
    Page { name: "Text", icon: "M4 5h16v3h-2V7h-5v11h2v2H9v-2h2V7H6v1H4z", about: "Every script, weight and size" },
];

const ACCENTS: [u32; 5] = [0xd11f3a, 0xe2761b, 0x2f9e63, 0x2f7de1, 0x9b51e0];
/// docs/logo.svg, by `ox svg`
const MARK: &str = "M13.56 11.232C13.68 10.728 14.376 9.192 14.208 8.28C14.064 7.32 13.08 6.336 12.6 5.592C12.12 4.848 11.52 4.344 11.352 3.744C11.184 3.144 11.52 2.352 11.568 2.064Q12.312 1.008 12.816 2.208C13.152 2.472 14.064 3.576 14.856 3.936C15.648 4.272 16.704 4.152 17.64 4.248C18.552 4.368 19.608 4.248 20.424 4.56C21.192 4.896 22.032 5.952 22.368 6.216Q22.92 7.392 21.672 7.008C21.336 7.008 20.424 6.744 19.728 7.056C19.056 7.344 18.192 8.16 17.64 8.784C17.064 9.384 16.8 10.152 16.368 10.656C15.936 11.184 15.504 11.64 15.072 11.808C14.616 12 13.992 11.784 13.752 11.784Q13.272 11.64 13.56 11.232ZM13.2 13.224C13.728 13.2 15.408 13.392 16.248 12.96C17.088 12.504 17.712 11.28 18.288 10.584C18.84 9.888 19.152 9.168 19.632 8.832C20.16 8.472 21.024 8.544 21.312 8.496Q22.56 8.88 21.6 9.768C21.408 10.176 20.616 11.352 20.544 12.216C20.472 13.08 20.928 14.064 21.12 14.952C21.288 15.888 21.72 16.848 21.648 17.712C21.6 18.552 20.856 19.656 20.688 20.088Q19.776 20.952 19.752 19.656C19.632 19.368 19.584 18.384 19.104 17.808C18.624 17.28 17.568 16.704 16.8 16.344C16.056 16.008 15.24 15.984 14.616 15.768C14.016 15.504 13.44 15.216 13.104 14.856C12.792 14.496 12.792 13.824 12.744 13.584Q12.72 13.104 13.2 13.224ZM11.208 13.536C11.376 14.016 11.712 15.648 12.408 16.32C13.08 16.992 14.448 17.208 15.288 17.52C16.128 17.856 16.896 17.928 17.376 18.312C17.856 18.672 18.072 19.536 18.192 19.776Q18.192 21.048 17.088 20.424C16.656 20.376 15.288 19.992 14.448 20.208C13.584 20.376 12.792 21.12 12 21.576C11.184 22.032 10.416 22.752 9.552 22.968C8.736 23.136 7.44 22.8 7.008 22.776Q5.904 22.128 7.104 21.72C7.368 21.528 8.304 21.192 8.664 20.544C9.024 19.896 9.24 18.744 9.36 17.928C9.432 17.088 9.192 16.32 9.24 15.648C9.288 14.976 9.408 14.352 9.624 13.92C9.888 13.536 10.536 13.344 10.704 13.2Q11.184 13.032 11.208 13.536ZM10.272 11.712C9.888 12.048 8.424 12.864 8.016 13.728C7.584 14.568 7.8 15.936 7.752 16.848C7.704 17.712 7.872 18.48 7.68 19.08C7.464 19.632 6.696 20.088 6.528 20.28Q5.304 20.688 5.568 19.464C5.472 19.032 5.424 17.616 4.944 16.848C4.512 16.08 3.576 15.576 2.88 14.952C2.208 14.304 1.272 13.8 0.84 13.056C0.408 12.336 0.312 10.992 0.216 10.584Q0.48 9.336 1.248 10.344C1.512 10.536 2.112 11.304 2.832 11.448C3.552 11.616 4.752 11.448 5.544 11.304C6.36 11.16 7.032 10.656 7.68 10.512C8.328 10.344 8.952 10.248 9.432 10.344C9.888 10.464 10.272 10.992 10.464 11.136Q10.776 11.544 10.272 11.712ZM11.736 10.272C11.304 10.008 10.08 8.856 9.12 8.736C8.184 8.592 6.96 9.216 6.072 9.456C5.232 9.696 4.56 10.104 3.936 10.08C3.336 10.056 2.664 9.48 2.4 9.36Q1.656 8.328 2.928 8.16C3.312 7.968 4.632 7.44 5.208 6.792C5.808 6.144 5.976 5.112 6.36 4.248C6.744 3.408 6.984 2.352 7.512 1.704C8.088 1.056 9.36 0.576 9.72 0.336Q10.968 0.192 10.248 1.248C10.152 1.56 9.6 2.4 9.696 3.12C9.768 3.84 10.272 4.92 10.656 5.64C11.064 6.36 11.712 6.864 12.072 7.416C12.432 7.992 12.72 8.568 12.768 9.048C12.816 9.504 12.408 10.08 12.336 10.248Q12.048 10.68 11.736 10.272Z";

fn view(app: &mut App, ui: &mut Ui) {
    let base = if app.dark { Theme::dark() } else { Theme::light() };
    ui.theme = if app.accent == 0 { base } else { base.with_accent(rgb(ACCENTS[app.accent])) };
    let t = ui.theme;
    ui.row(style().fill().bg(t.bg), |ui| {
        side(app, ui);
        ui.each(app.turn, |ui| {
            let page = &PAGES[app.page];
            let whole = style().key("page").role(Role::TabPanel).label(page.name);
            let whole = whole.fill().scroll_y(true).pad(32.0).gap(24.0).enter(look().opacity(0.0).y(16.0));
            ui.col(whole, |ui| {
                ui.col(style().gap(4.0), |ui| {
                    ui.text(page.name, style().size(28.0).bold().role(Role::Heading));
                    ui.text(page.about, style().fg(t.muted));
                });
                match app.page {
                    0 => controls::page(&mut app.controls, ui),
                    1 => fields::page(&mut app.form, ui),
                    2 => collections::page(&mut app.shelf, ui),
                    3 => overlays::page(&mut app.floating, ui),
                    4 => drawing::page(&mut app.drawing, ui),
                    5 => shading::page(&mut app.shading, ui),
                    6 => motion::page(&mut app.motion, ui),
                    _ => text::page(ui),
                }
            });
        });
    });
}

fn side(app: &mut App, ui: &mut Ui) {
    let t = ui.theme;
    let line = Edges { r: 1.0, ..Edges::DEFAULT };
    let bar = style().w(208.0).h(Len::Fill).bg(t.panel).pad(14.0).gap(4.0).borders(line).border_color(t.line);
    ui.col(bar, |ui| {
        ui.row(style().gap(10.0).align(Align::Center).pad(8.0).pad_b(18.0), |ui| {
            ui.icon(MARK, style().w(26.0).h(26.0).fg(t.accent).label(" "));
            ui.text("oxblood", style().size(18.0).bold());
        });
        ui.stack(style().key("pages").role(Role::TabList).w(Len::Fill).align(Align::Stretch), |ui| {
            // One bar behind all of them, which glides to the chosen one
            let chosen = style().place(Place::Absolute).left(0.0).right(0.0).top(app.page as f32 * 38.0);
            ui.block(chosen.h(36.0).radius(8.0).bg(t.accent.alpha(0.2)));
            ui.col(style().gap(2.0), |ui| {
                for (i, page) in PAGES.iter().enumerate() {
                    page_tab(app, ui, i, page);
                }
            });
        });
        ui.block(style().h(Len::Fill));
        ui.row(style().key("accents").role(Role::RadioGroup).label("Accent").gap(8.0).pad(8.0), |ui| {
            for (i, &accent) in ACCENTS.iter().enumerate() {
                let on = app.accent == i;
                ui.each(i as u64, |ui| {
                    let dot =
                        style().role(Role::Radio).label(format!("Accent {}", i + 1)).pressable(true).focusable(true);
                    let dot = dot.w(24.0).h(24.0).radius(12.0).bg(rgb(accent)).hover(look().scale(1.15));
                    ui.stack(dot.border(if on { 3.0 } else { 0.0 }).border_color(t.text), |ui| {
                        let checked = if on { Checked::On } else { Checked::Off };
                        ui.describe(Meaning { checked, ..Meaning::DEFAULT });
                        if ui.clicked() {
                            app.accent = i;
                        }
                    });
                });
            }
        });
        ui.row(style().pad(8.0), |ui| {
            ui.switch("Dark", &mut app.dark, style());
        });
    });
}

fn page_tab(app: &mut App, ui: &mut Ui, i: usize, page: &Page) {
    let t = ui.theme;
    let on = app.page == i;
    let tab = style().key(page.name).role(Role::Tab).focusable(true).pressable(true);
    let tab = tab.pad_x(12.0).h(36.0).gap(10.0).align(Align::Center).radius(8.0);
    ui.row(tab.fg(if on { t.text } else { t.muted }).hover(look().bg(t.hover.alpha(0.6))), |ui| {
        ui.describe(Meaning { selected: on, ..Meaning::DEFAULT });
        if ui.clicked() && !on {
            app.page = i;
            app.turn += 1;
        }
        ui.icon(page.icon, style().w(18.0).h(18.0).fg(if on { t.accent } else { t.muted }));
        ui.text(page.name, style().weight(if on { Weight::Semibold } else { Weight::Regular }));
    });
}

/// A titled box that every page is made of.
fn panel(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    wide_panel(ui, title, 1, body);
}

/// Over `span` columns of the page.
fn wide_panel(ui: &mut Ui, title: &str, span: u32, body: impl FnOnce(&mut Ui)) {
    let t = ui.theme;
    let boxed = style().key(title).role(Role::Group).label(title).w(Len::Fill).span(span);
    let boxed = boxed.gap(14.0).pad(20.0).radius(14.0).bg(t.panel).border(1.0).border_color(t.line);
    ui.col(boxed, |ui| {
        ui.text(title, style().weight(Weight::Semibold).size(13.0).fg(t.muted));
        body(ui);
    });
}

fn main() {
    let mut win = ox::open(ox::window("oxblood gallery", 1080.0, 760.0));
    let mut app = App::new(&mut win);
    while win.frame() {
        view(&mut app, &mut win.ui);
    }
}
