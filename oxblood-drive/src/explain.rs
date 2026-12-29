//! One node in detail: what it looks like, what moves, and how its size and place came about.

use oxblood_core::{Align, Color, Flow, Justify, Len, NIL, Place, Sem, Style, UNSET, Ui, is_set};

use crate::*;

fn len_text(l: Len) -> String {
    match l {
        Len::Fit => ".Fit".into(),
        Len::Fill => ".Fill".into(),
        Len::Share(x) => format!(".Share({})", num(x)),
        Len::Px(x) => format!(".Px({})", num(x)),
        Len::Part(x) => format!(".Part({})", num(x)),
    }
}

fn align_text(a: Align) -> &'static str {
    match a {
        Align::Start => ".Start",
        Align::Center => ".Center",
        Align::End => ".End",
        Align::Stretch => ".Stretch",
        Align::Baseline => ".Baseline",
    }
}

fn justify_text(j: Justify) -> &'static str {
    match j {
        Justify::Start => ".Start",
        Justify::Center => ".Center",
        Justify::End => ".End",
        Justify::Between => ".Between",
        Justify::Around => ".Around",
        Justify::Evenly => ".Evenly",
    }
}

fn flow_text(f: Flow) -> &'static str {
    match f {
        Flow::Column | Flow::Default => "col",
        Flow::Row => "row",
        Flow::Stack => "stack",
        Flow::Grid => "grid",
    }
}

fn place_text(p: Place) -> &'static str {
    match p {
        Place::Inline => ".Inline",
        Place::Absolute => ".Absolute",
        Place::Below => ".Below",
        Place::Above => ".Above",
        Place::LeftOf => ".LeftOf",
        Place::RightOf => ".RightOf",
        Place::Center => ".Center",
        Place::Window => ".Window",
    }
}

fn byte_of(x: f32) -> u32 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u32
}

/// As it's written in code.
pub fn color_text(c: Color) -> String {
    if !c.is_set() {
        return "unset".into();
    }
    if c.a <= 0.0 {
        return "clear".into();
    }
    let mut out = format!("rgb(0x{:06x})", byte_of(c.r) << 16 | byte_of(c.g) << 8 | byte_of(c.b));
    if c.a < 1.0 {
        out += &format!(".alpha({})", num(c.a));
    }
    out
}

fn add_number(out: &mut String, name: &str, x: f32, usual: f32) {
    if is_set(x) && x != usual {
        *out += &format!(", {name}: {}", num(x));
    }
}

fn add_color(out: &mut String, name: &str, c: Color) {
    if c.is_set() && c.a > 0.0 {
        *out += &format!(", {name}: {}", color_text(c));
    }
}

fn add_flag(out: &mut String, name: &str, on: bool) {
    if on {
        *out += &format!(", {name}: true");
    }
}

/// The style without what's as usual, the way it's written in code.
pub fn style_text(s: &Style) -> String {
    let mut out = format!("{} w: {}, h: {}", flow_text(s.flow), len_text(s.w), len_text(s.h));
    add_number(&mut out, "min_w", s.min_w, UNSET);
    add_number(&mut out, "max_w", s.max_w, UNSET);
    add_number(&mut out, "min_h", s.min_h, UNSET);
    add_number(&mut out, "max_h", s.max_h, UNSET);
    add_number(&mut out, "gap", s.gap, 0.0);
    let p = s.padding();
    if p.l == p.r && p.t == p.b && p.l == p.t {
        add_number(&mut out, "pad", p.l, 0.0);
    } else {
        add_number(&mut out, "pad_l", p.l, 0.0);
        add_number(&mut out, "pad_t", p.t, 0.0);
        add_number(&mut out, "pad_r", p.r, 0.0);
        add_number(&mut out, "pad_b", p.b, 0.0);
    }
    if s.align != Align::Stretch {
        out += &format!(", align: {}", align_text(s.align));
    }
    if s.justify != Justify::Start {
        out += &format!(", justify: {}", justify_text(s.justify));
    }
    if let Some(a) = s.self_align {
        out += &format!(", self_align: {}", align_text(a));
    }
    if s.cols > 0 {
        out += &format!(", cols: {}", s.cols);
    }
    if !s.columns.is_empty() {
        let columns: Vec<String> = s.columns.iter().map(|len| len_text(*len)).collect();
        out += &format!(", columns: [{}]", columns.join(", "));
    }
    if s.span != 1 {
        out += &format!(", span: {}", s.span);
    }
    if s.row_span != 1 {
        out += &format!(", row_span: {}", s.row_span);
    }
    add_number(&mut out, "col_min", s.col_min, UNSET);
    add_flag(&mut out, "wrap", s.wrap);
    add_flag(&mut out, "scroll_x", s.scroll_x);
    add_flag(&mut out, "scroll_y", s.scroll_y);
    add_flag(&mut out, "clip", s.clip);
    if s.place != Place::Inline {
        out += &format!(", place: {}", place_text(s.place));
    }
    add_number(&mut out, "z", s.z as f32, 0.0);
    if s.image.n != 0 {
        out += &format!(", image: {}", s.image.n);
    }
    if s.outline.n != 0 {
        out += &format!(", outline: {}", s.outline.n);
    }
    add_color(&mut out, "bg", s.bg);
    add_color(&mut out, "fg", s.fg);
    add_number(&mut out, "border", s.border, 0.0);
    add_color(&mut out, "border_color", s.border_color);
    add_number(&mut out, "radius", s.radius, 0.0);
    add_number(&mut out, "opacity", s.opacity, 1.0);
    add_number(&mut out, "scale", s.scale, 1.0);
    add_number(&mut out, "size", s.size, UNSET);
    if s.lines > 0 {
        out += &format!(", lines: {}", s.lines);
    }
    add_flag(&mut out, "nowrap", s.nowrap);
    add_flag(&mut out, "pressable", s.pressable);
    add_flag(&mut out, "focusable", s.focusable);
    add_flag(&mut out, "disabled", s.disabled);
    add_flag(&mut out, "ghost", s.ghost);
    add_flag(&mut out, "modal", s.modal);
    out
}

#[rustfmt::skip]
const CHANNEL_NAMES: [&str; 32] = [
    "x", "y", "w", "h", "move x", "move y", "scale", "rotate", "opacity", "blur",
    "bg red", "bg green", "bg blue", "bg alpha", "fg red", "fg green", "fg blue", "fg alpha",
    "border red", "border green", "border blue", "border alpha", "border", "radius",
    "shadow red", "shadow green", "shadow blue", "shadow alpha", "shadow x", "shadow y", "shadow blur", "shadow spread",
];

pub fn get_text(ui: &Ui, sems: &[Sem], i: usize, refs: &mut Refs) -> String {
    let s = &sems[i];
    let style = &node(ui, s.node).style;
    let k = kept(ui, s.node);
    let mut out = format!("{}\n", describe_sem(ui, s, refs));
    let mut states = states_text(ui, s);
    if s.focused {
        states += if states.is_empty() { "focused" } else { ", focused" };
    }
    let value = value_text(ui, s);
    if !value.is_empty() {
        out += &format!("value: {value}\n");
    }
    if !states.is_empty() {
        out += &format!("states: {states}\n");
    }
    out += &format!("place: {} in the window", rect_text(s.bounds));
    if k.moving && k.laid != s.bounds {
        out += &format!(" on its way to {}", rect_text(k.laid));
    }
    if s.visible.is_empty() {
        out += ", offscreen";
    } else if s.visible != s.bounds {
        out += &format!(", visible {}", rect_text(s.visible));
    }
    out.push('\n');
    if s.parent != NIL {
        out += &format!("inside: {}\n", describe_sem(ui, &sems[s.parent as usize], refs));
    }
    out += &format!("style: {}\n", style_text(style));
    let mut does = Vec::new();
    if style.pressable {
        does.push("press");
    }
    if s.focusable {
        does.push("focus");
    }
    if s.scrolls {
        does.push("scroll");
    }
    if !does.is_empty() {
        out += &format!("reacts to: {}\n", does.join(", "));
    }
    if k.moving {
        for ((name, now), to) in CHANNEL_NAMES.iter().zip(k.channels.now).zip(k.channels.to) {
            if now != to {
                out += &format!("moving: {name} {} → {}\n", num(now), num(to));
            }
        }
    }
    if s.said != NIL {
        let by = ui.said[s.said as usize].meaning.described_by;
        for s in sems.iter().filter(|s| by != 0 && s.id == by) {
            out += &format!("described by: {}\n", quote(&s.name, 400));
        }
    }
    out
}

/// One axis of a node and what's around it, so width and height are explained by the same words.
struct Axis {
    len: Len,
    size: f32,
    content: f32,
    pad: f32,
    least: f32,
    most: f32,
    /// Inside the parent's padding
    room: f32,
    /// The parent lays out along this axis
    along: bool,
}

fn axis_of(ui: &Ui, n: u32, across: bool) -> Axis {
    let me = node(ui, n);
    let p = me.style.padding();
    let border = me.style.border * 2.0;
    let mut room = 0.0;
    let mut along = false;
    if me.parent != NIL {
        let parent = node(ui, me.parent);
        let q = parent.style.padding();
        room = if across { parent.rect.w - q.width() } else { parent.rect.h - q.height() };
        room -= parent.style.border * 2.0;
        along = parent.style.flow == if across { Flow::Row } else { Flow::Column };
    }
    if across {
        Axis {
            len: me.style.w,
            size: me.rect.w,
            content: me.content.x,
            pad: p.width() + border,
            least: me.style.min_w,
            most: me.style.max_w,
            room,
            along,
        }
    } else {
        Axis {
            len: me.style.h,
            size: me.rect.h,
            content: me.content.y,
            pad: p.height() + border,
            least: me.style.min_h,
            most: me.style.max_h,
            room,
            along,
        }
    }
}

pub(crate) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

/// The indices of what's right inside node `n`.
pub(crate) fn children(ui: &Ui, n: u32) -> impl Iterator<Item = u32> {
    let mut at = node(ui, n).first;
    std::iter::from_fn(move || {
        let child = at;
        if child == NIL {
            return None;
        }
        at = node(ui, child).next;
        Some(child)
    })
}

/// What the other children of a node's parent take along the axis, with the gaps, and how many there are.
fn taken(ui: &Ui, n: u32, across: bool) -> (f32, usize) {
    let parent = node(ui, n).parent;
    let mut sum = 0.0;
    let mut count = 0;
    for at in children(ui, parent) {
        let child = node(ui, at);
        if at != n && child.style.place == Place::Inline {
            sum += if across { child.rect.w } else { child.rect.h };
            count += 1;
        }
    }
    (sum + node(ui, parent).style.gap * count as f32, count)
}

fn align_of(ui: &Ui, n: u32) -> Align {
    let me = node(ui, n);
    me.style.self_align.unwrap_or(node(ui, me.parent).style.align)
}

/// The size of a node in a parent along one axis. `parent` is what that one is called.
fn why_axis(ui: &Ui, n: u32, across: bool, parent: &str) -> String {
    let a = axis_of(ui, n, across);
    let (name, min_name, max_name) = if across { ("w", "min_w", "max_w") } else { ("h", "min_h", "max_h") };
    let size = num(a.size);
    let room = num(a.room);
    let mut out = format!("{name} {size}: {}", len_text(a.len));
    let at_least = is_set(a.least) && near(a.size, a.least);
    let at_most = is_set(a.most) && near(a.size, a.most);
    let held = at_least || at_most;
    match a.len {
        Len::Px(want) => {
            if !near(want, a.size) && !held {
                out += &format!(", but it only got {size}, so {parent} is too small for its children");
            }
        }
        Len::Part(_) => out += &format!(" of {room} inside {parent}"),
        Len::Fill | Len::Share(_) if a.along => {
            out += &format!(", what's left of {room} in {parent}");
            let (others, count) = taken(ui, n, across);
            if count > 0 {
                out += &format!(" after {} for its {count} others and the gaps", num(others));
            }
        }
        Len::Fill | Len::Share(_) => out += &format!(", all of {room} inside {parent}"),
        Len::Fit => {
            let me = node(ui, n);
            let what = if me.text_from < me.text_to { "the text" } else { "what's inside" };
            let needs = a.content + a.pad;
            if near(needs, a.size) {
                out += &format!(", {what} is {}", num(a.content));
                if a.pad > 0.0 {
                    out += &format!(" plus {} padding and border", num(a.pad));
                }
            } else if !a.along && align_of(ui, n) == Align::Stretch && near(a.size, a.room) {
                out += &format!(
                    ", stretched to all of {room} by align: .Stretch of {parent}. {what} needs {}",
                    num(needs)
                );
            } else if !held {
                out += &format!(", {what} needs {}", num(needs));
                if a.size < needs {
                    out += &format!(" but there wasn't more room in {parent}");
                }
            }
        }
    }
    if at_least {
        out += &format!(", held at {min_name}: {}", num(a.least));
    }
    if at_most {
        out += &format!(", held at {max_name}: {}", num(a.most));
    }
    out.push('\n');
    out
}

/// The nearest thing with a meaning around node `n`, itself included, in words.
pub fn whereabouts(ui: &Ui, sems: &[Sem], n: u32, refs: &mut Refs) -> String {
    let mut at = n;
    while at != NIL {
        if let Some(s) = sems.iter().find(|s| s.node == at) {
            // A snapshot doesn't show it, only what it belongs to
            if s.folded && s.parent != NIL {
                let around = whereabouts(ui, sems, sems[s.parent as usize].node, refs);
                return if around.starts_with("the text in ") { around } else { format!("the text in {around}") };
            }
            let what = describe_sem(ui, s, refs);
            return if at == n { what } else { format!("a {} in {what}", flow_text(node(ui, n).style.flow)) };
        }
        at = node(ui, at).parent;
    }
    "the window".into()
}

pub fn why_text(ui: &Ui, sems: &[Sem], i: usize, refs: &mut Refs) -> String {
    let n = sems[i].node;
    let me = node(ui, n);
    let mut out = format!("{}\n", describe_sem(ui, &sems[i], refs));
    if me.parent == NIL {
        out += &format!("it's the window: {}x{}, resize changes it\n", num(ui.size.x), num(ui.size.y));
        return out;
    }
    let around = whereabouts(ui, sems, me.parent, refs);
    out += &why_axis(ui, n, true, &around);
    out += &why_axis(ui, n, false, &around);
    out += &format!("at {},{} from the top left of {around}: ", num(me.rect.x), num(me.rect.y));
    if me.style.place != Place::Inline {
        out += &format!("place: {}, out of the flow\n", place_text(me.style.place));
        return out;
    }
    let mut nth = 0;
    let mut count = 0;
    for at in children(ui, me.parent).filter(|at| node(ui, *at).style.place == Place::Inline) {
        count += 1;
        if at == n {
            nth = count;
        }
    }
    let parent = &node(ui, me.parent).style;
    let q = parent.padding();
    out += &format!("child {nth} of {count} in a {}", flow_text(parent.flow));
    out += &format!(
        " with justify: {}, align: {}, gap: {}",
        justify_text(parent.justify),
        align_text(align_of(ui, n)),
        num(parent.gap)
    );
    out += &format!(", padding {} left and {} top\n", num(q.l), num(q.t));
    out
}

#[cfg(test)]
mod tests {
    use oxblood_core::style;

    use super::*;

    #[test]
    fn a_grid_says_its_columns_and_what_a_cell_covers() {
        let grid = style().flow(Flow::Grid).columns(vec![Len::Px(80.0), Len::Fill]).span(2).row_span(3);
        let text = style_text(&grid);
        assert!(text.contains(", columns: [") && text.contains(", span: 2, row_span: 3"));
        assert!(!style_text(&Style::DEFAULT).contains("span"));
    }
}
