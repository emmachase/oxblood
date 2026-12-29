use oxblood::{
    Align, AreaOptions, FieldOptions, Len, NumberOptions, Shortcut, ShortcutOptions, Steps, Ui, range, style,
};

use crate::panel;

pub struct Form {
    name: String,
    mail: String,
    secret: String,
    find: String,
    note: String,
    weight: f32,
    code: String,
    /// Who the code belongs to, and whether it was looked up for nothing
    donor: &'static str,
    nobody: bool,
    note_keys: Option<Shortcut>,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            name: "Lucy Westenra".into(),
            mail: "lucy@example".into(),
            secret: "garlic".into(),
            find: String::new(),
            note:
                "Sleeps badly. Pale in the morning, better by night.\nTwo small marks on the neck, 中文 and עברית too."
                    .into(),
            weight: 58.5,
            code: "MH-1872".into(),
            donor: "",
            nobody: false,
            note_keys: Shortcut::parse("Ctrl+Shift+N"),
        }
    }
}

const CODES: [(&str, &str); 3] =
    [("LW-1878", "Lucy Westenra, A+"), ("MH-1872", "Mina Harker, 0\u{2212}"), ("RR-1838", "R. M. Renfield, B+")];

fn look_up(f: &mut Form) {
    let code = f.code.trim().to_uppercase();
    f.donor = CODES.iter().find(|(known, _)| *known == code).map_or("", |(_, who)| who);
    f.nobody = f.donor.is_empty();
}

pub fn page(f: &mut Form, ui: &mut Ui) {
    ui.grid(style().cols(2).gap(24.0), |ui| {
        panel(ui, "Text", |ui| texts(f, ui));
        panel(ui, "Numbers and keys", |ui| numbers_and_keys(f, ui));
    });
    panel(ui, "Notes", |ui| {
        if let Some(keys) = f.note_keys
            && ui.shortcut_of(keys)
        {
            ui.set_focus(ui.id_inside("note"));
        }
        let note = AreaOptions::DEFAULT.min_lines(5).limit(400).counter(true);
        ui.text_area("Note", &mut f.note, note.style(style().key("note").w(Len::Fill)));
    });
}

fn texts(f: &mut Form, ui: &mut Ui) {
    let wide = FieldOptions::DEFAULT.style(style().w(Len::Fill));
    let titled = wide.clone().titled(true);
    ui.text_field("Name", &mut f.name, titled.clone().clear(true).hint("Who is it?"));
    let error = if f.mail.contains('.') { "" } else { "Something is missing after the @" };
    ui.text_field("Mail", &mut f.mail, titled.clone().helper("Only for appointments").error(error));
    ui.text_field("Password", &mut f.secret, titled.password(true));
    ui.search_field("Search", &mut f.find, wide.hint("Search donors"));
}

fn numbers_and_keys(f: &mut Form, ui: &mut Ui) {
    let kilos = NumberOptions::DEFAULT.titled(true).after("kg").style(style().w(Len::Fill));
    ui.number_field("Weight", &mut f.weight, range(30.0, 200.0, Steps::DEFAULT.step(0.5)), kilos);
    ui.row(style().w(Len::Fill).align(Align::Baseline).gap(8.0), |ui| {
        let helper = if f.donor.is_empty() { "Try LW-1878 or RR-1838 too" } else { f.donor };
        let error = if f.nobody { "Nobody has this code" } else { "" };
        let code = FieldOptions::DEFAULT.titled(true).helper(helper).error(error).style(style().w(Len::Fill));
        let changed = ui.text_field("Donor code", &mut f.code, code);
        let entered = ui.submitted();
        if changed {
            f.donor = "";
            f.nobody = false;
        }
        if ui.button("Look up", style()) || entered {
            look_up(f);
        }
    });
    let helper = if f.note_keys.is_some() { "Press it anywhere on this page" } else { "Click it, then press the keys" };
    let keys = ShortcutOptions::DEFAULT.titled(true).helper(helper).style(style().w(Len::Fill));
    ui.shortcut_field("Shortcut for a new note", &mut f.note_keys, keys);
}
