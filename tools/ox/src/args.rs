//! What's on the command line, before anything is done with it.

use std::io;

/// Something to tell the user, who can do something about it.
#[derive(Debug, PartialEq, Eq)]
pub struct Trouble {
    pub why: String,
}

/// Leaves the function with a [`Trouble`].
macro_rules! fail {
    ($($why:tt)*) => {
        return Err($crate::args::Trouble { why: format!($($why)*) })
    };
}
pub(crate) use fail;

impl From<io::Error> for Trouble {
    fn from(e: io::Error) -> Self {
        Self { why: message(&e) }
    }
}

impl From<oxblood_drive::Refused> for Trouble {
    fn from(refused: oxblood_drive::Refused) -> Self {
        Self { why: refused.why }
    }
}

/// What the system says, without its number.
pub fn message(e: &io::Error) -> String {
    let text = e.to_string();
    match text.find(" (os error ") {
        Some(end) => text[..end].to_owned(),
        None => text,
    }
}

/// The same as a trouble with a file.
pub fn trouble_with(path: &str) -> impl FnOnce(io::Error) -> Trouble {
    move |e| Trouble { why: format!("{path}: {}", message(&e)) }
}

#[derive(Debug, Default)]
pub struct Args {
    /// From `-s name`
    pub session: Option<String>,
    /// Answers as they come from the app
    pub json: bool,
    pub words: Vec<String>,
}

impl Args {
    /// Options of `ox` itself stand before the command, everything behind it belongs to the command.
    pub fn parse(all: &[String]) -> Result<Args, Trouble> {
        let mut out = Args::default();
        let mut rest = all;
        loop {
            rest = match rest {
                [first, rest @ ..] if first == "--json" => {
                    out.json = true;
                    rest
                }
                [first, rest @ ..] if first == "-s" => {
                    let [name, rest @ ..] = rest else {
                        fail!("-s needs the name of a session, ox list shows them");
                    };
                    if !is_name(name) {
                        fail!("a session's name has only letters, digits, - and _");
                    }
                    out.session = Some(name.clone());
                    rest
                }
                _ => break,
            };
        }
        out.words = rest.to_vec();
        Ok(out)
    }
}

fn is_name_letter(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// Fit to be a file's name on every system.
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 60 && name.chars().all(is_name_letter)
}

/// `C:\apps\My App.exe` is the session `My-App`.
pub fn name_of(program: &str) -> String {
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let stem = file.strip_suffix(".exe").unwrap_or(file);
    let out: String = stem.chars().take(60).map(|c| if is_name_letter(c) { c } else { '-' }).collect();
    if out.is_empty() { "app".into() } else { out }
}

/// The file a command reads or writes, which the app never hears of.
#[derive(Debug, PartialEq, Eq)]
pub enum Files {
    None,
    Read(String),
    Write(String),
}

/// Takes the file out of `words`. The app may run in another folder, and maybe can't write at all.
pub fn take_file(words: &mut Vec<String>) -> Result<Files, Trouble> {
    let Some(verb) = words.first() else { return Ok(Files::None) };
    match verb.as_str() {
        "record" | "replay" => {
            if words.len() != 2 {
                fail!("{verb} needs one file: ox {verb} steps.jsonl");
            }
            let path = words.remove(1);
            Ok(if words[0] == "record" { Files::Write(path) } else { Files::Read(path) })
        }
        "shot" | "strip" => match words.iter().skip(1).position(|w| w.ends_with(".png") && !w.starts_with("--")) {
            Some(i) => Ok(Files::Write(words.remove(i + 1))),
            None => fail!("{verb} needs a file that ends in .png: ox {verb} out.png"),
        },
        _ => Ok(Files::None),
    }
}
