//! What an agent reads: the tree as a few short lines, and what changed since it last looked.

use std::collections::{HashMap, HashSet};

use oxblood_core::{Checked, Expanded, IdMap, NEVER, NIL, Rect, Role, Sem, Ui, is_set};

use crate::*;

/// One line of a snapshot.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: u64,
    /// The entry around it, 0 for none
    pub parent: u64,
    pub depth: u32,
    pub role: Role,
    pub name: String,
    pub key: String,
    pub value: String,
    /// With commas between
    pub states: String,
    pub bounds: Rect,
    /// Nothing of it can be seen right now
    pub offscreen: bool,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub entries: Vec<Entry>,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    pub dark: bool,
    pub focus: u64,
    /// Milliseconds until the app wants a frame although nothing happens
    pub wakes: Option<f64>,
    /// Key and text of each question to the system that's open
    pub asks: Vec<(String, String)>,
}

impl Default for Page {
    fn default() -> Self {
        Self { entries: Vec::new(), w: 0.0, h: 0.0, scale: 1.0, dark: true, focus: 0, wakes: None, asks: Vec::new() }
    }
}

/// How much of a page to write.
#[derive(Clone, Copy, Debug)]
pub struct Show {
    /// Only this node and what's in it, 0 for all
    pub root: u64,
    /// How many levels below the root
    pub depth: u32,
    pub rects: bool,
    /// Every item and the whole of long texts
    pub full: bool,
}

impl Default for Show {
    fn default() -> Self {
        Self { root: 0, depth: 99, rects: false, full: false }
    }
}

pub const LONG_TEXT: usize = 80;

/// A number without needless zeros.
pub fn num(x: f32) -> String {
    if x.is_nan() {
        return "unset".into();
    }
    let y = (x * 100.0).round() / 100.0;
    if y == 0.0 {
        return "0".into();
    }
    ((f64::from(y) * 100.0).round() / 100.0).to_string()
}

/// In quotes, on one line, cut after `max` bytes.
pub fn quote(s: &str, max: usize) -> String {
    let end = s.floor_char_boundary(max);
    let mut out = String::with_capacity(end + 2);
    out.push('"');
    for c in s[..end].chars() {
        match c {
            '\\' => out += "\\\\",
            '"' => out += "\\\"",
            '\n' => out += "\\n",
            '\r' => {}
            _ => out.push(c),
        }
    }
    if end < s.len() {
        out.push('…');
    }
    out.push('"');
    out
}

pub fn page_of(ui: &Ui, all: bool) -> Page {
    let sems = ui.semantics();
    let mut page =
        Page { w: ui.size.x, h: ui.size.y, scale: ui.scale, dark: ui.dark, focus: ui.focus, ..Page::default() };
    if ui.wake_at < NEVER {
        page.wakes = Some(((ui.wake_at - ui.now) * 1000.0).round().max(0.0));
    }
    // For each one the entry it belongs to
    let mut entry: Vec<Option<usize>> = Vec::with_capacity(sems.len());
    for s in sems {
        let above = if s.parent == NIL { None } else { entry[s.parent as usize] };
        let key = &node(ui, s.node).style.key;
        let unnamed = s.name.is_empty() && key.is_empty();
        let plain = matches!(s.role, Role::Group | Role::None | Role::Row)
            && unnamed
            && !s.active
            && !s.scrolls
            && s.said == NIL
            && s.parent != NIL;
        let empty = s.role == Role::Text && unnamed;
        if !all && (s.folded || plain || empty) {
            entry.push(above);
            continue;
        }
        entry.push(Some(page.entries.len()));
        let around = above.map(|i| &page.entries[i]);
        page.entries.push(Entry {
            id: s.id,
            parent: around.map_or(0, |e| e.id),
            depth: around.map_or(0, |e| e.depth + 1),
            role: s.role,
            key: key.to_string(),
            value: value_text(ui, &s),
            states: states_text(ui, &s),
            bounds: s.bounds,
            offscreen: s.visible.is_empty(),
            name: s.name,
        });
    }
    page
}

/// `"text"` or `40 [0..100]`
pub(crate) fn value_text(ui: &Ui, s: &Sem) -> String {
    let mut out = String::new();
    if s.said != NIL {
        let meaning = &ui.said[s.said as usize].meaning;
        if is_set(meaning.now) {
            out += &num(meaning.now);
            if !s.value.is_empty() {
                out += &format!(" {}", quote(&s.value, LONG_TEXT));
            }
            if is_set(meaning.min) && is_set(meaning.max) {
                out += &format!(" [{}..{}]", num(meaning.min), num(meaning.max));
            }
            return out;
        }
        if meaning.secret {
            return "(secret)".into();
        }
    }
    if !s.value.is_empty() || matches!(s.role, Role::TextField | Role::TextArea) {
        out = quote(&s.value, LONG_TEXT);
    }
    out
}

/// With commas between.
pub(crate) fn states_text(ui: &Ui, s: &Sem) -> String {
    let k = kept(ui, s.node);
    let mut out: Vec<String> = Vec::new();
    let mut add = |on: bool, what: &str| {
        if on {
            out.push(what.into());
        }
    };
    add(s.disabled, "disabled");
    add(k.cut, "cut off");
    if s.scrolls {
        let (at, max) = (k.scroll, k.scroll_max);
        add(max.y > 0.0, &format!("scroll {} of {}", num(at.y), num(max.y)));
        add(max.x > 0.0, &format!("scroll x {} of {}", num(at.x), num(max.x)));
    }
    if s.said != NIL {
        let meaning = &ui.said[s.said as usize].meaning;
        add(meaning.checked == Checked::On, "checked");
        add(meaning.checked == Checked::Off, "unchecked");
        add(meaning.checked == Checked::Mixed, "mixed");
        add(meaning.expanded == Expanded::Open, "open");
        add(meaning.expanded == Expanded::Closed, "closed");
        add(meaning.selected, "selected");
        add(meaning.required, "required");
        add(meaning.read_only, "read only");
        add(meaning.invalid, "invalid");
        add(meaning.busy, "busy");
        add(meaning.count > 0, &format!("{} of {}", meaning.pos, meaning.count));
    }
    out.join(", ")
}

/// `#save`, or `#"Soft mirror"`, so that it can be used as a selector.
pub fn key_text(key: &str) -> String {
    if key.contains([' ', '>', '"', '/', '#', '\'']) {
        return format!("#\"{}\"", key.replace('\\', "\\\\").replace('"', "\\\""));
    }
    format!("#{key}")
}

/// `button "Save" #save`
pub(crate) fn title_text(role: Role, name: &str, key: &str) -> String {
    let mut out = role.name().to_string();
    if !name.is_empty() {
        out += &format!(" {}", quote(name, LONG_TEXT));
    }
    if !key.is_empty() {
        out += &format!(" {}", key_text(key));
    }
    out
}

pub fn rect_text(r: Rect) -> String {
    format!("{}x{} at {},{}", num(r.w), num(r.h), num(r.x), num(r.y))
}

impl Entry {
    /// `button "Save" #save`
    pub fn title(&self) -> String {
        title_text(self.role, &self.name, &self.key)
    }

    /// `ek3f button "Save" #save [disabled]`
    pub fn line(&self, refs: &mut Refs) -> String {
        let mut out = format!("{} {}", refs.name(self.id), self.title());
        if !self.value.is_empty() {
            out += &format!(" = {}", self.value);
        }
        if !self.states.is_empty() {
            out += &format!(" [{}]", self.states);
        }
        out
    }

    /// The old parts that aren't the same anymore, empty when all are.
    fn what_changed(&self, new: &Entry) -> String {
        let mut parts = Vec::new();
        if self.role != new.role {
            parts.push(self.role.name().to_string());
        }
        if self.name != new.name {
            parts.push(quote(&self.name, LONG_TEXT));
        }
        if self.value != new.value {
            parts.push(format!("= {}", self.value));
        }
        if self.states != new.states {
            parts.push(format!("[{}]", self.states));
        }
        parts.join(" ")
    }
}

/// Longer runs of entries with the same parent and role are cut to the first few.
const RUN: usize = 20;
const RUN_SHOWN: usize = 12;

/// What happens to an entry of a run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Run {
    Shown,
    /// The first one that's left out, and how many are
    Cut(usize),
    LeftOut,
}

fn indent(out: &mut String, level: u32) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

impl Page {
    pub fn text(&self, refs: &mut Refs, show: Show) -> String {
        let mut out = self.head(refs);
        let mut base = 0;
        let mut inside = show.root == 0;
        // While in something too deep or left out: its depth
        let mut skip = u32::MAX;
        let runs = self.runs();
        for (i, e) in self.entries.iter().enumerate() {
            if show.root != 0 {
                if e.id == show.root {
                    inside = true;
                    base = e.depth;
                } else if inside && e.depth <= base {
                    break;
                }
            }
            if !inside || (i == 0 && show.root == 0) {
                continue;
            }
            let level = if show.root == 0 { e.depth - 1 } else { e.depth - base };
            if skip < e.depth {
                continue;
            }
            skip = u32::MAX;
            if !show.full && runs[i] != Run::Shown {
                if let Run::Cut(count) = runs[i] {
                    indent(&mut out, level);
                    out += &format!("… {count} more {}, --full shows them\n", e.role.name());
                }
                skip = e.depth;
                continue;
            }
            indent(&mut out, level);
            out += &e.line(refs);
            if e.offscreen {
                out += " (offscreen)";
            }
            if show.rects {
                out += &format!(" {}", rect_text(e.bounds));
            }
            if level >= show.depth {
                let n = self.inside(i);
                if n > 0 {
                    out += &format!(" (+{n} inside)");
                }
                skip = e.depth;
            }
            out.push('\n');
        }
        out
    }

    fn runs(&self) -> Vec<Run> {
        let mut size: HashMap<(u64, Role), usize> = HashMap::new();
        for e in &self.entries {
            *size.entry((e.parent, e.role)).or_default() += 1;
        }
        let mut seen: HashMap<(u64, Role), usize> = HashMap::new();
        self.entries
            .iter()
            .map(|e| {
                let total = size[&(e.parent, e.role)];
                let before = seen.entry((e.parent, e.role)).or_default();
                let n = *before;
                *before += 1;
                if total <= RUN || n < RUN_SHOWN {
                    Run::Shown
                } else if n == RUN_SHOWN {
                    Run::Cut(total - RUN_SHOWN)
                } else {
                    Run::LeftOut
                }
            })
            .collect()
    }

    /// How many entries are inside entry `i`.
    pub fn inside(&self, i: usize) -> usize {
        self.entries[i + 1..].iter().take_while(|e| e.depth > self.entries[i].depth).count()
    }

    pub fn find(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn size_text(&self) -> String {
        let mut out = format!("window {}x{}", num(self.w), num(self.h));
        if self.scale != 1.0 {
            out += &format!(" scale {}", num(self.scale));
        }
        out += if self.dark { " dark" } else { " light" };
        out
    }

    pub fn head(&self, refs: &mut Refs) -> String {
        let mut out = self.size_text();
        if self.focus != 0 {
            out += &format!(" focus={}", refs.name(self.focus));
        }
        out.push('\n');
        if let Some(ms) = self.wakes {
            out += &timer_line(ms);
            out.push('\n');
        }
        for (key, text) in &self.asks {
            out += &format!("asks '{key}': {text}\n");
        }
        out
    }

    /// Gives every entry its ref, and keeps what it looks like for when it's gone.
    pub fn learn(&self, refs: &mut Refs) {
        for e in &self.entries {
            refs.remember(e.id, e.title());
        }
    }

    /// Whether nothing worth telling is different.
    pub fn same_as(&self, b: &Page) -> bool {
        self.entries.len() == b.entries.len()
            && self.focus == b.focus
            && self.dark == b.dark
            && self.w == b.w
            && self.h == b.h
            && self.asks == b.asks
            && self.entries.iter().zip(&b.entries).all(|(a, b)| a.id == b.id && a.what_changed(b).is_empty())
    }
}

fn timer_line(ms: f64) -> String {
    format!("a timer waits, due in {} ms, timer jumps there", num(ms as f32))
}

const DIFF_LINES: usize = 40;

/// What's different in `new`, empty when nothing is. `-` is gone, `+` is new, `~` changed, `*` has its items in
/// another order.
pub fn changes(old: &Page, new: &Page, refs: &mut Refs) -> String {
    let mut lines = Vec::new();
    let places = |page: &Page| -> IdMap<usize> { page.entries.iter().enumerate().map(|(i, e)| (e.id, i)).collect() };
    let before = places(old);
    let after = places(new);

    if old.w != new.w || old.h != new.h || old.scale != new.scale || old.dark != new.dark {
        lines.push(new.size_text());
    }
    if let (None, Some(ms)) = (old.wakes, new.wakes) {
        lines.push(timer_line(ms));
    }
    for ask in new.asks.iter().filter(|ask| !old.asks.contains(ask)) {
        lines.push(format!("asks '{}': {}", ask.0, ask.1));
    }
    for (i, e) in old.entries.iter().enumerate() {
        if after.contains_key(&e.id) || (e.parent != 0 && !after.contains_key(&e.parent)) {
            continue;
        }
        let mut line = format!("- {}", e.line(refs));
        let n = old.inside(i);
        if n > 0 {
            line += &format!(" (+{n} inside)");
        }
        lines.push(line);
    }
    let mut added_depth = 0;
    for e in &new.entries {
        if let Some(was) = before.get(&e.id) {
            let change = old.entries[*was].what_changed(e);
            if !change.is_empty() {
                lines.push(format!("~ {} (was {change})", e.line(refs)));
            }
            continue;
        }
        let mut line = "+ ".to_owned();
        if e.parent == 0 || before.contains_key(&e.parent) {
            added_depth = e.depth;
            line += &e.line(refs);
            if e.depth > 1
                && let Some(p) = after.get(&e.parent)
            {
                line += &format!(" in {} {}", refs.name(e.parent), new.entries[*p].title());
            }
        } else {
            indent(&mut line, e.depth - added_depth);
            line += &e.line(refs);
        }
        lines.push(line);
    }
    add_reordered(old, new, &before, &after, refs, &mut lines);
    if old.focus != new.focus {
        lines.push(if new.focus == 0 {
            "focus on nothing".into()
        } else {
            let name = refs.name(new.focus);
            match new.find(new.focus) {
                Some(e) => format!("focus {name} {}", e.title()),
                None => format!("focus {name} {}, which isn't there", refs.last_seen(new.focus)),
            }
        });
    }
    let mut out = String::new();
    for line in lines.iter().take(DIFF_LINES) {
        out += line;
        out.push('\n');
    }
    if lines.len() > DIFF_LINES {
        out += &format!("… {} more changes, snap shows all\n", lines.len() - DIFF_LINES);
    }
    out
}

fn add_reordered(
    old: &Page,
    new: &Page,
    before: &IdMap<usize>,
    after: &IdMap<usize>,
    refs: &mut Refs,
    lines: &mut Vec<String>,
) {
    // The last place in the old page of each parent's items, to see one that went back
    let mut last: IdMap<usize> = IdMap::default();
    let mut told = HashSet::new();
    for e in &new.entries {
        let Some(&place) = before.get(&e.id) else { continue };
        if old.entries[place].parent != e.parent || told.contains(&e.parent) {
            continue;
        }
        if last.insert(e.parent, place).is_some_and(|prev| prev > place) {
            told.insert(e.parent);
            let mut line = format!("* {}", refs.name(e.parent));
            if let Some(p) = after.get(&e.parent) {
                line += &format!(" {}", new.entries[*p].title());
            }
            line += " order now";
            let mut items = new.entries.iter().filter(|x| x.parent == e.parent);
            for x in items.by_ref().take(12) {
                line += &format!(" {}", refs.name(x.id));
            }
            if items.next().is_some() {
                line += " …";
            }
            lines.push(line);
        }
    }
}

#[cfg(test)]
mod tests;
