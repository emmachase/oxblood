//! The `ox` command: starts an app made with oxblood without a window and hands it commands from a shell.

#![cfg_attr(not(windows), forbid(unsafe_code))]

mod args;
mod calls;
mod keeper;
mod lines;
mod new;
mod pack;
mod resources;
mod sessions;
mod shader;
#[cfg(test)]
mod tests;

use std::{
    env, fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use oxblood_drive::{Answered, Command, Picture, ask_line, help_text, png};

use crate::{
    args::{Args, Files, Trouble, fail, take_file, trouble_with},
    calls::{call, choose, is_alive, start},
    keeper::{keep, log_path},
    new::new_app,
    pack::pack,
    sessions::{all_sessions, forget_session, sessions_folder},
    shader::shader,
};

const HELP: &str = "\
ox looks at and controls an app made with oxblood, without a window.

ox start <app.exe> [args ..]     runs it and shows what's in it
ox stop                          ends it
ox list                          the apps that run
ox log                           what the app printed
ox new <folder>                  a new app
ox pack <app.exe> [--icon <app.ico>]
                                  without a console window, for giving it to people
ox shader <file.hlsl>            compiles an app's own shader and makes the Rust for it
ox svg <file.svg>                the icon in a file, as text for ui.icon and icon:
ox diff <a.png> <b.png> [out.png]  how two pictures differ, and where
ox [-s name] [--json] <command>  -s when several apps run

<sel> is #key, a ref like e4kd from snap, a name, or role \"Name\". Quote it: '#save'
";

/// What a call prints, and whether it went well.
struct Reply {
    ok: bool,
    text: String,
}

fn good(text: impl Into<String>) -> Reply {
    Reply { ok: true, text: text.into() }
}

fn main() -> ExitCode {
    let words: Vec<String> = env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    let mut reply = run(&words).unwrap_or_else(|Trouble { why }| Reply { ok: false, text: why });
    if !reply.text.is_empty() && !reply.text.ends_with('\n') {
        reply.text.push('\n');
    }
    // Whether or not somebody still reads it
    if reply.ok {
        let _ = io::stdout().write_all(reply.text.as_bytes());
        ExitCode::SUCCESS
    } else {
        let _ = io::stderr().write_all(reply.text.as_bytes());
        ExitCode::FAILURE
    }
}

fn run(all: &[String]) -> Result<Reply, Trouble> {
    if let [first, name, program, rest @ ..] = all
        && first == "__keep"
    {
        keep(name, program, rest)?;
        return Ok(good(""));
    }
    let args = Args::parse(all)?;
    let (verb, rest) = args.words.split_first().map_or(("help", &[][..]), |(verb, rest)| (verb.as_str(), rest));
    let session = args.session.as_deref();
    match verb {
        "help" | "--help" | "-h" => Ok(good(format!("{HELP}\nCommands for the app:\n{}", help_text()))),
        "new" => new_app(rest).map(good),
        "pack" => pack(rest).map(good),
        "shader" => shader(rest).map(good),
        "svg" => icon_text(rest).map(good),
        "diff" => diff(rest),
        "start" => {
            let [program, rest @ ..] = rest else { fail!("say which program: ox start path/to/app.exe") };
            start(&sessions_folder()?, session, program, rest).map(good)
        }
        "list" => Ok(good(list(&sessions_folder()?))),
        "log" => {
            let folder = sessions_folder()?;
            let s = choose(&folder, session)?;
            let log = fs::read(log_path(&folder, &s.name)).unwrap_or_default();
            Ok(good(String::from_utf8_lossy(&log)))
        }
        _ => pass_on(&sessions_folder()?, args),
    }
}

fn icon_text(words: &[String]) -> Result<String, Trouble> {
    let [path] = words else { fail!("say which file: ox svg heart.svg") };
    let Ok(file) = fs::read_to_string(path) else { fail!("can't read {path}") };
    let text = oxblood_core::svg(&file);
    if text.is_empty() {
        fail!("there's no path or shape in {path}");
    }
    Ok(format!("\"{text}\"\n"))
}

fn list(folder: &Path) -> String {
    let mut out = String::new();
    for s in all_sessions(folder) {
        if is_alive(&s) {
            out += &format!("{}  {}\n", s.name, s.program);
        } else {
            forget_session(folder, &s.name);
        }
    }
    if out.is_empty() { "no app runs\n".into() } else { out }
}

/// Everything else is the app's business, only files are read and written here.
fn pass_on(folder: &Path, args: Args) -> Result<Reply, Trouble> {
    let mut words = args.words;
    if words[0] == "stop" {
        words[0] = "quit".into();
    }
    let files = take_file(&mut words)?;
    // Mistakes are told even when no app runs
    Command::parse(&words)?;
    let input = match &files {
        Files::Read(path) => match fs::read(path).map(String::from_utf8) {
            Ok(Ok(text)) => text,
            Ok(Err(_)) => fail!("{path} isn't a recording"),
            Err(e) => return Err(trouble_with(path)(e)),
        },
        _ => String::new(),
    };
    let s = choose(folder, args.session.as_deref())?;
    let Some(line) = call(&s, &ask_line(1, &words, &input))? else {
        forget_session(folder, &s.name);
        if words[0] == "quit" {
            return Ok(good(format!("'{}' was gone already", s.name)));
        }
        fail!("'{}' is gone. Start it again: ox start '{}'", s.name, s.program);
    };
    let a = Answered::parse(&line)?;
    let mut text = if args.json { line } else { a.text };
    if let Files::Write(path) = files
        && a.ok
    {
        fs::write(&path, a.save).map_err(trouble_with(&path))?;
        if !args.json {
            text = format!("{path}: {text}");
        }
    }
    Ok(Reply { ok: a.ok, text })
}

fn diff(words: &[String]) -> Result<Reply, Trouble> {
    let (a, b, out) = match words {
        [a, b] => (a, b, None),
        [a, b, out] => (a, b, Some(out)),
        _ => fail!("ox diff <a.png> <b.png> [out.png]"),
    };
    let a = load_picture(a)?;
    let b = load_picture(b)?;
    if a.w != b.w || a.h != b.h {
        return Ok(Reply { ok: false, text: format!("different sizes: {}x{} and {}x{}", a.w, a.h, b.w, b.h) });
    }
    let d = a.compare(&b, 2);
    if d.pixels == 0 {
        return Ok(good("the same"));
    }
    if let Some(out) = out {
        fs::write(out, a.differences(&b, 2).to_png()).map_err(trouble_with(out))?;
    }
    Ok(Reply { ok: false, text: format!("{} pixels differ, all in {}x{} at {},{}", d.pixels, d.w, d.h, d.x, d.y) })
}

fn load_picture(path: &str) -> Result<Picture, Trouble> {
    let bytes = fs::read(path).map_err(trouble_with(path))?;
    match png::decode(&bytes) {
        Ok(picture) => Ok(picture),
        Err(bad) => fail!("{path}: {}", bad.why),
    }
}
