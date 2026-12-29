//! What can be asked, and how it's written: words like in a shell, `click '#save' --double`.

use oxblood_core::{Key, Mods, Vec2, vec2};

use crate::*;

struct Verb {
    name: &'static str,
    /// Words it needs at least
    least: usize,
    /// Its flags with commas between, `=` after those that take a value
    flags: &'static str,
    usage: &'static str,
    what: &'static str,
}

const fn verb(name: &'static str, least: usize, flags: &'static str, usage: &'static str, what: &'static str) -> Verb {
    Verb { name, least, flags, usage, what }
}

#[rustfmt::skip]
const VERBS: [Verb; 28] = [
    verb("snap", 0, "depth=,rects,full,all", "snap [sel] [--depth n] [--rects] [--full] [--all]", "what's in the window"),
    verb("find", 1, "", "find <text>", "nodes with that text in their name, key or value"),
    verb("get", 1, "", "get <sel>", "one node: place, states, style, what moves"),
    verb("why", 1, "", "why <sel>", "how its size and place came about"),
    verb("click", 1, "double,right,at=", "click <sel> [--double] [--right] [--at x,y]", "presses it with the mouse"),
    verb("hover", 1, "at=", "hover <sel> [--at x,y]", "moves the pointer there"),
    verb("type", 1, "replace,enter", "type [sel] <text> [--replace] [--enter]", "types into it, or where the focus is"),
    verb("key", 1, "", "key <ctrl+s> [more keys]", "presses keys"),
    verb("scroll", 1, "", "scroll <sel> [down] [right]", "turns the wheel over it by points, or brings it into view"),
    verb("pinch", 2, "", "pinch <sel> <1.5>", "zooms over it with two fingers"),
    verb("drag", 1, "by=", "drag <from> <to> | drag <sel> --by x,y", "drags with the mouse"),
    verb("focus", 1, "", "focus <sel>", "gives it the keyboard"),
    verb("resize", 2, "", "resize <w> <h>", "the window's inner size in points"),
    verb("theme", 1, "", "theme dark|light", "the system's theme"),
    verb("scale", 1, "", "scale <1.5>", "pixels per point"),
    verb("step", 1, "", "step <ms>", "lets exactly this much time pass"),
    verb("idle", 0, "max=", "idle [--max ms]", "lets time pass until nothing moves"),
    verb("timer", 0, "", "timer", "jumps to the time the app waits for, which snap shows"),
    verb("answer", 1, "", "answer [key] <path ..|item|cancel>", "answers a file dialog or menu, which snap lists"),
    verb("wait", 1, "max=", "wait <sel> [gone] [--max ms]", "waits for a node in real time, for work outside the window"),
    verb("shot", 0, "of=,pad=,zoom=", "shot <out.png> [--of sel] [--pad n] [--zoom n]", "a picture"),
    verb("strip", 0, "every=,count=,of=", "strip <out.png> [--every ms] [--count n] [--of sel] [action ..]", "an animation as one sheet of pictures"),
    verb("lint", 0, "rule=,matrix", "lint [--rule name] [--matrix]", "what's wrong with layout, contrast, names and keys"),
    verb("perf", 0, "", "perf", "how much work a frame is"),
    verb("record", 0, "", "record <file>", "saves everything done since the app started"),
    verb("replay", 0, "", "replay <file>", "does it again and stops at the first difference"),
    verb("help", 0, "", "help", "this list"),
    verb("quit", 0, "", "quit", "ends the app"),
];

#[derive(Clone, Debug, Default)]
pub struct Command {
    pub verb: String,
    pub words: Vec<String>,
    flags: Vec<(String, String)>,
}

pub fn help_text() -> String {
    VERBS.iter().map(|v| format!("{}\n    {}\n", v.usage, v.what)).collect()
}

/// Whether it changes something, so it's answered with the difference and recorded.
pub fn is_action(verb: &str) -> bool {
    matches!(
        verb,
        "click"
            | "hover"
            | "type"
            | "key"
            | "scroll"
            | "drag"
            | "focus"
            | "resize"
            | "theme"
            | "scale"
            | "step"
            | "idle"
            | "wait"
            | "pinch"
            | "timer"
            | "answer"
    )
}

impl Command {
    pub fn parse(args: &[String]) -> Result<Command, Refused> {
        let Some((first, args)) = args.split_first() else { refuse!("say what to do, help lists everything") };
        let Some(verb) = VERBS.iter().find(|v| v.name == first) else {
            refuse!("there's no '{first}'.{} help lists everything", near_verb(first));
        };
        let mut out = Command { verb: first.clone(), ..Command::default() };
        // What follows the options of strip is another command with options of its own
        let mut nested = false;
        let mut args = args.iter();
        while let Some(word) = args.next() {
            let flag = word.strip_prefix("--").filter(|name| !nested && !name.is_empty());
            let Some(flag) = flag else {
                nested = nested || (verb.name == "strip" && is_action(word));
                out.words.push(word.clone());
                continue;
            };
            let (name, value) = match flag.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (flag, None),
            };
            let mut known = verb.flags.split(',');
            if known.clone().any(|f| f.strip_suffix('=') == Some(name)) {
                let Some(value) = value.or_else(|| args.next().map(String::as_str)) else {
                    refuse!("--{name} needs a value: {}", verb.usage);
                };
                out.flags.push((name.to_owned(), value.to_owned()));
            } else if known.any(|f| f == name) {
                out.flags.push((name.to_owned(), String::new()));
            } else {
                refuse!("{first} has no --{name}: {}", verb.usage);
            }
        }
        if out.words.len() < verb.least {
            refuse!("{first} needs more: {}\n# starts a comment in most shells, quote selectors: '#save'", verb.usage);
        }
        Ok(out)
    }

    /// The words it was made from, with the flags at the end.
    pub fn to_words(&self) -> Vec<String> {
        let mut out = vec![self.verb.clone()];
        out.extend_from_slice(&self.words);
        out.extend(
            self.flags.iter().map(
                |(name, value)| {
                    if value.is_empty() { format!("--{name}") } else { format!("--{name}={value}") }
                },
            ),
        );
        out
    }

    pub fn has(&self, name: &str) -> bool {
        self.value(name).is_some()
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.flags.iter().find(|(flag, _)| flag == name).map(|(_, value)| value.as_str())
    }

    pub fn number(&self, name: &str, fallback: f32) -> Result<f32, Refused> {
        self.value(name).map_or(Ok(fallback), |text| to_number(text, &format!("--{name}")))
    }
}

fn near_verb(word: &str) -> String {
    match VERBS.iter().find(|v| damerau_levenshtein(v.name, word) <= 2) {
        Some(v) => format!(" Did you mean {}?", v.name),
        None => String::new(),
    }
}

/// How many letters to add, leave out, change or swap with their neighbor to make one from the other. In bytes, as names
/// are mostly ASCII.
pub(crate) fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut before = vec![0; b.len() + 1];
    let mut last: Vec<usize> = (0..=b.len()).collect();
    let mut now = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        now[0] = i;
        for k in 1..=b.len() {
            let changed = last[k - 1] + usize::from(a[i - 1] != b[k - 1]);
            now[k] = changed.min(last[k] + 1).min(now[k - 1] + 1);
            if i > 1 && k > 1 && a[i - 1] == b[k - 2] && a[i - 2] == b[k - 1] {
                now[k] = now[k].min(before[k - 2] + 1);
            }
        }
        std::mem::swap(&mut before, &mut last);
        std::mem::swap(&mut last, &mut now);
    }
    last[b.len()]
}

/// A number, or a complaint that names `what`.
pub fn to_number(text: &str, what: &str) -> Result<f32, Refused> {
    match text.parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(x as f32),
        _ => refuse!("{what} has to be a number, not '{text}'"),
    }
}

/// `12,-8`
pub fn pair(text: &str, what: &str) -> Result<Vec2, Refused> {
    match text.split_once(',') {
        Some((x, y)) if !y.contains(',') => Ok(vec2(to_number(x.trim(), what)?, to_number(y.trim(), what)?)),
        _ => refuse!("{what} has to be two numbers like 12,-8, not '{text}'"),
    }
}

/// Splits a line like a shell. Quotes of one kind keep the other kind.
pub fn split_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted_by = None;
    for c in line.chars() {
        if let Some(quote) = quoted_by {
            if c == quote {
                quoted_by = None
            } else {
                word.get_or_insert_default().push(c)
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                quoted_by = Some(c);
                word.get_or_insert_default();
            }
            ' ' | '\t' | '\r' | '\n' => out.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    out
}

/// The words as a line that [`split_words`] takes apart again.
pub fn join_words(words: &[String]) -> String {
    let mut out = String::new();
    for w in words {
        if !out.is_empty() {
            out.push(' ');
        }
        if !w.is_empty() && !w.contains([' ', '#', '"', '\'']) {
            out += w;
        } else if w.contains('\'') && !w.contains('"') {
            out += &format!("\"{w}\"");
        } else {
            out += &format!("'{}'", w.replace('\'', "'\"'\"'"));
        }
    }
    out
}

const KEY_NAMES: [(&str, Key); 42] = [
    ("enter", Key::Enter),
    ("return", Key::Enter),
    ("escape", Key::Escape),
    ("esc", Key::Escape),
    ("tab", Key::Tab),
    ("space", Key::Space),
    ("backspace", Key::Backspace),
    ("delete", Key::Delete),
    ("del", Key::Delete),
    ("insert", Key::Insert),
    ("home", Key::Home),
    ("end", Key::End),
    ("pageup", Key::PageUp),
    ("pagedown", Key::PageDown),
    ("left", Key::Left),
    ("right", Key::Right),
    ("up", Key::Up),
    ("down", Key::Down),
    ("menu", Key::Menu),
    ("f1", Key::F1),
    ("f2", Key::F2),
    ("f3", Key::F3),
    ("f4", Key::F4),
    ("f5", Key::F5),
    ("f6", Key::F6),
    ("f7", Key::F7),
    ("f8", Key::F8),
    ("f9", Key::F9),
    ("f10", Key::F10),
    ("f11", Key::F11),
    ("f12", Key::F12),
    ("-", Key::Minus),
    ("=", Key::Equal),
    ("[", Key::BracketLeft),
    ("]", Key::BracketRight),
    ("\\", Key::Backslash),
    (";", Key::Semicolon),
    ("'", Key::Quote),
    (",", Key::Comma),
    (".", Key::Period),
    ("/", Key::Slash),
    ("`", Key::Backquote),
];

#[rustfmt::skip]
const LETTER_KEYS: [Key; 26] = [
    Key::A, Key::B, Key::C, Key::D, Key::E, Key::F, Key::G, Key::H, Key::I, Key::J, Key::K, Key::L, Key::M,
    Key::N, Key::O, Key::P, Key::Q, Key::R, Key::S, Key::T, Key::U, Key::V, Key::W, Key::X, Key::Y, Key::Z,
];

const DIGIT_KEYS: [Key; 10] =
    [Key::D0, Key::D1, Key::D2, Key::D3, Key::D4, Key::D5, Key::D6, Key::D7, Key::D8, Key::D9];

/// A key as it's pressed, with the text it types.
#[derive(Clone, Debug)]
pub struct Stroke {
    pub key: Key,
    pub mods: Mods,
    pub text: String,
}

impl Stroke {
    /// `ctrl+shift+s`, `Enter`, `a`
    pub fn parse(name: &str) -> Result<Stroke, Refused> {
        let mut mods = Mods::DEFAULT;
        let lower = name.to_ascii_lowercase();
        let mut rest = lower.as_str();
        while let Some((before, after)) = rest.split_once('+') {
            match before {
                "ctrl" => mods.ctrl = true,
                "shift" => mods.shift = true,
                "alt" => mods.alt = true,
                "super" | "cmd" => mods.super_key = true,
                _ => break,
            }
            rest = after;
        }
        let types = !mods.ctrl && !mods.alt && !mods.super_key;
        let (key, text) = match rest.as_bytes() {
            [c @ b'a'..=b'z'] => {
                let text = if mods.shift { rest.to_ascii_uppercase() } else { rest.to_owned() };
                (LETTER_KEYS[usize::from(c - b'a')], text)
            }
            [c @ b'0'..=b'9'] => {
                (DIGIT_KEYS[usize::from(c - b'0')], if mods.shift { String::new() } else { rest.to_owned() })
            }
            _ => {
                let Some((_, key)) = KEY_NAMES.iter().find(|(known, _)| *known == rest) else {
                    refuse!(
                        "there's no key '{name}'. Keys are like a, F5, Enter, Tab, Escape, Down, ctrl+shift+s. To enter text use type"
                    );
                };
                let text = match rest {
                    _ if mods.shift => "",
                    "space" => " ",
                    _ if rest.len() == 1 => rest,
                    _ => "",
                };
                (*key, text.to_owned())
            }
        };
        Ok(Stroke { key, mods, text: if types { text } else { String::new() } })
    }
}

#[cfg(test)]
mod tests;
