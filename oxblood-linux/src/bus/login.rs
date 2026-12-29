//! Starting with the session, by a file in `~/.config/autostart`. That's no matter of the bus, but of the desktop.

use super::{link_at, variable};
use std::fs::{DirBuilder, File, OpenOptions, remove_file};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// Starts this program with `arguments` when the user signs in, or no longer. `name` is what the user sees in the list
/// of such programs. `arguments` are written as in a shell. False when the file couldn't be written.
pub fn start_at_login(name: &str, on: bool, arguments: &str) -> bool {
    let Some(folder) = config_folder() else { return false };
    let autostart = folder.join("autostart");
    let file = autostart.join(file_name(name));
    if !on {
        return remove_file(&file).is_ok() || File::open(&file).is_err();
    }
    // An AppImage's program is only there while it runs, but it says where it lies itself
    let mut program = variable("APPIMAGE");
    if program.is_empty() {
        program = link_at("/proc/self/exe");
    }
    if program.is_empty() {
        return false;
    }
    make_folder(&folder);
    make_folder(&autostart);
    write_file(&file, &login_entry(name, &program, arguments))
}

pub fn starts_at_login(name: &str) -> bool {
    config_folder().is_some_and(|folder| entry_counts(&read_file(&folder.join("autostart").join(file_name(name)))))
}

fn config_folder() -> Option<PathBuf> {
    let set = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|set| set.is_absolute());
    set.or_else(|| {
        let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
        Some(PathBuf::from(home).join(".config"))
    })
}

pub(super) fn file_name(name: &str) -> String {
    format!("{}.desktop", name.replace('/', "-").replace('\0', ""))
}

/// Desktops leave an entry there and switch it off, when the user does that in their settings.
pub(super) fn entry_counts(entry: &str) -> bool {
    !entry.is_empty()
        && !entry
            .lines()
            .map(|line| line.replace(' ', ""))
            .any(|plain| plain == "Hidden=true" || plain == "X-GNOME-Autostart-enabled=false")
}

pub(super) fn login_entry(name: &str, program: &str, arguments: &str) -> String {
    // Every line of an entry has its own backslashes, on top of those of the command
    let command = format!("{} {}", quoted(program), arguments.replace('%', "%%"));
    format!("[Desktop Entry]\nType=Application\nName={}\nExec={}\n", in_entry(name), in_entry(command.trim()))
}

/// A word of a command, where `%` starts a placeholder.
pub(super) fn quoted(word: &str) -> String {
    let mut out = String::from("\"");
    for c in word.chars() {
        match c {
            '%' => out.push('%'),
            '\\' | '"' | '`' | '$' => out.push('\\'),
            _ => {}
        }
        out.push(c);
    }
    out.push('"');
    out
}

pub(super) fn in_entry(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\n', "\\n")
}

/// It may be there already, and if it can't be made, writing into it fails.
fn make_folder(path: &Path) {
    _ = DirBuilder::new().mode(0o700).create(path);
}

/// The start of a small file, empty when it's not there.
fn read_file(path: &Path) -> String {
    let mut bytes = Vec::new();
    match File::open(path).and_then(|file| file.take(8192).read_to_end(&mut bytes)) {
        Ok(_) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => String::new(),
    }
}

fn write_file(path: &Path, text: &str) -> bool {
    let file = OpenOptions::new().write(true).create(true).truncate(true).mode(0o644).open(path);
    file.and_then(|mut file| file.write_all(text.as_bytes())).is_ok()
}
