use oxblood::{
    Align, Calendar, Color, Coloring, ColumnHow, Day, Flow, Gradient, Len, PagerLook, PagesLook, Pick, Picked, Role,
    Rows, Sort, Splitting, Steps, TabsLook, TreeLook, Twig, Ui, Weight, column, day, linear, oklch, range, rgb, style,
    vec2,
};

use crate::panel;

pub struct Shelf {
    picked: Picked,
    sort: Sort,
    ward: bool,
    cold: bool,
    place: &'static str,
    side: f32,
    queue: Vec<&'static str>,
    tab: usize,
    tabs: Vec<&'static str>,
    ids: Vec<u64>,
    view: usize,
    kind: usize,
    step: usize,
    tile: usize,
    color: Color,
    day: Day,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            picked: Picked::default(),
            sort: Sort::default(),
            ward: true,
            cold: false,
            place: "Room 1",
            side: 180.0,
            queue: vec!["Mina", "Jonathan", "Lucy", "Arthur", "Quincey"],
            tab: 0,
            tabs: PAPERS.into(),
            ids: vec![1, 2, 3],
            view: 0,
            kind: 0,
            step: 0,
            tile: 2,
            color: rgb(0xd11f3a),
            day: day(1893, 5, 3),
        }
    }
}

const DONORS: usize = 100_000;
const NAMES: [&str; 8] = ["Ada", "Bram", "Carmilla", "Dorian", "Edith", "Florence", "Gareth", "Hedda"];
const GROUPS: [&str; 8] = ["O−", "O+", "A−", "A+", "B−", "B+", "AB−", "AB+"];
const PAPERS: [&str; 3] = ["Letters", "Diary", "Telegrams"];

/// The donor in row `i`: made up from its number, since the table only asks for those that are seen.
fn donor(sort: Sort, i: usize) -> usize {
    if sort.down { DONORS - 1 - i } else { i }
}

pub fn page(s: &mut Shelf, ui: &mut Ui) {
    panel(ui, "A hundred thousand rows", |ui| donors(s, ui));
    panel(ui, "A tree, a splitter and rows to drag", |ui| {
        ui.row(style().key("split").w(Len::Fill).h(180.0), |ui| {
            ui.scroll(style().key("tree side").w(s.side).h(Len::Fill).fade_ends(18.0), |ui| places(s, ui));
            ui.splitter("Places", &mut s.side, range(120.0, 320.0, Steps::DEFAULT), Splitting::DEFAULT.reset(180.0));
            let waiting = Rows::DEFAULT.reorder(true).style(style().fill().pad_l(12.0).label("Waiting"));
            ui.list("queue", s.queue.len(), 36.0, waiting, |ui, i| ui.text(s.queue[i], style()));
            if let Some(moved) = ui.reordered("queue") {
                moved.apply(&mut s.queue);
            }
        });
    });
    panel(ui, "Tabs that close and move", |ui| papers(s, ui));
    panel(ui, "Tabs with pictures", |ui| views(s, ui));
    panel(ui, "Stacked tabs", |ui| kinds(s, ui));
    panel(ui, "Pages to turn", |ui| steps(s, ui));
    panel(ui, "Tiles", |ui| {
        let shades = Rows::DEFAULT.row(style().pad(5.0).radius(11.0));
        let shades = shades.style(style().w(Len::Fill).gap(4.0).label("Shades"));
        ui.tiles("tiles", 12, vec2(96.0, 64.0), shades, |ui, i| {
            ui.pick_one(&mut s.tile, i);
            let shade = oklch(0.35 + i as f32 * 0.04, 0.16, 0.05);
            ui.block(style().fill().radius(8.0).bg(shade).label(format!("Shade {}", i + 1)).role(Role::Image));
        });
    });
    ui.grid(style().col_min(300.0).gap(24.0), |ui| {
        panel(ui, "Color", |ui| {
            ui.color_picker("Paint", &mut s.color, Coloring::DEFAULT);
            ui.color_field("Small", &mut s.color, Coloring::DEFAULT);
        });
        panel(ui, "Day", |ui| {
            ui.calendar("Arrival", &mut s.day, Calendar::DEFAULT);
            ui.date_field("The same", &mut s.day, Calendar::DEFAULT);
        });
    });
}

fn donors(s: &mut Shelf, ui: &mut Ui) {
    let t = ui.theme;
    let number = ColumnHow::DEFAULT.align(Align::End);
    let columns = [
        column("Name", 160.0, ColumnHow::DEFAULT.grow(1.0)),
        column("Group", 80.0, ColumnHow::DEFAULT),
        column("Number", 100.0, number),
        column("Given", 100.0, number.no_sort(true)),
    ];
    let look = Rows::DEFAULT.style(style().w(Len::Fill).h(280.0).label("Donors"));
    ui.table("donors", &columns, DONORS, 30.0, look, |ui, i| {
        let n = donor(s.sort, i);
        ui.pick(&mut s.picked, i, Pick::DEFAULT.many(true));
        ui.cell_text(&format!("{} {}", NAMES[n % 8], n + 1), style());
        ui.cell_text(GROUPS[n * 5 / 3 % 8], style());
        ui.cell_text(&(n + 1).to_string(), style());
        ui.cell_text(&(n * 7 % 13).to_string(), style());
    });
    if ui.sorted("donors", &mut s.sort) {
        s.picked.clear();
    }
    let selected = format!("{} of {DONORS} selected", s.picked.count());
    ui.text(&selected, style().size(13.0).fg(t.muted));
}

fn places(s: &mut Shelf, ui: &mut Ui) {
    let look = TreeLook::DEFAULT.lines(true).style(style().w(Len::Fill).label("Places"));
    ui.tree("places", look, |ui| {
        let ward = ui.branch("Ward", s.ward, Twig::DEFAULT, |ui| {
            for name in ["Room 1", "Room 2", "Room 3"] {
                place(s, ui, name);
            }
        });
        if let Some(open) = ward {
            s.ward = open;
        }
        let cold = ui.branch("Cold store", s.cold, Twig::DEFAULT.detail("4 °C"), |ui| {
            for name in ["Plasma", "Whole blood"] {
                place(s, ui, name);
            }
        });
        if let Some(open) = cold {
            s.cold = open;
        }
        place(s, ui, "Garden");
    });
}

fn place(s: &mut Shelf, ui: &mut Ui, name: &'static str) {
    if ui.leaf(name, Twig::DEFAULT.picked(s.place == name)) {
        s.place = name;
    }
}

const STEPS: [(&str, &str); 3] = [
    ("Before", "Drink half a liter of water and eat something salty."),
    ("During", "Ten minutes. Open and close your hand, and look out of the window."),
    ("After", "Stay for a biscuit. No heavy lifting until tomorrow."),
];

/// Turned with the wheel or two fingers over them, or by the dots.
fn steps(s: &mut Shelf, ui: &mut Ui) {
    let t = ui.theme;
    let look = PagerLook::DEFAULT.across(true).style(style().w(Len::Fill).h(96.0).radius(10.0).bg(t.raised));
    let turned = ui.pager("steps", s.step, STEPS.len(), look, |ui, i| {
        let (title, text) = STEPS[i];
        ui.col(style().fill().center().gap(6.0).pad(16.0), |ui| {
            ui.text(title, style().weight(Weight::Semibold).size(18.0));
            ui.text(text, style().fg(t.muted).text_align(Align::Center));
        });
    });
    if let Some(to) = turned {
        s.step = to;
    }
    ui.segmented("Step", &mut s.step, &STEPS.map(|(title, _)| title), style().self_align(Align::Center));
}

/// When the sky looks like that.
const VIEWS: [(&str, &str); 4] = [("Dusk", "18:00"), ("Night", "0:00"), ("Dawn", "6:00"), ("Day", "12:00")];

fn views(s: &mut Shelf, ui: &mut Ui) {
    let t = ui.theme;
    let look = TabsLook::DEFAULT.tab(style().flow(Flow::Column).align(Align::Start).gap(4.0));
    let chosen = ui.tabs_of("views", s.view, VIEWS.len(), look, |ui, i, on| {
        let (name, time) = VIEWS[i];
        let opacity = if on { 1.0 } else { 0.6 };
        ui.block(style().w(96.0).h(54.0).radius(6.0).gradient(sky(i)).opacity(opacity));
        ui.text(name, style());
        ui.text(time, style().size(12.0).weight(Weight::Regular).fg(t.muted));
    });
    if let Some(i) = chosen {
        s.view = i;
    }
    ui.pages("view", s.view, VIEWS.len(), PagesLook::DEFAULT, |ui, i| {
        let label = format!("The sky at {}", VIEWS[i].0);
        ui.block(style().w(Len::Fill).h(90.0).radius(10.0).gradient(sky(i)).label(label).role(Role::Image));
    });
}

const KINDS: [(&str, &str); 3] = [
    ("Red cells", "Carry oxygen. They keep for 42 days between 2 and 6 °C."),
    ("Platelets", "Stop bleeding. They keep for 5 days at room temperature, and only while they're moved."),
    ("Plasma", "Carries all the rest. Frozen it keeps for a year."),
];

fn kinds(s: &mut Shelf, ui: &mut Ui) {
    let t = ui.theme;
    ui.row(style().gap(20.0).w(Len::Fill), |ui| {
        // The marker is as big as the tab and behind it
        let marker = style().w(Len::Fill).z(-1).pad_y(0.0).radius(8.0).bg(t.picked());
        let list = style().flow(Flow::Column).gap(2.0).pad_r(12.0).w(150.0).label("Parts of blood");
        let look = TabsLook::DEFAULT.tab(style().pad_x(14.0).radius(8.0)).marker(marker).style(list);
        ui.tabs("kinds", &mut s.kind, &KINDS.map(|(name, _)| name), look);
        let wide = PagesLook::DEFAULT.style(style().w(Len::Fill));
        ui.pages("kind", s.kind, KINDS.len(), wide, |ui, i| ui.text(KINDS[i].1, style().w(Len::Fill)));
    });
}

/// The sky from its top to the horizon.
fn sky(i: usize) -> Gradient {
    let (top, horizon) = match i {
        0 => (0x2b1a3d, 0xe0603f),
        1 => (0x07060f, 0x2a1f4a),
        2 => (0x3f4f86, 0xf2a58c),
        _ => (0x3f86d6, 0xcfe6f7),
    };
    linear(rgb(top), rgb(horizon), 0.25)
}

fn papers(s: &mut Shelf, ui: &mut Ui) {
    let look = TabsLook::DEFAULT.ids(s.ids.clone()).closable(true).reorder(true);
    ui.tabs("papers", &mut s.tab, &s.tabs, look);
    if let Some(i) = ui.closed("papers", &mut s.tab) {
        s.tabs.remove(i);
        s.ids.remove(i);
    }
    if let Some(moved) = ui.reordered("papers") {
        moved.apply(&mut s.tabs);
        moved.apply(&mut s.ids);
        s.tab = moved.follow(s.tab);
    }
    if s.tabs.is_empty() {
        if ui.button("Bring them back", style()) {
            s.tabs = PAPERS.into();
            s.ids = vec![1, 2, 3];
        }
        return;
    }
    ui.pages("paper", s.tab, s.tabs.len(), PagesLook::DEFAULT.ids(s.ids.clone()), |ui, i| {
        let text = match s.ids[i] {
            1 => "Count Dracula had directed me to go to the Golden Krone Hotel.",
            2 => "3 May. Bistritz. Left Munich at 8:35 P.M.",
            _ => "Go at once. Some change over there. Lose no time.",
        };
        ui.text(text, style().w(Len::Fill));
    });
}
