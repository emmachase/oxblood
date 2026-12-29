//! Finds what's wrong with a window without looking at it. Works on a tree that stands still.

use std::collections::{HashMap, HashSet};

use oxblood_core::{
    BLACK, Color, Edges, Flow, GradientKind, NIL, NO_COLOR, NameFrom, Place, Rect, Role, Sem, Style, UNSET, Ui, WHITE,
    Weight, contrast, id_nth, or_else, vec2,
};

use crate::*;

#[derive(Clone, Debug)]
pub struct Finding {
    /// One of [`RULES`], or [`UNJUDGED`]
    pub rule: &'static str,
    /// The node, 0 when it's about none
    pub id: u64,
    /// Ref, role, name and key
    pub who: String,
    /// What's wrong, with numbers
    pub what: String,
    pub fix: String,
}

impl Finding {
    /// The same thing about the same node, numbers aside.
    pub fn is_like(&self, b: &Finding) -> bool {
        self.rule == b.rule && self.id == b.id && self.who == b.who && words_of(&self.what).eq(words_of(&b.what))
    }
}

/// Without numbers.
fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(' ').filter(|word| !word.starts_with(|c: char| c.is_ascii_digit() || c == '-'))
}

/// Not a fault: a text whose contrast can't be known, as a picture or something painted by hand is behind it.
pub const UNJUDGED: &str = "unjudged";

/// More than this isn't read anyway, and the first ones often cause the others.
const MOST_FINDINGS: usize = 20;

pub const RULES: [&str; 16] = [
    "overflow",
    "text-clipped",
    "no-font",
    "overlap",
    "contrast",
    "target-size",
    "no-name",
    "no-alt",
    "no-role",
    "duplicate-key",
    "unkeyed-list",
    "unreachable",
    "list-height",
    "list-copy",
    "impure-view",
    "restless",
];

/// What the rules share.
struct Lint<'a> {
    ui: &'a Ui,
    sems: &'a [Sem],
    refs: &'a mut Refs,
    /// For each node what it's stacked on: nodes with different layers may cover each other
    layer: Vec<u32>,
    /// For each node whether some of what's in it may lie on the rest
    piled: Vec<bool>,
    /// For each node its place in [`Ui::order`], more is further up
    height: Vec<usize>,
    found: Vec<Finding>,
}

pub fn lint(ui: &Ui, refs: &mut Refs) -> Vec<Finding> {
    let count = ui.nodes.len();
    let mut layer: Vec<u32> = Vec::with_capacity(count);
    let mut piled = vec![false; count];
    for (n, me) in ui.nodes.iter().enumerate() {
        let p = me.parent;
        let own =
            p == NIL || me.style.place != Place::Inline || node(ui, p).style.flow == Flow::Stack || me.style.z != 0;
        layer.push(if own { n as u32 } else { layer[p as usize] });
        if own && p != NIL {
            piled[p as usize] = true;
        }
    }
    let mut height = vec![0; count];
    for (i, n) in ui.order.iter().enumerate() {
        height[*n as usize] = i;
    }
    let sems = ui.semantics();
    let mut l = Lint { ui, sems: &sems, refs, layer, piled, height, found: Vec::new() };
    for n in all_nodes(ui).filter(|n| !is_gone(ui, *n)) {
        l.overflow(n);
        l.list(n);
        if node(ui, n).text_to > node(ui, n).text_from {
            l.text(n);
            l.font(n);
            l.contrast(n);
        }
    }
    l.overlaps();
    l.active();
    l.keys();
    l.found
}

fn is_gone(ui: &Ui, n: u32) -> bool {
    ui.is_gone(n as usize)
}

/// Follows a link between nodes from `first` until there's none.
fn chain(first: u32, next: impl Fn(u32) -> u32) -> impl Iterator<Item = u32> {
    let some = |at| (at != NIL).then_some(at);
    std::iter::successors(some(first), move |at| some(next(*at)))
}

/// What contains node `n`, from the inside out.
fn around(ui: &Ui, n: u32) -> impl Iterator<Item = u32> {
    chain(node(ui, n).parent, |at| node(ui, at).parent)
}

fn scrolls(ui: &Ui, n: u32) -> bool {
    let style = &node(ui, n).style;
    style.scroll_x || style.scroll_y
}

/// Something in it is painted by hand or a picture.
fn has_picture(ui: &Ui, n: u32) -> bool {
    let me = node(ui, n);
    me.marks_to > me.marks_from || me.style.image.n != 0
}

impl Lint<'_> {
    fn add(&mut self, rule: &'static str, n: u32, what: impl Into<String>, fix: impl Into<String>) {
        let who = self.name(n);
        self.found.push(Finding { rule, id: node(self.ui, n).id, who, what: what.into(), fix: fix.into() });
    }

    fn name(&mut self, n: u32) -> String {
        whereabouts(self.ui, self.sems, n, self.refs)
    }

    fn overflow(&mut self, n: u32) {
        let ui = self.ui;
        let me = node(ui, n);
        let r = me.rect;
        if me.parent == NIL || me.style.place != Place::Inline || r.is_empty() {
            return;
        }
        let parent = node(ui, me.parent);
        if parent.style.clip || scrolls(ui, me.parent) {
            return;
        }
        let size = parent.rect;
        let right = r.right() - size.w;
        let down = r.bottom() - size.h;
        if right > 0.5 || r.x < -0.5 {
            let by = right.max(-r.x);
            let around = self.name(me.parent);
            let fix = if parent.style.flow == Flow::Row && !parent.style.wrap {
                "w(Len::Fill).min_w(0.0) on what may shrink, or wrap(true) on the row"
            } else {
                "w(Len::Fill) or max_w(..) on it, or scroll_x(true) on what's around"
            };
            let what = format!(
                "sticks out {} to the side of {around}, {} wide from {} in {}",
                num(by),
                num(r.w),
                num(r.x),
                num(size.w)
            );
            self.add("overflow", n, what, fix);
        }
        if down > 0.5 || r.y < -0.5 {
            let by = down.max(-r.y);
            let around = self.name(me.parent);
            let what = format!(
                "sticks out {} below {around}, {} high from {} in {}",
                num(by),
                num(r.h),
                num(r.y),
                num(size.h)
            );
            self.add("overflow", n, what, "scroll_y(true) on what's around, or h(Len::Fit) there");
        }
    }

    /// A list nobody gave a height would be as high as all of its rows, and one whose text can be selected needs the app
    /// for copying it.
    fn list(&mut self, n: u32) {
        if let Some(rows) = self.ui.list_without_text(n) {
            self.add(
                "list-copy",
                n,
                format!("has text to select in {rows} rows, but only that of rows in view can be copied"),
                "ui.copy_rows(\"..\", |i| ..) beside it, with the text of row i",
            );
        }
        if let Some(rows) = self.ui.list_without_height(n) {
            self.add(
                "list-height",
                n,
                format!(
                    "has no height in something that scrolls, so it's as high as the window and its {rows} rows scroll by themselves in there"
                ),
                "h(..) in its style, or h(Len::Fill) in something that has a height and doesn't scroll",
            );
        }
    }

    fn text(&mut self, n: u32) {
        let ui = self.ui;
        let me = node(ui, n);
        let k = kept(ui, n);
        if k.cut {
            // With `lines` it ends in an ellipsis, so it's meant
            if me.style.lines > 0 {
                return;
            }
            let has = format!("{}x{}", num(me.rect.w), num(me.rect.h));
            let what = match ui.texts.paras.get(me.para as usize) {
                Some(para) => format!("the text needs {}x{} and has {has}", num(para.w), num(para.h)),
                None => format!("some of the text is cut off, it has {has}"),
            };
            self.add("text-clipped", n, what, "a bigger box, h(Len::Fit), or lines(1) for an ellipsis");
            return;
        }
        let (shown, visible) = (k.shown, k.visible);
        if visible.is_empty() || (near(visible.w, shown.w) && near(visible.h, shown.h)) || self.can_scroll_to(n) {
            return;
        }
        let what =
            format!("only {}x{} of {}x{} can be seen", num(visible.w), num(visible.h), num(shown.w), num(shown.h));
        self.add("text-clipped", n, what, "more room in what clips it, or lines(1) for an ellipsis");
    }

    /// A wrong name looks like the right one with another font, so nobody else would tell.
    fn font(&mut self, n: u32) {
        let ui = self.ui;
        let me = node(ui, n);
        let Some(para) = ui.texts.paras.get(me.para as usize).filter(|para| para.shaped.missing) else { return };
        // Parts of a text can have their own
        let mut names: Vec<String> = Vec::new();
        let spans = &ui.spans[me.spans_from as usize..me.spans_to as usize];
        for font in std::iter::once(&para.spec.font).chain(spans.iter().map(|span| &span.font)) {
            let name = format!("'{font}'");
            if !font.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        let which = if names.len() == 1 { "the font" } else { "one of the fonts" };
        self.add(
            "no-font",
            n,
            format!("nobody has {which} {}, so it's in the system's", names.join(" and ")),
            "one of the names that ox::fonts().add(&file) returns, before the first frame",
        );
    }

    /// What's painted behind node `n`, with every stop of a gradient that's in between, and how opaque `n` is. No colors
    /// when a picture or something painted by hand is behind it.
    fn behind(&self, n: u32) -> (Vec<Color>, f32) {
        let ui = self.ui;
        let mut chain: Vec<u32> = around(ui, n).collect();
        chain.reverse();
        chain.push(n);
        let mut colors = vec![ui.theme.bg];
        let mut opacity = 1.0;
        let mut faded = 1.0;
        let text = ink_of(ui, n);
        for c in chain {
            self.backdrops(c, n, opacity * faded, &mut colors);
            let style = &node(ui, c).style;
            opacity *= style.opacity;
            // What floats isn't cut by what it's declared in. Text that fades out somewhere counts where it's seen best.
            if style.place.floats() {
                faded = 1.0;
            }
            faded *= left_of(ui, c, text).most;
            paint_on(ui, c, Left { least: opacity * faded, most: opacity * faded }, &mut colors);
        }
        (colors, opacity * faded)
    }

    /// Boxes next to `c` that lie under it and so behind the text `n` in it: a stack's first ones, or absolute ones.
    fn backdrops(&self, c: u32, n: u32, opacity: f32, colors: &mut Vec<Color>) {
        let ui = self.ui;
        let parent = node(ui, c).parent;
        // Floats start over from the window, and most parents have nothing of the kind
        if parent == NIL || !self.piled[parent as usize] || node(ui, c).style.place.floats() {
            return;
        }
        let text = kept(ui, n).laid;
        let ink = ink_of(ui, n);
        for b in children(ui, parent) {
            if b == c || self.height[b as usize] >= self.height[c as usize] || node(ui, b).style.place.floats() {
                continue;
            }
            for m in b..ui.nodes.len() as u32 {
                if m != b && (node(ui, m).parent == NIL || node(ui, m).parent < b) {
                    break;
                }
                if is_gone(ui, m) || !covers(kept(ui, m).laid, text) {
                    continue;
                }
                let left = left_in(ui, m, b, ink);
                let seen = opacity * left.most;
                paint_on(ui, m, Left { least: opacity * left.least, most: seen }, colors);
                if has_picture(ui, m) && seen > 0.01 {
                    colors.clear();
                }
            }
        }
    }

    fn contrast(&mut self, n: u32) {
        let ui = self.ui;
        let mut fg = NO_COLOR;
        let mut size = UNSET;
        let mut weight = Weight::Theme;
        let mut unknown = false;
        let mut solid = false;
        for at in std::iter::once(n).chain(around(ui, n)) {
            let style = &node(ui, at).style;
            // Disabled things may be faint, and a text in a picture belongs to it
            if style.disabled || style.role == Role::Image {
                return;
            }
            // Something painted by hand behind it: unknown colors, unless there's a background in front of that
            unknown = unknown || (has_picture(ui, at) && !solid);
            solid = solid || hides(style);
            fg = fg.or_else(style.fg);
            size = or_else(size, style.size);
            if weight == Weight::Theme {
                weight = style.weight;
            }
        }
        fg = fg.or_else(ui.theme.text);
        size = or_else(size, ui.theme.size);
        if ui.text_of(n as usize).trim().is_empty() {
            return;
        }
        let (colors, opacity) = self.behind(n);
        if opacity * fg.a <= 0.01 {
            return;
        }
        if unknown || colors.is_empty() {
            self.add(UNJUDGED, n, "", "");
            return;
        }
        let me = node(ui, n);
        let spans = &ui.spans[me.spans_from as usize..me.spans_to as usize];
        if spans.is_empty() {
            self.told_faint(n, fg, opacity, &colors, size, weight);
            return;
        }
        // Rich text: the first part that's too faint speaks for all
        for span in spans {
            let own = span.fg.or_else(fg);
            let under: Vec<Color> =
                colors.iter().map(|c| if span.bg.is_set() { over(span.bg, *c, opacity) } else { *c }).collect();
            let heavy = if span.weight == Weight::Theme { weight } else { span.weight };
            if self.told_faint(n, own, opacity, &under, or_else(span.size, size), heavy) {
                return;
            }
        }
    }

    fn told_faint(&mut self, n: u32, fg: Color, opacity: f32, colors: &[Color], size: f32, weight: Weight) -> bool {
        let bold = match weight {
            Weight::Bold => true,
            Weight::Exact(w) => w >= 700,
            _ => false,
        };
        let want = if size >= 24.0 || (size >= 18.66 && bold) { 3.0 } else { 4.5 };
        let (has, on) = worst_contrast(fg, opacity, colors);
        if has >= want {
            return false;
        }
        let faded = if opacity < 1.0 { format!(" at opacity {}", num(opacity)) } else { String::new() };
        self.add(
            "contrast",
            n,
            format!("{} of {}: {}{faded} on {}", num(has), num(want), color_text(fg), color_text(on)),
            readable(fg, opacity, colors, want),
        );
        true
    }

    fn overlaps(&mut self) {
        let ui = self.ui;
        // Neighbors in a row, column or grid
        let mut told = HashSet::new();
        for n in all_nodes(ui) {
            if node(ui, n).parent == NIL || is_gone(ui, n) || self.layer[n as usize] == n {
                continue;
            }
            for at in chain(node(ui, n).next, |at| node(ui, at).next).take(8) {
                if self.layer[at as usize] == at || is_gone(ui, at) {
                    continue;
                }
                let both = node(ui, n).rect.intersect(node(ui, at).rect);
                if both.w <= 0.5 || both.h <= 0.5 {
                    continue;
                }
                told.insert((n, at));
                let other = self.name(at);
                self.add(
                    "overlap",
                    n,
                    format!("shares {}x{} with its neighbor {other}", num(both.w), num(both.h)),
                    "less fixed sizes, or ui.stack when it's meant",
                );
            }
        }
        // Things to press anywhere, as far as they are on the same layer
        let active: Vec<&Sem> = self.sems.iter().filter(|s| s.active && !s.visible.is_empty()).collect();
        if active.len() > 1000 {
            return;
        }
        for (i, a) in active.iter().enumerate() {
            for b in &active[i + 1..] {
                let (p, q) = (a.node, b.node);
                let both = a.visible.intersect(b.visible);
                if both.w <= 0.5 || both.h <= 0.5 || self.layer[p as usize] != self.layer[q as usize] {
                    continue;
                }
                if is_inside(ui, q, p) || told.contains(&(p, q)) {
                    continue;
                }
                let (below, above) = if self.height[p as usize] <= self.height[q as usize] { (p, q) } else { (q, p) };
                let other = self.name(above);
                self.add(
                    "overlap",
                    below,
                    format!("{other} covers {}x{} of it, so presses there miss", num(both.w), num(both.h)),
                    "more room between them",
                );
            }
        }
    }

    /// Names, roles, sizes and places of what can be pressed or edited.
    fn active(&mut self) {
        for s in self.sems {
            let n = s.node;
            if (s.active || s.role == Role::Dialog) && s.name.is_empty() {
                self.add("no-name", n, "nothing says what it is", "label(\"..\") on it");
            }
            if s.role == Role::Image && s.named != NameFrom::Label && s.name.is_empty() && !s.folded {
                self.add(
                    "no-alt",
                    n,
                    "is a picture nobody describes",
                    "label(\"..\") on it, or label(\" \") when it only decorates",
                );
            }
            if s.active && s.role == Role::None {
                self.add("no-role", n, "can be pressed but has no role", "role(Role::Button), or what it is");
            }
            if s.disabled || !(s.active || s.focusable) {
                continue;
            }
            // Where layout wants it, whatever moves
            let r = kept(self.ui, n).laid;
            if r.is_empty() {
                self.add(
                    "unreachable",
                    n,
                    format!("is {}x{}, so nobody can press it", num(r.w), num(r.h)),
                    "w(..) and h(..) on it, or don't declare it",
                );
            } else if s.visible.is_empty() && !self.can_scroll_to(n) {
                self.add(
                    "unreachable",
                    n,
                    format!("is at {},{}, outside of what can be seen", num(r.x), num(r.y)),
                    "scroll_y(true) on what cuts it off, or wrap(true)",
                );
            } else if s.active && s.role != Role::Link && (r.w < 24.0 || r.h < 24.0) {
                self.target(n, r);
            }
        }
    }

    fn can_scroll_to(&self, n: u32) -> bool {
        around(self.ui, n).any(|at| scrolls(self.ui, at))
    }

    /// Small is fine when a circle 24 wide around it touches nothing else to press.
    fn target(&mut self, n: u32, r: Rect) {
        let ui = self.ui;
        let at = r.center();
        for other in self.sems.iter().filter(|s| s.active && s.node != n) {
            let o = kept(ui, other.node).laid;
            if o.is_empty() || is_inside(ui, other.node, n) || is_inside(ui, n, other.node) {
                continue;
            }
            // A sheet or menu is in front of the page, not next to it
            if float_of(ui, other.node) != float_of(ui, n) {
                continue;
            }
            let small = o.w < 24.0 || o.h < 24.0;
            let gap = (at - vec2(at.x.max(o.x).min(o.right()), at.y.max(o.y).min(o.bottom()))).length();
            if gap >= 11.95 && !(small && (at - o.center()).length() < 23.95) {
                continue;
            }
            let other = describe_sem(ui, other, self.refs);
            self.add(
                "target-size",
                n,
                format!("is {}x{} and close to {other}", num(r.w), num(r.h)),
                "min_w(24.0).min_h(24.0) on it, or more gap",
            );
            return;
        }
    }

    fn keys(&mut self) {
        let ui = self.ui;
        // The first one, and how many came after it
        let mut first: HashMap<(u32, bool, &str), (u32, u64)> = HashMap::new();
        for n in all_nodes(ui).filter(|n| !is_gone(ui, *n)) {
            let me = node(ui, n);
            let keyed = !me.style.key.is_empty();
            if !keyed && (!me.style.pressable || me.style.label.is_empty()) {
                continue;
            }
            let name = if keyed { me.style.key.as_str() } else { me.style.label.as_str() };
            let Some((a, twins)) = first.get_mut(&(me.parent, keyed, name)) else {
                first.insert((me.parent, keyed, name), (n, 0));
                continue;
            };
            // Nodes in ui.each(..) have different ids though their keys are the same, only a repeated one is made like this
            if me.id != id_nth(node(ui, *a).id, 0x5a, *twins + 1) {
                continue;
            }
            *twins += 1;
            let (what, fix) = if keyed {
                (format!("the key '{name}'"), "different keys, or ui.each(item.id) around each")
            } else {
                (format!("the label '{name}', which is its key,"), "a key: \"..\", or ui.each(item.id) around each")
            };
            self.add(
                "duplicate-key",
                n,
                format!("{what} is there twice in the same parent, so state and focus get mixed up"),
                fix,
            );
        }
    }
}

fn over(top: Color, under: Color, opacity: f32) -> Color {
    Color { a: 1.0, ..under.mix(top, top.a * opacity) }
}

/// How much is left of something behind a text, where the least and where the most of it is.
#[derive(Clone, Copy)]
struct Left {
    least: f32,
    most: f32,
}

impl Left {
    const ALL: Left = Left { least: 1.0, most: 1.0 };
}

/// What `fade` and `mask` of a node leave of it at `text`.
fn left_of(ui: &Ui, n: u32, text: Rect) -> Left {
    let s = &node(ui, n).style;
    let mut left = Left::ALL;
    // Something that scrolls can come out of what fades at its ends
    if s.fade != Edges::DEFAULT && !s.scroll_x && !s.scroll_y {
        let r = kept(ui, n).laid;
        for (by, near, far) in [
            (s.fade.l, text.x - r.x, text.right() - r.x),
            (s.fade.r, r.right() - text.right(), r.right() - text.x),
            (s.fade.t, text.y - r.y, text.bottom() - r.y),
            (s.fade.b, r.bottom() - text.bottom(), r.bottom() - text.y),
        ] {
            if by <= 0.0 {
                continue;
            }
            left.least *= (near / by).clamp(0.0, 1.0);
            left.most *= (far / by).clamp(0.0, 1.0);
        }
    }
    if s.mask.kind != GradientKind::None {
        let mut least: f32 = 1.0;
        let mut most: f32 = 0.0;
        for stop in [s.mask.c0, s.mask.c1, s.mask.c2, s.mask.c3].into_iter().filter(|c| c.is_set()) {
            least = least.min(stop.a);
            most = most.max(stop.a);
        }
        left.least *= least;
        left.most *= most.max(least);
    }
    left
}

/// How much of `n` is seen behind `text` within `outer`, both included.
fn left_in(ui: &Ui, n: u32, outer: u32, text: Rect) -> Left {
    let mut all = Left::ALL;
    for at in std::iter::once(n).chain(around(ui, n)).take_while(|at| *at >= outer) {
        let one = left_of(ui, at, text);
        let opacity = node(ui, at).style.opacity;
        all.least = all.least * one.least * opacity;
        all.most = all.most * one.most * opacity;
    }
    all
}

/// Where the letters of a text are, which is often less than its box.
fn ink_of(ui: &Ui, n: u32) -> Rect {
    let r = kept(ui, n).laid;
    let me = node(ui, n);
    let Some(para) = ui.texts.paras.get(me.para as usize) else { return r };
    let pad = me.style.padding();
    let free = r.w - pad.l - pad.r - para.w;
    if free <= 0.0 {
        return r;
    }
    let x = match me.style.text_align {
        oxblood_core::Align::Center => free * 0.5,
        oxblood_core::Align::End => free,
        _ => 0.0,
    };
    Rect { x: r.x + pad.l + x, w: para.w, ..r }
}

/// The background of a node over what's there. An opaque one makes unknown colors known again. One that fades out behind
/// the text gives the colors at both ends.
fn paint_on(ui: &Ui, n: u32, left: Left, colors: &mut Vec<Color>) {
    if left.least >= left.most - 0.01 {
        paint_evenly(ui, n, left.most, colors);
    } else if !colors.is_empty() && colors.len() <= 32 {
        let mut thin = colors.clone();
        paint_evenly(ui, n, left.least, &mut thin);
        paint_evenly(ui, n, left.most, colors);
        colors.append(&mut thin);
    }
}

fn paint_evenly(ui: &Ui, n: u32, opacity: f32, colors: &mut Vec<Color>) {
    let style = &node(ui, n).style;
    let bg = style.bg;
    if bg.is_set() && bg.a > 0.0 {
        if colors.is_empty() && bg.a * opacity > 0.99 {
            colors.push(bg);
        }
        for c in colors.iter_mut() {
            *c = over(bg, *c, opacity);
        }
    }
    let g = &style.gradient;
    if g.kind == GradientKind::None {
        return;
    }
    let mixed: Vec<Color> = [g.c0, g.c1, g.c2, g.c3]
        .into_iter()
        .filter(|stop| stop.is_set())
        .flat_map(|stop| colors.iter().map(move |c| over(stop, *c, opacity)))
        .collect();
    if !mixed.is_empty() && mixed.len() < 64 {
        *colors = mixed;
    }
}

fn covers(a: Rect, b: Rect) -> bool {
    a.x <= b.x + 0.5 && a.y <= b.y + 0.5 && a.right() >= b.right() - 0.5 && a.bottom() >= b.bottom() - 0.5
}

fn worst_contrast(fg: Color, opacity: f32, behind: &[Color]) -> (f32, Color) {
    let mut worst = 100.0;
    let mut on = BLACK;
    for bg in behind {
        let c = contrast(over(fg, *bg, opacity), *bg);
        if c < worst {
            worst = c;
            on = *bg;
        }
    }
    (worst, on)
}

/// Nothing can be seen through it.
fn hides(s: &Style) -> bool {
    s.bg.is_set()
        && s.bg.a >= 1.0
        && s.opacity >= 1.0
        && s.fade == Edges::DEFAULT
        && s.fade_ends == 0.0
        && s.mask.kind == GradientKind::None
        && s.outline.n == 0
}

/// The color nearest to `fg` that has enough contrast.
fn readable(fg: Color, opacity: f32, behind: &[Color], want: f32) -> String {
    let solid = Color { a: 1.0, ..fg };
    for step in 1..=20 {
        let t = step as f32 / 20.0;
        for to in [WHITE, BLACK] {
            let c = solid.mix(to, t);
            let (has, _) = worst_contrast(c, opacity, behind);
            if has >= want {
                return format!("fg: {} has {}", color_text(c), num(has));
            }
        }
    }
    if opacity < 1.0 {
        format!("more opacity, no color is enough at {}", num(opacity))
    } else {
        "another background, no color is enough on this one".into()
    }
}

/// Whether `n` is `outer` or somewhere in it.
pub fn is_inside(ui: &Ui, n: u32, outer: u32) -> bool {
    let mut at = n;
    while at != NIL && at > outer {
        at = node(ui, at).parent;
    }
    at == outer
}

/// The floating node it's in, or [`NIL`].
fn float_of(ui: &Ui, n: u32) -> u32 {
    std::iter::once(n).chain(around(ui, n)).find(|at| node(ui, *at).style.place.floats()).unwrap_or(NIL)
}

/// What unnamed siblings hold, to see it move from one to the next.
#[derive(Clone, Debug, Default)]
pub struct Lists {
    /// Where the texts of a parent's children with a role are in `held`
    index: HashMap<(u64, Role), usize>,
    held: Vec<((u64, Role), Vec<String>)>,
}

/// The texts in the children of each parent that are told apart only by their place.
pub fn lists_of(ui: &Ui) -> Lists {
    let mut out = Lists::default();
    for n in all_nodes(ui) {
        let me = node(ui, n);
        if me.parent == NIL || is_gone(ui, n) || !me.style.key.is_empty() {
            continue;
        }
        let parent = node(ui, me.parent).id;
        let k = (parent, me.style.role);
        let nth = out.get(&k).map_or(0, <[String]>::len);
        // In ui.each(..) the id is another one
        if me.id != id_nth(parent, me.style.role.hash(), nth as u64) {
            continue;
        }
        let at = *out.index.entry(k).or_insert_with(|| {
            out.held.push((k, Vec::new()));
            out.held.len() - 1
        });
        out.held[at].1.push(ui.text_inside(n as usize));
    }
    out
}

impl Lists {
    fn get(&self, k: &(u64, Role)) -> Option<&[String]> {
        self.index.get(k).map(|at| self.held[*at].1.as_slice())
    }

    /// Lists whose items went to another place without a key: the parent and how many.
    pub fn moved(&self, new: &Lists) -> Vec<(u64, usize)> {
        let mut out = Vec::new();
        for (k, now) in &new.held {
            let Some(was) = self.get(k) else { continue };
            let swaps = now.len() == was.len() && now.len() < 3;
            let count = now
                .iter()
                .zip(was)
                .filter(|(now_here, was_here)| {
                    !now_here.is_empty()
                        && now_here != was_here
                        && was.contains(now_here)
                        && !(swaps && now.contains(was_here))
                })
                .count();
            if count > 0 {
                out.push((k.0, count));
            }
        }
        out
    }
}

pub fn unkeyed_finding(ui: &Ui, refs: &mut Refs, parent: u64, count: usize) -> Finding {
    let who = match all_nodes(ui).rfind(|n| node(ui, *n).id == parent) {
        Some(n) => whereabouts(ui, &ui.semantics(), n, refs),
        None => "gone".into(),
    };
    Finding {
        rule: "unkeyed-list",
        id: parent,
        who,
        what: format!("{count} of its items moved to a neighbor's place, and took over its state and motion"),
        fix: "ui.each(item.id) { ui => .. } around each item".into(),
    }
}

fn in_run(rule: &str, wanted: Option<&str>) -> bool {
    wanted.is_none_or(|wanted| rule == wanted)
}

/// The findings as text, of one rule or all. The same thing said about many nodes is said once.
pub fn findings_text(found: &[Finding], wanted: Option<&str>) -> String {
    let mut out = faults_text(found, wanted);
    if !in_run("contrast", wanted) {
        return out;
    }
    let unjudged: Vec<&str> = found.iter().filter(|f| f.rule == UNJUDGED).map(|f| f.who.as_str()).collect();
    let count = unjudged.len();
    if count == 0 {
        return out;
    }
    // Who asks for contrast alone gets all of them
    if wanted.is_some() {
        let texts = if count == 1 { "text" } else { "texts" };
        out += &format!(
            "not checked: contrast of {count} {texts}. A picture or something the app painted is behind, look at them with shot\n"
        );
        for name in unjudged {
            out += &format!("  {name}\n");
        }
        return out;
    }
    let mut names = unjudged[..count.min(3)].join(", ");
    if count > 3 {
        names += &format!(", {} more (--rule contrast lists them)", count - 3);
    }
    out += &format!(
        "not checked: contrast of {names}. A picture or something the app painted is behind, look at it with shot\n"
    );
    out
}

fn faults_text(found: &[Finding], wanted: Option<&str>) -> String {
    let faults = || found.iter().filter(|f| f.rule != UNJUDGED && in_run(f.rule, wanted));
    let count = faults().count();
    if count == 0 {
        return "nothing found\n".into();
    }
    let mut same: HashMap<(&str, &str), usize> = HashMap::new();
    for f in faults() {
        *same.entry((f.rule, &f.what)).or_default() += 1;
    }
    let mut out = String::new();
    let mut kinds = 0;
    for rule in RULES {
        for f in faults().filter(|f| f.rule == rule) {
            // Taken out when it's told
            let Some(n) = same.remove(&(f.rule, f.what.as_str())) else { continue };
            kinds += 1;
            if kinds > MOST_FINDINGS {
                continue;
            }
            let more = if n > 1 { format!(" and {} more", n - 1) } else { String::new() };
            out += &format!("{}: {}{more}\n  {}\n  fix: {}\n", f.rule, f.who, f.what, f.fix);
        }
    }
    if kinds > MOST_FINDINGS {
        out += &format!("… {} more kinds, --rule <name> shows those of one rule\n", kinds - MOST_FINDINGS);
    }
    out += &format!("{count} {}\n", if count == 1 { "finding" } else { "findings" });
    out
}

#[cfg(test)]
mod tests;
