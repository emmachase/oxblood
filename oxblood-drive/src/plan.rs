//! Turns a command into steps.

use oxblood_core::{Event, MouseButton, Vec2, vec2};

use crate::*;

/// One step of a command. `slot` 0 is what it's about, 1 where a drag goes.
#[derive(Clone, Debug)]
pub(crate) enum Step {
    Feed(Event),
    Find {
        slot: usize,
        sel: String,
    },
    Enabled(usize),
    Reveal(usize),
    Point {
        slot: usize,
        at: Option<Vec2>,
    },
    OnTop(usize),
    Down {
        button: MouseButton,
        clicks: u32,
    },
    Up(MouseButton),
    /// A part of the way from slot 0 to slot 1, or by this much
    Toward {
        by: Option<Vec2>,
        part: f32,
    },
    Wheel(Vec2),
    Pinch(f32),
    /// To the time the app waits for
    Jump,
    Reply(Vec<String>),
    ClickInto(usize),
    HasFocus,
    GiveFocus(usize),
    Time(f32),
    Settle(f32),
    Until {
        sel: String,
        gone: bool,
        max: f32,
    },
    Look,
    Film {
        every: f32,
        count: usize,
    },
    /// The window's size and scale, the rest stays
    Size {
        w: Option<f32>,
        h: Option<f32>,
        scale: Option<f32>,
    },
    Still,
    LintHere,
    /// The same for a width between those of a matrix
    LintBetween,
    /// Lints in up to 3 widths, 2 scales and both themes, and in the widths between, then goes back
    Matrix,
    /// Answers with what changed
    Answer,
    /// Answers a question about the tree as it is
    Tell,
    ReplayStart,
}

/// How long animations may take before something counts as endless
pub(crate) const PATIENCE: f32 = 3.0;

pub(crate) fn plan_all(c: &Command) -> Result<Vec<Step>, Refused> {
    let mut steps = Vec::new();
    match c.verb.as_str() {
        "help" | "quit" | "perf" | "record" | "find" => {}
        "replay" => return Ok(vec![Step::ReplayStart]),
        "snap" if c.words.is_empty() => {}
        "snap" | "get" | "why" => steps.push(Step::Find { slot: 0, sel: c.words.join(" ") }),
        "shot" => {
            if let Some(sel) = c.value("of") {
                steps.push(Step::Find { slot: 0, sel: sel.to_owned() });
                steps.push(Step::Reveal(0));
                steps.push(Step::Settle(PATIENCE));
            }
            c.number("zoom", 1.0)?;
            c.number("pad", 0.0)?;
            steps.push(Step::Look);
        }
        "strip" => return plan_strip(c),
        "lint" => plan_lint(c, &mut steps)?,
        verb => {
            steps = plan_action(c)?;
            // Waiting and stepping end where they end
            if !matches!(verb, "step" | "idle") {
                steps.push(Step::Settle(PATIENCE));
            }
            steps.push(Step::Answer);
            return Ok(steps);
        }
    }
    steps.push(Step::Tell);
    Ok(steps)
}

/// The steps of an action, without waiting for its end.
fn plan_action(c: &Command) -> Result<Vec<Step>, Refused> {
    let mut steps = Vec::new();
    let at = c.value("at").map(|text| pair(text, "--at")).transpose()?;
    // Selectors with spaces work without quotes where nothing else can follow
    let all = || c.words.join(" ");
    let find = |slot: usize, word: &str| Step::Find { slot, sel: word.to_owned() };
    match c.verb.as_str() {
        "click" => {
            let button = if c.has("right") { MouseButton::Right } else { MouseButton::Left };
            steps = vec![
                find(0, &all()),
                Step::Enabled(0),
                Step::Reveal(0),
                Step::Point { slot: 0, at },
                Step::OnTop(0),
                Step::Down { button, clicks: 1 },
                Step::Up(button),
            ];
            if c.has("double") {
                steps.push(Step::Down { button, clicks: 2 });
                steps.push(Step::Up(button));
            }
        }
        "hover" => steps = vec![find(0, &all()), Step::Reveal(0), Step::Point { slot: 0, at }, Step::OnTop(0)],
        "type" => {
            let (field, text) = match &c.words[..] {
                [text] => (None, text),
                [field, text] => (Some(field), text),
                _ => refuse!("type takes a selector and a text, each in quotes: type '#name' 'some text'"),
            };
            if let Some(field) = field {
                steps.push(find(0, field));
                steps.push(Step::Enabled(0));
                steps.push(Step::ClickInto(0));
            }
            steps.push(Step::HasFocus);
            if c.has("replace") {
                push_stroke(&mut steps, "ctrl+a")?;
            } else if field.is_some() {
                push_stroke(&mut steps, "ctrl+End")?;
            }
            push_typed(&mut steps, text)?;
            if c.has("enter") {
                push_stroke(&mut steps, "Enter")?;
            }
        }
        "key" => {
            for key in &c.words {
                push_stroke(&mut steps, key)?;
            }
        }
        "scroll" => {
            steps = vec![find(0, &c.words[0]), Step::Reveal(0)];
            if c.words.len() > 1 {
                let down = to_number(&c.words[1], "how far down")?;
                let right = c.words.get(2).map_or(Ok(0.0), |text| to_number(text, "how far right"))?;
                steps.push(Step::Point { slot: 0, at: None });
                steps.push(Step::Wheel(vec2(right, down)));
            }
        }
        "pinch" => {
            let by = to_number(&c.words[c.words.len() - 1], "how much to pinch")?;
            if by <= 0.0 || by > 100.0 || c.words.len() != 2 {
                refuse!("pinch takes a selector and a factor, 2 makes things twice as big");
            }
            steps = vec![find(0, &c.words[0]), Step::Reveal(0), Step::Point { slot: 0, at: None }, Step::Pinch(by)];
        }
        "timer" => steps.push(Step::Jump),
        "answer" => steps.push(Step::Reply(c.words.clone())),
        "drag" => {
            let by = c.value("by").map(|text| pair(text, "--by")).transpose()?;
            if by.is_none() && c.words.len() != 2 {
                refuse!("drag needs where to: drag '#a' '#b', or drag '#a' --by 40,0");
            }
            steps = vec![find(0, &c.words[0]), Step::Enabled(0), Step::Reveal(0)];
            if by.is_none() {
                steps.push(find(1, &c.words[1]));
            }
            steps.push(Step::Point { slot: 0, at: None });
            steps.push(Step::OnTop(0));
            steps.push(Step::Down { button: MouseButton::Left, clicks: 1 });
            steps.extend((1..9).map(|i| Step::Toward { by, part: i as f32 / 8.0 }));
            steps.push(Step::Up(MouseButton::Left));
        }
        "focus" => steps = vec![find(0, &all()), Step::Enabled(0), Step::GiveFocus(0)],
        "resize" => {
            let w = to_number(&c.words[0], "the width")?;
            let h = to_number(&c.words[1], "the height")?;
            if w < 1.0 || h < 1.0 || w > 16000.0 || h > 16000.0 {
                refuse!("a window can't be {}x{}", num(w), num(h));
            }
            steps.push(Step::Size { w: Some(w), h: Some(h), scale: None });
        }
        "scale" => {
            let scale = to_number(&c.words[0], "the scale")?;
            if !(0.5..=4.0).contains(&scale) {
                refuse!("scale goes from 0.5 to 4");
            }
            steps.push(Step::Size { w: None, h: None, scale: Some(scale) });
        }
        "theme" => steps.push(Step::Feed(Event::Dark(match c.words[0].as_str() {
            "dark" => true,
            "light" => false,
            _ => refuse!("theme is dark or light"),
        }))),
        "step" => {
            let ms = to_number(&c.words[0], "the time")?;
            if !(0.0..=60000.0).contains(&ms) {
                refuse!("step goes from 0 to 60000 ms");
            }
            steps.push(Step::Time(ms / 1000.0));
        }
        "idle" => steps.push(Step::Settle(c.number("max", PATIENCE * 1000.0)? / 1000.0)),
        "wait" => {
            let (words, gone) = match &c.words[..] {
                [words @ .., last] if last == "gone" && !words.is_empty() => (words, true),
                words => (words, false),
            };
            steps.push(Step::Until { sel: words.join(" "), gone, max: c.number("max", 5000.0)? / 1000.0 });
        }
        verb => refuse!("{verb} isn't an action"),
    }
    Ok(steps)
}

fn push_stroke(steps: &mut Vec<Step>, name: &str) -> Result<(), Refused> {
    let Stroke { key, mods, text } = Stroke::parse(name)?;
    steps.push(Step::Feed(Event::KeyDown { key, mods, repeat: false }));
    if !text.is_empty() {
        steps.push(Step::Feed(Event::Text(text)));
    }
    steps.push(Step::Feed(Event::KeyUp { key, mods }));
    Ok(())
}

/// Text as if an input method committed it line by line, with Enter between.
fn push_typed(steps: &mut Vec<Step>, text: &str) -> Result<(), Refused> {
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            push_stroke(steps, "Enter")?;
        }
        if !line.is_empty() {
            steps.push(Step::Feed(Event::Text(line.to_owned())));
        }
    }
    Ok(())
}

/// The action in the words of `strip`. The host may have taken the file name away already.
pub(crate) fn action_of_strip(c: &Command) -> &[String] {
    match &c.words[..] {
        [file, action @ ..] if !is_action(file) => action,
        action => action,
    }
}

fn plan_strip(c: &Command) -> Result<Vec<Step>, Refused> {
    let every = c.number("every", 50.0)?;
    let count = c.number("count", 8.0)?;
    if every < 1.0 || !(1.0..=60.0).contains(&count) {
        refuse!("strip takes --every 1 or more ms and --count 1 to 60");
    }
    let mut steps = Vec::new();
    let words = action_of_strip(c);
    if !words.is_empty() {
        let action = Command::parse(words)?;
        if !is_action(&action.verb) {
            refuse!("after the options of strip comes an action like click '#menu', not {}", action.verb);
        }
        steps = plan_action(&action)?;
    }
    if let Some(sel) = c.value("of") {
        steps.push(Step::Find { slot: 0, sel: sel.to_owned() });
    }
    steps.push(Step::Film { every: every / 1000.0, count: count as usize });
    steps.push(Step::Settle(PATIENCE));
    steps.push(Step::Tell);
    Ok(steps)
}

fn plan_lint(c: &Command, steps: &mut Vec<Step>) -> Result<(), Refused> {
    if let Some(rule) = c.value("rule")
        && !RULES.contains(&rule)
    {
        refuse!("there's no rule {rule}. They are {}", RULES.join(", "));
    }
    steps.push(Step::Settle(PATIENCE));
    steps.push(Step::Still);
    steps.push(if c.has("matrix") { Step::Matrix } else { Step::LintHere });
    Ok(())
}
