//! What the tree means to someone who can't see it: a screen reader, a coding agent, a test. Made from the nodes when
//! it's asked for, so an app that nobody asks pays nothing.
//!
//! Fits what the systems want, for whoever writes the adapters:
//!
//! | Here | UI Automation | NSAccessibility | AT-SPI |
//! |---|---|---|---|
//! | [`Sem::id`] | runtime id | identifier | object path |
//! | pressable | Invoke | AXPress | Action |
//! | [`Meaning::checked`] | Toggle | value 0, 1, 2 | CHECKED |
//! | [`Meaning::value`] | Value | value | Text |
//! | [`Meaning::now`] | RangeValue | value, minValue, maxValue | Value |
//! | [`Meaning::expanded`] | ExpandCollapse | expanded | EXPANDED |
//! | [`Meaning::selected`] | SelectionItem | selected | SELECTED |
//! | [`Meaning::pos`] | PositionInSet, SizeOfSet | index | posinset, setsize |
//! | [`Meaning::live`] | LiveSetting | announcement | live |

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    None,
    Off,
    On,
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expanded {
    None,
    Closed,
    Open,
}

/// Whether a change is read out by itself, now or when there's time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    Off,
    Polite,
    Now,
}

defaults! {
    /// What a widget says about its node with [`Ui::describe`], beyond role, label and the text inside.
    #[derive(Clone, Debug)]
    pub struct Meaning {
        /// What's in it, for example the text of a field
        pub value: Str = Str::EMPTY,
        /// Its value is the text that [`Ui::edit_area`] edits in it, which is only copied when somebody asks
        pub edited: bool = false,
        pub placeholder: Str = Str::EMPTY,
        pub checked: Checked = Checked::None,
        pub expanded: Expanded = Expanded::None,
        pub selected: bool = false,
        /// The number it stands for and its limits, for sliders and progress
        pub now: f32 = UNSET,
        pub min: f32 = UNSET,
        pub max: f32 = UNSET,
        pub step: f32 = UNSET,
        pub required: bool = false,
        pub read_only: bool = false,
        pub invalid: bool = false,
        pub busy: bool = false,
        /// A password: the value isn't told
        pub secret: bool = false,
        pub live: Live = Live::Off,
        /// 1 to 6 for a heading, the depth for a tree item
        pub level: u32 = 0,
        /// Which one it is of how many, from 1, for lists that don't declare every row
        pub pos: u32 = 0,
        pub count: u32 = 0,
        /// Another node by id, 0 for none, like the next two
        pub labelled_by: u64 = 0,
        pub described_by: u64 = 0,
        pub controls: u64 = 0,
        /// The item inside that the keyboard is on while this one has the focus
        pub active: u64 = 0,
    }
}

/// One [`Ui::describe`], kept beside the nodes so they don't grow.
#[derive(Clone, Debug)]
pub struct Said {
    pub node: u32,
    pub meaning: Meaning,
}

impl Ui {
    /// Says more about the open node: `ui.describe(Meaning { checked: Checked::On, ..Meaning::DEFAULT })`. The last one
    /// counts.
    pub fn describe(&mut self, meaning: Meaning) {
        let node = self.here();
        self.said.push(Said { node, meaning });
    }
}

/// Where a name comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameFrom {
    Nothing,
    Label,
    Other,
    Inside,
}

/// One node with a meaning.
#[derive(Clone, Debug)]
pub struct Sem {
    pub id: u64,
    /// Index in [`Ui::nodes`]
    pub node: u32,
    /// Index in the same list, [`NIL`] for the window
    pub parent: u32,
    pub depth: u32,
    pub role: Role,
    pub name: String,
    pub named: NameFrom,
    /// Index in [`Ui::said`] or [`NIL`]
    pub said: u32,
    /// What's in it, already empty when it's secret
    pub value: String,
    /// Can be pressed or edited
    pub active: bool,
    pub focusable: bool,
    pub focused: bool,
    /// It or something around it is disabled
    pub disabled: bool,
    pub scrolls: bool,
    /// Its text is already the name or value of something around it
    pub folded: bool,
    /// In the window, as it was painted last, and the part that wasn't cut off
    pub bounds: Rect,
    pub visible: Rect,
}

impl Sem {
    pub fn new(id: u64, node: u32, parent: u32, depth: u32, role: Role) -> Self {
        Self {
            id,
            node,
            parent,
            depth,
            role,
            name: String::new(),
            named: NameFrom::Nothing,
            said: NIL,
            value: String::new(),
            active: false,
            focusable: false,
            focused: false,
            disabled: false,
            scrolls: false,
            folded: false,
            bounds: Rect::DEFAULT,
            visible: Rect::DEFAULT,
        }
    }
}

impl Ui {
    /// Every node that means something, a parent before what's inside it. Boxes that only lay out are left out, and
    /// what's in them belongs to the nearest node that isn't.
    pub fn semantics(&self) -> Vec<Sem> {
        let mut said = vec![NIL; self.nodes.len()];
        for (i, s) in self.said.iter().enumerate() {
            said[s.node as usize] = i as u32;
        }
        let mut list: Vec<Sem> = Vec::new();
        // For each node the entry it belongs to: its own or the one around it
        let mut entry: Vec<u32> = Vec::with_capacity(self.nodes.len());
        for (n, node) in self.nodes.iter().enumerate() {
            let above = entry.get(node.parent as usize).copied().unwrap_or(NIL);
            if self.is_gone(n) || !(means_something(&node.style) || said[n] != NIL) {
                entry.push(above);
                continue;
            }
            entry.push(list.len() as u32);
            let mut s = self.sem_of(n, said[n], above);
            if let Some(above) = list.get(above as usize) {
                s.depth = above.depth + 1;
                s.disabled |= above.disabled;
                s.folded = !s.active && !s.scrolls && (above.folded || speaks_for_inside(above));
            }
            list.push(s);
        }
        self.name_by_others(&mut list);
        list
    }

    /// Whether a node only plays its `exit` and isn't declared anymore.
    pub fn is_gone(&self, node: usize) -> bool {
        self.kept[self.nodes[node].kept as usize].seen != self.frame
    }

    /// The text of a node, empty when it isn't one.
    pub fn text_of(&self, node: usize) -> &str {
        let node = &self.nodes[node];
        &self.text_pool[node.text_from as usize..node.text_to as usize]
    }

    fn sem_of(&self, n: usize, said: u32, parent: u32) -> Sem {
        let node = &self.nodes[n];
        let style = &node.style;
        let kept = &self.kept[node.kept as usize];
        let role = role_of(node);
        let mut s = Sem {
            said,
            active: style.pressable || role.is_active(),
            focusable: style.focusable,
            focused: node.id == self.focus,
            disabled: style.disabled,
            scrolls: style.scroll_x || style.scroll_y,
            bounds: kept.shown,
            visible: kept.visible,
            ..Sem::new(node.id, n as u32, parent, 0, role)
        };
        let editable = matches!(role, Role::TextField | Role::TextArea);
        if !style.label.is_empty() {
            s.name = style.label.as_str().into();
            s.named = NameFrom::Label;
        } else if role.named_inside() || (s.active && !editable && !matches!(role, Role::Slider | Role::Combo)) {
            s.name = self.text_inside(n);
            if !s.name.is_empty() {
                s.named = NameFrom::Inside;
            }
        }
        if let Some(said) = self.said.get(said as usize) {
            let meaning = &said.meaning;
            if !meaning.secret {
                s.value = if meaning.edited { self.edited_text(node.id) } else { meaning.value.as_str().into() };
            }
        } else if editable || role == Role::Combo {
            // A field that says nothing about itself still shows its text
            s.value = self.text_inside(n);
        }
        s
    }

    /// All texts in a node, itself included, with a space between.
    pub fn text_inside(&self, n: usize) -> String {
        let mut out = String::new();
        let mut at = n;
        loop {
            let style = &self.nodes[at].style;
            // A tooltip or menu declared in a button isn't a part of its name
            let floats = at != n && style.place.floats();
            // And a label says all of what's in its node
            let labelled = at != n && style.role != Role::Text && !style.label.is_empty();
            if !floats && !self.is_gone(at) {
                let own = if labelled { style.label.as_str() } else { self.text_of(at) };
                // `label: " "` is for what only decorates
                if !own.trim().is_empty() {
                    if !out.is_empty() {
                        out.push(' ');
                    }
                    out.push_str(own);
                }
            }
            at = if floats || labelled { self.end_of(at as u32) as usize } else { at + 1 };
            // Everything inside comes right after, and its parent is never before `n`
            let Some(next) = self.nodes.get(at) else { return out };
            if next.parent == NIL || (next.parent as usize) < n {
                return out;
            }
        }
    }

    /// Takes names from the nodes that `labelled_by` points to.
    fn name_by_others(&self, list: &mut [Sem]) {
        for s in list {
            let Some(said) = self.said.get(s.said as usize) else { continue };
            let by = said.meaning.labelled_by;
            if by == 0 || s.named == NameFrom::Label {
                continue;
            }
            let Some(k) = self.index.get(&by) else { continue };
            let n = self.kept[*k as usize].node as usize;
            if self.nodes.get(n).is_some_and(|node| node.id == by) {
                s.name = self.text_inside(n);
                s.named = NameFrom::Other;
            }
        }
    }
}

fn means_something(s: &Style) -> bool {
    s.role != Role::None
        || !s.key.is_empty()
        || !s.label.is_empty()
        || s.pressable
        || s.focusable
        || s.scroll_x
        || s.scroll_y
        || s.image.n != 0
        || s.disabled
}

/// A box with a picture and nothing in it is a picture, also when nobody says so.
fn role_of(node: &Node) -> Role {
    let s = &node.style;
    if s.role == Role::None && s.image.n != 0 && node.first == NIL && !s.pressable { Role::Image } else { s.role }
}

/// The texts in it needn't be told again.
fn speaks_for_inside(s: &Sem) -> bool {
    s.active || s.role.named_inside()
}

impl Role {
    /// Roles that people press or edit.
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Role::Button
                | Role::Link
                | Role::Checkbox
                | Role::Switch
                | Role::Radio
                | Role::Slider
                | Role::TextField
                | Role::TextArea
                | Role::Combo
                | Role::MenuItem
                | Role::Tab
        )
    }

    /// Roles whose name is what's written inside when they have no label.
    pub fn named_inside(self) -> bool {
        matches!(
            self,
            Role::Button
                | Role::Link
                | Role::Checkbox
                | Role::Switch
                | Role::Radio
                | Role::MenuItem
                | Role::Tab
                | Role::ListItem
                | Role::TreeItem
                | Role::Cell
                | Role::Heading
                | Role::Tooltip
                | Role::Text
                | Role::Status
                | Role::Alert
        )
    }
}

pub const ROLES: [Role; 37] = [
    Role::None,
    Role::Window,
    Role::Group,
    Role::Text,
    Role::Heading,
    Role::Button,
    Role::Link,
    Role::Checkbox,
    Role::Switch,
    Role::Radio,
    Role::Slider,
    Role::TextField,
    Role::TextArea,
    Role::Combo,
    Role::List,
    Role::ListItem,
    Role::Menu,
    Role::MenuItem,
    Role::Tab,
    Role::TabList,
    Role::TabPanel,
    Role::Dialog,
    Role::Tooltip,
    Role::Progress,
    Role::Image,
    Role::ScrollArea,
    Role::Table,
    Role::Row,
    Role::Cell,
    Role::Tree,
    Role::TreeItem,
    Role::Canvas,
    Role::RadioGroup,
    Role::Status,
    Role::Alert,
    Role::Separator,
    Role::Toolbar,
];

impl Role {
    /// The role in small letters, as snapshots and selectors write it.
    pub fn name(self) -> &'static str {
        match self {
            Role::None => "box",
            Role::Window => "window",
            Role::Group => "group",
            Role::Text => "text",
            Role::Heading => "heading",
            Role::Button => "button",
            Role::Link => "link",
            Role::Checkbox => "checkbox",
            Role::Switch => "switch",
            Role::Radio => "radio",
            Role::Slider => "slider",
            Role::TextField => "textfield",
            Role::TextArea => "textarea",
            Role::Combo => "combo",
            Role::List => "list",
            Role::ListItem => "listitem",
            Role::Menu => "menu",
            Role::MenuItem => "menuitem",
            Role::Tab => "tab",
            Role::TabList => "tablist",
            Role::TabPanel => "tabpanel",
            Role::Dialog => "dialog",
            Role::Tooltip => "tooltip",
            Role::Progress => "progress",
            Role::Image => "image",
            Role::ScrollArea => "scrollarea",
            Role::Table => "table",
            Role::Row => "row",
            Role::Cell => "cell",
            Role::Tree => "tree",
            Role::TreeItem => "treeitem",
            Role::Canvas => "canvas",
            Role::RadioGroup => "radiogroup",
            Role::Status => "status",
            Role::Alert => "alert",
            Role::Separator => "separator",
            Role::Toolbar => "toolbar",
        }
    }
}

#[cfg(test)]
mod tests;
