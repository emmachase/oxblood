//! Things that open to show more: sections and trees. The app says whether one is open and hears when the user opens or
//! closes it:
//!
//! ```ignore
//! if (ui.section("Advanced", app.more) { ui => .. }) is .Some(open) { app.more = open }
//!
//! fn show(mut ui: sp.Ui, mut d: Folder) {
//!     if (ui.branch(d.name, d.open) { ui => for i in 0..d.folders.len() { show(mut ui, mut d.folders[i]) } }) is .Some(open) {
//!         d.open = open
//!     }
//! }
//! ui.tree("files", lines: true) { ui => show(mut ui, mut app.root) }
//! ```

use crate::*;

impl Ui {
    /// Shows what's inside while `open`, and grows and shrinks between. What's below moves along, and while it's closed the
    /// body isn't called. The style is for a box around what's inside.
    pub fn reveal(&mut self, open: bool, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// A heading that's pressed to show or hide what's under it. `.Some` with whether it's open now when it was.
    pub fn section(&mut self, label: &str, open: bool, style: Style, body: impl FnOnce(&mut Ui)) -> Option<bool> {
        todo!()
    }
}

/// No part of an accordion is open, see [`Ui::section_of`].
pub const NO_PART: usize = 0xffff_ffff_ffff_ffff;

impl Ui {
    /// One of several sections of which one is open at a time. `.Some` with the one that's open now when this was pressed:
    /// `if (ui.section_of("Colors", app.part, 0) { ui => .. }) is .Some(part) { app.part = part }`.
    pub fn section_of(
        &mut self,
        label: &str,
        part: usize,
        i: usize,
        style: Style,
        body: impl FnOnce(&mut Ui),
    ) -> Option<u64> {
        todo!()
    }
}

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Folded {
        pub(crate) known: bool = false,
        pub(crate) open: bool = false,
    }
}

impl Ui {
    /// A section that remembers itself whether it's open, for when the app doesn't care. It's closed at first.
    pub fn fold(&mut self, label: &str, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }
}

pub(crate) const TWIST: f32 = 12.0;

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
        todo!()
    }

    /// An item with others inside. `.Some` with whether it's open now when the user opened or closed it. Items with the same
    /// label in one branch need a `key` in their style.
    pub fn branch(&mut self, label: &str, open: bool, how: Twig, body: impl FnOnce(&mut Ui)) -> Option<bool> {
        todo!()
    }

    /// An item with nothing inside. True when it was pressed.
    pub fn leaf(&mut self, label: &str, how: Twig) -> bool {
        todo!()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TwigDone {
    pub(crate) id: u64,
    pub(crate) hit: bool,
}

impl Ui {
    /// The start of a row in a list that shows a tree: moves what follows to the right by its depth, with an arrow when it
    /// can be opened. True when the arrow was pressed. The row should flow as a row: `row: .{ flow: .Row }`.
    pub fn twist(&mut self, depth: usize, open: Option<bool>) -> bool {
        todo!()
    }
}
