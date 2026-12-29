//! Things that open to show more: sections and trees. The app says whether one is open and hears when the user opens or
//! closes it:
//!
//! ```ignore
//! if let Some(open) = ui.section("Advanced", app.more, style(), |ui| ..) { app.more = open }
//!
//! fn show(ui: &mut Ui, d: &mut Folder) {
//!     let open = ui.branch(&d.name, d.open, Twig::DEFAULT, |ui| d.folders.iter_mut().for_each(|f| show(ui, f)));
//!     if let Some(open) = open { d.open = open }
//! }
//! ui.tree("files", TreeLook::DEFAULT.lines(true), |ui| show(ui, &mut app.root));
//! ```

use crate::*;

impl Ui {
    /// Shows what's inside while `open`, and grows and shrinks between. What's below moves along, and while it's closed the
    /// body isn't called. The style is for a box around what's inside.
    pub fn reveal(&mut self, open: bool, style: Style, body: impl FnOnce(&mut Ui)) {
        if self.start_reveal(open, style) {
            body(self);
            self.shut();
            self.shut();
        }
    }

    /// Opens two nodes for what's inside, or none when nothing of it can be seen.
    fn start_reveal(&mut self, open: bool, mut style: Style) -> bool {
        let n = self.start(Style { h: if open { Len::Fit } else { Len::Px(0.0) }, ..Style::DEFAULT }) as usize;
        let kept = &self.kept[self.nodes[n].kept as usize];
        let shown = kept.shown.h;
        let rests = open && !kept.moving && kept.laid.h > 0.0 && (shown - kept.laid.h).abs() < 0.5;
        // Only while it moves, or focus rings would be cut off
        self.nodes[n].style.clip = !rests;
        if !open && shown < 0.5 {
            self.shut();
            return false;
        }
        if !open {
            // On its way out: nobody can use it, and it stays as high as it was
            self.nodes[n].style.disabled = true;
            // Or what's inside would look disabled, see [`Ui::dress`]
            self.nodes[n].style.opacity = 0.999;
            let inside = id_nth(self.id() ^ self.scope, style.role.hash(), 0);
            if style.key.is_empty()
                && let Some(&i) = self.index.get(&inside)
            {
                style.h = Len::Px(self.kept[i as usize].laid.h);
            }
            // One more when it's there, to forget what's inside
            self.wake_in(0.0);
        }
        self.start(style);
        true
    }

    /// A heading that's pressed to show or hide what's under it. `Some` with whether it's open now when it was.
    pub fn section(&mut self, label: &str, open: bool, mut style: Style, body: impl FnOnce(&mut Ui)) -> Option<bool> {
        if style.key.is_empty() {
            style.key = label.into();
        }
        let gap = if style.gap == 0.0 { self.theme.gap } else { style.gap };
        style.gap = 0.0;
        self.start(self.dress(Style { role: Role::Group, ..Style::DEFAULT }, style));
        let hit = section_head(self, label, open);
        let now = open != hit;
        self.reveal(now, Style { gap, pad: self.theme.gap, ..Style::DEFAULT }, body);
        self.shut();
        hit.then_some(now)
    }
}

/// No part of an accordion is open, see [`Ui::section_of`].
pub const NO_PART: usize = usize::MAX;

impl Ui {
    /// One of several sections of which one is open at a time. `Some` with the one that's open now when this was pressed:
    /// `if let Some(part) = ui.section_of("Colors", app.part, 0, style(), |ui| ..) { app.part = part }`.
    pub fn section_of(
        &mut self,
        label: &str,
        part: usize,
        i: usize,
        style: Style,
        body: impl FnOnce(&mut Ui),
    ) -> Option<usize> {
        self.section(label, part == i, style, body).map(|open| if open { i } else { NO_PART })
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    struct Folded {
        open: bool = false,
    }
}

impl Ui {
    /// A section that remembers itself whether it's open, for when the app doesn't care. It's closed at first.
    pub fn fold(&mut self, label: &str, mut style: Style, body: impl FnOnce(&mut Ui)) {
        if style.key.is_empty() {
            style.key = label.into();
        }
        self.start(crate::style().key(format!("fold {}", style.key)));
        let open = self.state(Folded::DEFAULT).open;
        if let Some(now) = self.section(label, open, style, body) {
            self.state(Folded::DEFAULT).open = now;
        }
        self.shut();
    }
}

/// True when it was pressed.
fn section_head(ui: &mut Ui, label: &str, open: bool) -> bool {
    let t = &ui.theme;
    let c = t.colors(Tone::Quiet);
    ui.start(Style {
        label: label.into(),
        role: Role::Button,
        flow: Flow::Row,
        align: Align::Center,
        gap: t.gap,
        min_h: t.height(ui.text_size(UNSET)),
        pad_x: t.gap,
        radius: t.radius,
        weight: Weight::Medium,
        bg: c.bg,
        hover: look().bg(c.hover),
        press: look().bg(c.press),
        focus: t.ring_look(),
        cursor: Cursor::Pointer,
        pressable: true,
        focusable: true,
        ..Style::DEFAULT
    });
    ui.describe(Meaning { expanded: expanded(Some(open)), ..Meaning::DEFAULT });
    twist_mark(ui, open);
    ui.text(label, style().w(Len::Fill).lines(1u32));
    let hit = ui.clicked();
    ui.press_at_once();
    ui.shut();
    hit
}

fn expanded(open: Option<bool>) -> Expanded {
    match open {
        Some(true) => Expanded::Open,
        Some(false) => Expanded::Closed,
        None => Expanded::None,
    }
}

/// The arrow of something that opens, in a square of the same size whichever way it points.
fn twist_mark(ui: &mut Ui, open: bool) {
    let muted = ui.theme.muted;
    ui.row(style().w(TWIST).h(TWIST).center(), |ui| ui.chevron(if open { 0.0 } else { -0.25 }, muted, CHEVRON));
}

const TWIST: f32 = 12.0;

// Trees

options! {
    /// How a tree looks, after its key.
    #[derive(Clone, Debug)]
    pub struct TreeLook {
        /// Lines down from every open branch
        pub lines: bool = false,
        /// How far each level is moved to the right, a bit more than the theme's gap when it isn't set
        pub indent: f32 = UNSET,
        pub style: Style = Style::DEFAULT,
    }
}

options! {
    /// One item of a tree, after its label.
    #[derive(Clone, Debug)]
    pub struct Twig {
        /// It's selected
        pub picked: bool = false,
        /// Small text at the right
        pub detail: Str = Str::EMPTY,
        pub style: Style = Style::DEFAULT,
    }
}

/// A tree while it's declared.
#[derive(Clone, Debug)]
pub(crate) struct OpenTree {
    pub(crate) lines: bool,
    pub(crate) indent: f32,
    /// The branches around what's declared
    pub(crate) above: Vec<u64>,
    /// The branch whose first item gets the focus
    pub(crate) enter: u64,
}

impl OpenTree {
    pub(crate) fn new(lines: bool, indent: f32) -> Self {
        Self { lines, indent, above: Vec::new(), enter: 0 }
    }
}

impl Ui {
    /// Holds [`Ui::branch`] and [`Ui::leaf`]. Up and Down go through what can be seen, Right opens and goes in, Left closes and
    /// goes out.
    ///
    /// All of it is declared. For many thousands of items use a list of those that are open, with [`Ui::twist`] in its rows.
    pub fn tree(&mut self, key: &str, how: TreeLook, body: impl FnOnce(&mut Ui)) {
        let TreeLook { lines, indent, mut style } = how;
        if style.key.is_empty() {
            style.key = key.into();
        }
        self.start(self.dress(Style { role: Role::Tree, arrows: Arrows::Y, ..Style::DEFAULT }, style));
        self.rolls.trees.push(OpenTree::new(lines, or_else(indent, self.theme.gap * 1.75)));
        body(self);
        self.rolls.trees.pop();
        self.shut();
    }

    /// An item with others inside. `Some` with whether it's open now when the user opened or closed it. Items with the same
    /// label in one branch need a `key` in their style.
    pub fn branch(&mut self, label: &str, open: bool, how: Twig, body: impl FnOnce(&mut Ui)) -> Option<bool> {
        let row = start_twig(self, label, Some(open), how);
        let now = open != row.hit;
        let line = open_branch(self, row.id);
        self.reveal(now, Style { role: Role::Group, ..Style::DEFAULT }, |ui| {
            if let Some(line) = line {
                ui.block(line);
            }
            body(ui);
        });
        let tree = open_tree(self);
        tree.above.pop();
        if tree.enter == row.id {
            tree.enter = 0;
        }
        row.hit.then_some(now)
    }

    /// An item with nothing inside. True when it was pressed.
    pub fn leaf(&mut self, label: &str, how: Twig) -> bool {
        start_twig(self, label, None, how).hit
    }
}

#[derive(Clone, Copy, Debug)]
struct TwigDone {
    id: u64,
    hit: bool,
}

fn open_tree(ui: &mut Ui) -> &mut OpenTree {
    ui.rolls.trees.last_mut().expect("branches and leaves are in a tree")
}

/// Goes into the branch `id`, and gives the line down from it when the tree has them.
fn open_branch(ui: &mut Ui, id: u64) -> Option<Style> {
    let tree = open_tree(ui);
    let depth = tree.above.len();
    tree.above.push(id);
    let (lines, indent) = (tree.lines, tree.indent);
    let x = ui.theme.gap + indent * depth as f32 + TWIST * 0.5;
    lines.then(|| Style {
        place: Place::Absolute,
        left: x.floor(),
        top: 0.0,
        bottom: 0.0,
        w: Len::Px(1.0),
        bg: ui.theme.line,
        ..Style::DEFAULT
    })
}

/// The row of an item, with an arrow when it can be opened.
fn start_twig(ui: &mut Ui, label: &str, open: Option<bool>, how: Twig) -> TwigDone {
    let Twig { picked, detail, style: over } = how;
    let tree = open_tree(ui);
    let depth = tree.above.len();
    let above = tree.above.last().copied().unwrap_or(0);
    let indent = tree.indent;
    let t = &ui.theme;
    let muted = t.muted;
    let bg = if picked { t.picked() } else { t.text.alpha(0.0) };
    let base = Style {
        label: label.into(),
        role: Role::TreeItem,
        flow: Flow::Row,
        align: Align::Center,
        gap: t.gap * 0.75,
        pad_r: t.gap,
        pad_l: t.gap + indent * depth as f32,
        min_h: (t.height(ui.text_size(UNSET)) * 0.85).round(),
        radius: t.radius * 0.5,
        bg,
        hover: look().bg(if picked { bg } else { t.text.alpha(0.06) }),
        // Inside, what's around it may cut it off
        focus: look().border(2.0).border_color(t.ring),
        pressable: true,
        focusable: true,
        ..Style::DEFAULT
    };
    ui.start(ui.dress(base, over));
    let id = ui.id();
    ui.describe(Meaning { expanded: expanded(open), selected: picked, level: depth as u32 + 1, ..Meaning::DEFAULT });
    match open {
        Some(open) => twist_mark(ui, open),
        None => ui.block(style().w(TWIST)),
    }
    ui.text(label, style().w(Len::Fill).lines(1u32));
    if !detail.is_empty() {
        ui.text(&detail, style().fg(muted).lines(1u32));
    }
    if above != 0 && open_tree(ui).enter == above {
        open_tree(ui).enter = 0;
        ui.set_focus(id);
    }
    let mut hit = ui.clicked();
    if ui.key(Key::Right) {
        match open {
            Some(false) => hit = true,
            Some(true) => open_tree(ui).enter = id,
            None => {}
        }
    }
    if ui.key(Key::Left) {
        if open == Some(true) {
            hit = true;
        } else if above != 0 {
            ui.set_focus(above);
        }
    }
    ui.shut();
    TwigDone { id, hit }
}

impl Ui {
    /// The start of a row in a list that shows a tree: moves what follows to the right by its depth, with an arrow when it
    /// can be opened. True when the arrow was pressed. The row should flow as a row: `Rows::DEFAULT.row(style().flow(Flow::Row))`.
    pub fn twist(&mut self, depth: usize, open: Option<bool>) -> bool {
        let gap = self.theme.gap;
        self.start(Style {
            key: Str::from_static("twist"),
            flow: Flow::Row,
            align: Align::Center,
            justify: Justify::End,
            h: Len::Fill,
            w: Len::Px(gap * 1.75 * (depth + 1) as f32 + TWIST),
            pad_r: gap * 0.5,
            keep_focus: true,
            ..Style::DEFAULT
        });
        let mut hit = false;
        if let Some(o) = open {
            twist_mark(self, o);
            self.describe(Meaning { expanded: expanded(open), level: depth as u32 + 1, ..Meaning::DEFAULT });
            hit = self.clicked();
        }
        self.shut();
        hit
    }
}

#[cfg(test)]
mod tests;
