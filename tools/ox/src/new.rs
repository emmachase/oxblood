//! `ox new`: a folder with an app that works, and what an agent has to know to go on.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use oxblood_drive::json;

use crate::args::{Trouble, fail, name_of, trouble_with};

const MANIFEST: &str = r#"[package]
name = "@name"
version = "0.1.0"
edition = "2024"

[features]
# For agents and scripts, who drive it with `ox`. People don't need it.
drive = ["oxblood/drive"]

[dependencies]
oxblood = { path = @library }

[dev-dependencies]
oxblood-drive = { path = @driver }

[profile.release]
panic = "abort"
lto = "fat"
codegen-units = 1
strip = true

# Also inside of another workspace it's one of its own
[workspace]
"#;

const MAIN: &str = r#"use oxblood as ox;
use oxblood::{Ui, style};

#[derive(Default)]
struct App {
    count: i64,
}

fn view(app: &mut App, ui: &mut Ui) {
    let t = ui.theme;
    ui.col(style().fill().center().gap(16.0).bg(t.bg), |ui| {
        ui.text(&app.count.to_string(), style().key("count").size(48.0).bold());
        ui.row(style().gap(8.0), |ui| {
            if ui.button("Less", style()) {
                app.count -= 1;
            }
            if ui.button("More", style()) {
                app.count += 1;
            }
        });
    });
}

fn main() {
    let mut app = App::default();
    let mut win = ox::open(ox::window("@name", 420.0, 280.0));
    while win.frame() {
        view(&mut app, &mut win.ui);
    }
}

#[cfg(test)]
mod tests;
"#;

const TESTS: &str = r#"use std::rc::Rc;

use oxblood::MonoFonts;
use oxblood_drive::Drive;

use super::*;

/// Runs commands of `ox` against the view, without a window, and gives the last answer or the first complaint.
fn told(app: &mut App, commands: &[&str]) -> String {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    let mut d = Drive::new();
    let mut text = String::new();
    for line in commands {
        text = d.tell(&mut ui, line, |ui| view(app, ui));
        if !d.ok {
            return format!("{line}: {text}");
        }
    }
    text
}

#[test]
fn more_counts_up() {
    let mut app = App::default();
    let text = told(&mut app, &["click More", "click More"]);
    assert_eq!(app.count, 2);
    assert!(text.contains("text \"2\" #count (was \"1\")"), "{text}");
}

#[test]
fn nothing_is_wrong_with_the_layout() {
    assert_eq!(told(&mut App::default(), &["lint"]), "nothing found\n");
}
"#;

const AGENTS: &str = r##"# Working on this app

A native window in Rust, made with oxblood (in `@root`, don't change it for the app's sake).

    cargo test                       # runs views without a window, see src/tests.rs
    cargo build --features drive     # with the driver in it, for ox
    ox start target/debug/@name      # runs it without a window and shows what's in it
    ox click More                    # answers with what changed
    ox shot out.png                  # then look at the picture
    ox lint --matrix                 # overflow, contrast, names and more, in many sizes and both themes
    ox stop
    cargo build --release            # the program for people, smaller and without the driver
    ox pack target/release/@name.exe # and on Windows without a console window

`ox help` lists every command. After building again, `ox stop` and `ox start`.

## The API in short

- `view(&mut app, ui)` declares the whole window in every frame. Change `app` right there: `if ui.button("Save", style()) { .. }`.
- Boxes: `ui.col`, `ui.row`, `ui.stack`, `ui.grid`, `ui.block`, and `ui.text`. All take the same style:
  `ui.row(style().gap(8.0).align(Align::Center).w(Len::Fill).bg(ui.theme.panel), |ui| { .. })`.
- Sizes: `Len::Fit` (the content), `Len::Fill` (what's left), `200.0` or `Len::Px(200.0)` points.
- Lists: `for x in &items { ui.each(x.id, |ui| { .. }) }`, or state and motion stay behind when items move.
- `.key("name")` gives a node a name that stays. `ox` finds it as `#name`.
- Moving: `.hover(..)`, `.press(..)`, `.enter(..)` and `.exit(..)` take a `look()`, and changes of style move there by themselves.
- Colors come from `ui.theme`, so dark and light both work.
- Icons without text and pictures need `.label("..")`.
- Files, network and other effects belong between frames in `main`, not in `view`.

All of the style is in `oxblood-core/src/style.rs`, the rest of `ui` in `oxblood-core/src/ui.rs`.
"##;

/// A folder's name as that of a crate: `My App-2` is `my_app_2`.
pub fn app_name(folder: &str) -> String {
    let name = name_of(folder).to_ascii_lowercase();
    let mut out = name.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("_");
    if !out.starts_with(|c: char| !c.is_ascii_digit()) {
        out.insert_str(0, "app_");
    }
    // These are taken
    if ["ox", "oxblood", "std", "core", "alloc", "test", "proc_macro"].contains(&out.as_str()) {
        out += "_app";
    }
    out
}

fn is_library(root: &Path) -> bool {
    root.join("oxblood/Cargo.toml").is_file() && root.join("oxblood-drive/Cargo.toml").is_file()
}

/// oxblood's folder: the given one, or the one this program was built in.
fn find_library(given: Option<&str>) -> Result<PathBuf, Trouble> {
    if let Some(given) = given {
        if !is_library(Path::new(given)) {
            fail!("{given} isn't oxblood's folder, there's no oxblood/Cargo.toml in it");
        }
        return Ok(std::path::absolute(given)?);
    }
    match env::current_exe()?.ancestors().find(|at| is_library(at)) {
        Some(root) => Ok(root.to_owned()),
        None => fail!("can't find oxblood from here, say where it is: ox new <folder> --oxblood <path>"),
    }
}

pub fn manifest(name: &str, root: &Path) -> String {
    // What's escaped in JSON is in TOML too
    let quoted = |inside: &str| {
        let mut out = String::new();
        json::push_str(&mut out, &root.join(inside).to_string_lossy());
        out
    };
    MANIFEST.replace("@name", name).replace("@library", &quoted("oxblood")).replace("@driver", &quoted("oxblood-drive"))
}

pub fn new_app(words: &[String]) -> Result<String, Trouble> {
    let mut folder = None;
    let mut library = None;
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if word == "--oxblood"
            && let Some(path) = words.next()
        {
            library = Some(path.as_str());
        } else if folder.is_none() && !word.starts_with('-') {
            folder = Some(word.as_str());
        } else {
            fail!("ox new <folder> [--oxblood <path>]");
        }
    }
    let Some(folder) = folder else { fail!("ox new needs a folder: ox new my-app") };
    let at = Path::new(folder);
    if at.is_file() || fs::read_dir(at).is_ok_and(|mut inside| inside.next().is_some()) {
        fail!("{folder} isn't empty");
    }
    let root = find_library(library)?;
    let name = app_name(folder);
    fs::create_dir_all(at.join("src")).map_err(trouble_with(folder))?;
    for (path, text) in [
        ("Cargo.toml", manifest(&name, &root)),
        ("src/main.rs", MAIN.replace("@name", &name)),
        ("src/tests.rs", TESTS.to_owned()),
        ("AGENTS.md", AGENTS.replace("@name", &name).replace("@root", &root.to_string_lossy())),
        (".gitignore", "/target/\n".to_owned()),
    ] {
        let path = at.join(path);
        fs::write(&path, text).map_err(trouble_with(&path.to_string_lossy()))?;
    }
    Ok(format!("made {folder} with {}. AGENTS.md says how to go on\n", root.display()))
}
