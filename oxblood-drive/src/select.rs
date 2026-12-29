//! Finding nodes: `#save`, `ek3f`, `button "Save"`, `text /\d+ left/`, `#account button`, `button nth=2`.

use oxblood_core::{NIL, ROLES, Role, Sem, Ui};

use crate::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum How {
    #[default]
    Any,
    Exact,
    Pattern,
    PatternAnyCase,
}

/// One part of a selector. Every part after the first has to be inside a match of the one before.
#[derive(Clone, Debug, Default)]
struct Part {
    key: String,
    /// Like `ek3f`
    by_ref: String,
    /// Neither a role nor a ref: a key, or else a name, for who forgets the quotes
    word: String,
    role: Option<Role>,
    how: How,
    name: String,
}

#[derive(Clone, Debug)]
pub struct Selector {
    parts: Vec<Part>,
    /// Which of those that fit, from 1
    nth: Option<usize>,
    /// As it was written. When the parts fit nothing it's tried as a name, which is what `click 'Buy bread'` means.
    whole: String,
}

/// What agents call roles elsewhere.
const ROLE_ALIASES: [(&str, Role); 8] = [
    ("textbox", Role::TextField),
    ("input", Role::TextField),
    ("img", Role::Image),
    ("combobox", Role::Combo),
    ("select", Role::Combo),
    ("progressbar", Role::Progress),
    ("spinbutton", Role::Slider),
    ("label", Role::Text),
];

pub fn role_named(word: &str) -> Option<Role> {
    let want = word.to_ascii_lowercase();
    if let Some((_, role)) = ROLE_ALIASES.iter().find(|(alias, _)| *alias == want) {
        return Some(*role);
    }
    ROLES.into_iter().find(|role| role.name() == want)
}

/// Up to the character `end` that isn't behind a backslash.
fn quoted_end(s: &str, from: usize, end: u8) -> Result<usize, Refused> {
    let bytes = s.as_bytes();
    let mut at = from;
    while at < bytes.len() && bytes[at] != end {
        at += if bytes[at] == b'\\' { 2 } else { 1 };
    }
    if at >= bytes.len() {
        refuse!("selector {s}: the {} isn't closed", if end == b'/' { "/" } else { "\"" });
    }
    Ok(at)
}

fn unescaped(text: &str) -> String {
    text.replace("\\\"", "\"").replace("\\\\", "\\")
}

impl Selector {
    pub fn parse(s: &str, refs: &Refs) -> Result<Selector, Refused> {
        let bytes = s.as_bytes();
        let mut parts: Vec<Part> = Vec::new();
        let mut nth = None;
        let mut at = 0;
        // A name right after a role belongs to it
        let mut role_open = false;
        while at < s.len() {
            let c = bytes[at];
            if c == b' ' || c == b'>' {
                at += 1;
                continue;
            }
            // button#save is one node
            let joined = role_open && at > 0 && bytes[at - 1] != b' ';
            if matches!(c, b'"' | b'\'' | b'/') {
                let end = quoted_end(s, at + 1, c)?;
                let text = &s[at + 1..end];
                at = end + 1;
                let (how, name) = if c == b'/' {
                    if let Some(fault) = pattern_fault(text) {
                        refuse!("selector {s}: {fault}");
                    }
                    if bytes.get(at) == Some(&b'i') {
                        at += 1;
                        (How::PatternAnyCase, text.to_owned())
                    } else {
                        (How::Pattern, text.to_owned())
                    }
                } else {
                    (How::Exact, unescaped(text))
                };
                match parts.last_mut().filter(|_| role_open) {
                    Some(last) => (last.how, last.name) = (how, name),
                    None => parts.push(Part { how, name, ..Part::default() }),
                }
                role_open = false;
                continue;
            }
            if c == b'#' {
                let key = if bytes.get(at + 1) == Some(&b'"') {
                    let end = quoted_end(s, at + 2, b'"')?;
                    let key = unescaped(&s[at + 2..end]);
                    at = end + 1;
                    key
                } else {
                    let end = word_end(bytes, at);
                    let key = s[at + 1..end].to_owned();
                    at = end;
                    if key.is_empty() {
                        refuse!("selector {s}: a key is missing after #");
                    }
                    key
                };
                match parts.last_mut().filter(|_| joined) {
                    Some(last) => last.key = key,
                    None => parts.push(Part { key, ..Part::default() }),
                }
                role_open = false;
                continue;
            }
            let end = word_end(bytes, at);
            let word = &s[at..end];
            at = end;
            if let Some(number) = word.strip_prefix("nth=") {
                nth = number.parse().ok().filter(|n| *n > 0);
                if nth.is_none() {
                    refuse!("selector {s}: nth counts from 1, like nth=2");
                }
                continue;
            }
            let role = if refs.id(word).is_some() { None } else { role_named(word) };
            role_open = role.is_some();
            parts.push(if role_open {
                Part { role, ..Part::default() }
            } else if refs.id(word).is_some() {
                Part { by_ref: word.to_owned(), ..Part::default() }
            } else {
                Part { word: word.to_owned(), ..Part::default() }
            });
        }
        if parts.is_empty() {
            refuse!("the selector is empty. In a shell quote it: '#save'");
        }
        Ok(Selector { parts, nth, whole: s.trim().to_owned() })
    }

    /// Indices of all that fit, in the order of the tree.
    pub fn all(&self, ui: &Ui, sems: &[Sem], refs: &Refs) -> Vec<usize> {
        let mut best: Vec<usize> = (0..sems.len()).filter(|i| self.fits(ui, sems, *i, refs)).collect();
        if best.is_empty() {
            best = (0..sems.len()).filter(|i| sems[*i].name == self.whole).collect();
        }
        // The text in a button isn't meant when the button fits as well
        prefer(&mut best, |i| !sems[i].folded);
        // Nor is the title above a field, or the box around both
        prefer(&mut best, |i| !matches!(sems[i].role, Role::Text | Role::None));
        match self.nth {
            Some(nth) => best.get(nth - 1).copied().into_iter().collect(),
            None => best,
        }
    }

    fn fits(&self, ui: &Ui, sems: &[Sem], i: usize, refs: &Refs) -> bool {
        let Some((last, mut around)) = self.parts.split_last() else { return false };
        if !last.fits(ui, &sems[i], refs) {
            return false;
        }
        // Each part before has to fit something further out
        let mut up = sems[i].parent;
        while let Some((part, further)) = around.split_last()
            && up != NIL
        {
            let sem = &sems[up as usize];
            if part.fits(ui, sem, refs) {
                around = further;
            }
            up = sem.parent;
        }
        around.is_empty()
    }
}

fn word_end(bytes: &[u8], at: usize) -> usize {
    let rest = &bytes[at + 1..];
    let len = rest.iter().position(|c| matches!(c, b' ' | b'>' | b'"' | b'/' | b'#')).unwrap_or(rest.len());
    at + 1 + len
}

/// Leaves out what isn't `better`, unless nothing is.
fn prefer(found: &mut Vec<usize>, better: impl Fn(usize) -> bool) {
    if found.iter().any(|i| better(*i)) {
        found.retain(|i| better(*i));
    }
}

impl Part {
    fn fits(&self, ui: &Ui, s: &Sem, refs: &Refs) -> bool {
        if !self.by_ref.is_empty() {
            return refs.id(&self.by_ref) == Some(s.id);
        }
        let key = node(ui, s.node).style.key.as_str();
        if !self.word.is_empty() {
            return key == self.word || s.name == self.word;
        }
        if (!self.key.is_empty() && key != self.key) || self.role.is_some_and(|role| role != s.role) {
            return false;
        }
        match self.how {
            How::Any => true,
            How::Exact => s.name == self.name,
            How::Pattern => pattern_fits(&self.name, &s.name, false),
            How::PatternAnyCase => pattern_fits(&self.name, &s.name, true),
        }
    }
}

pub(crate) fn title_of(ui: &Ui, s: &Sem) -> String {
    title_text(s.role, &s.name, &node(ui, s.node).style.key)
}

/// A node in one line, as errors and lists write it.
pub fn describe_sem(ui: &Ui, s: &Sem, refs: &mut Refs) -> String {
    format!("{} {}", refs.name(s.id), title_of(ui, s))
}

/// The one node that `text` selects.
pub fn pick(ui: &Ui, sems: &[Sem], refs: &mut Refs, text: &str) -> Result<usize, Refused> {
    let sel = Selector::parse(text, refs)?;
    let found = sel.all(ui, sems, refs);
    if let [only] = found[..] {
        return Ok(only);
    }
    if found.is_empty() {
        return Err(Refused::new(nothing_fits(ui, sems, refs, &sel, text)));
    }
    let mut why = format!("{} nodes match {text}. Use a ref or a key, or add nth=1:", found.len());
    for s in found.iter().take(6).map(|i| &sems[*i]) {
        why += &format!("\n  {}", describe_sem(ui, s, refs));
        // What tells it from the others is what's around it
        if s.parent != NIL && s.depth > 1 {
            why += &format!(" in {}", describe_sem(ui, &sems[s.parent as usize], refs));
        }
    }
    if found.len() > 6 {
        why += "\n  …";
    }
    Err(Refused { why })
}

fn nothing_fits(ui: &Ui, sems: &[Sem], refs: &mut Refs, sel: &Selector, text: &str) -> String {
    let last = &sel.parts[sel.parts.len() - 1];
    let mut out = format!("nothing matches {text}.");
    let mut want = [&last.key, &last.word, &last.name].into_iter().find(|t| !t.is_empty()).cloned().unwrap_or_default();
    if let Some(id) = refs.id(&last.by_ref) {
        let name = &last.by_ref;
        let was = refs.last_seen(id);
        out = if sems.iter().any(|s| s.id == id) {
            format!("{name} isn't inside the rest of {text}.")
        } else if was.is_empty() {
            format!("{name} is gone.")
        } else {
            format!("{name} is gone. It was {was}.")
        };
        want = was.replace('"', " ");
    }
    let mut near: Vec<(usize, &Sem)> = Vec::new();
    if !want.is_empty() {
        for s in sems.iter().filter(|s| !s.folded) {
            let far = distance(&want, &node(ui, s.node).style.key).min(distance(&want, &s.name));
            if far <= 3 {
                near.push((far, s));
            }
        }
        near.sort_by_key(|(far, _)| *far);
    }
    if near.is_empty() {
        out += " snap shows what's there.";
    } else {
        out += " Near:";
        for (_, s) in near.iter().take(4) {
            out += &format!("\n  {}", describe_sem(ui, s, refs));
        }
    }
    out
}

/// 0 when one contains the other or they differ only in case, otherwise how many letters differ, 9 for unlike.
fn distance(a: &str, b: &str) -> usize {
    if a.is_empty() || b.is_empty() {
        return 9;
    }
    let x = a.to_ascii_lowercase();
    let y = b.to_ascii_lowercase();
    if x.contains(&y) || y.contains(&x) {
        return 0;
    }
    let limit = 3.min(x.len().max(y.len()) / 2);
    // Long texts with very different lengths needn't be compared
    if x.len().abs_diff(y.len()) > limit {
        return 9;
    }
    let far = damerau_levenshtein(&x, &y);
    if far <= limit { far } else { 9 }
}

#[cfg(test)]
mod tests;
