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
    /// Says more about the open node: `ui.describe(checked: .On)`. The last one counts.
    pub fn describe(&mut self, meaning: Meaning) {
        todo!()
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
        todo!()
    }

    /// Whether a node only plays its `exit` and isn't declared anymore.
    pub fn is_gone(&self, node: u64) -> bool {
        todo!()
    }

    /// The text of a node, empty when it isn't one.
    pub fn text_of(&self, node: u64) -> &str {
        todo!()
    }
}

impl Role {
    /// Roles that people press or edit.
    pub fn is_active(self) -> bool {
        todo!()
    }

    /// Roles whose name is what's written inside when they have no label.
    pub fn named_inside(self) -> bool {
        todo!()
    }
}

impl Ui {
    /// All texts in a node, itself included, with a space between.
    pub fn text_inside(&self, n: usize) -> String {
        todo!()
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
    pub fn name(self) -> String {
        todo!()
    }
}
