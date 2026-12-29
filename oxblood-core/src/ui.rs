//! The tree while the app declares it. Everything an app calls is a method on [`Ui`].

use std::rc::Rc;

use crate::*;

pub struct Ui {
    /// Shapes and rasterizes text, shared by all windows of the program
    pub fonts: Rc<dyn Fonts>,
    pub nodes: Vec<Node>,
    /// The nodes from the root to the one being declared
    pub open: Vec<u32>,
    /// Texts of all nodes, behind each other
    pub text_pool: String,
    pub old_nodes: Vec<Node>,
    pub old_pool: String,
    pub old_marks: Vec<Mark>,
    pub old_spans: Vec<Span>,
    pub old_outlines: Vec<Outline>,
    pub(crate) old_paint_list: Vec<Paint>,
    pub kept: Vec<Kept>,
    /// From id to index in `kept`
    pub index: IdMap<u32>,
    pub frame: u64,
    /// Seconds since the window opened, stands still while nothing moves
    pub now: f64,
    /// Seconds since the last frame, for motion
    pub dt: f32,
    pub size: Vec2,
    pub scale: f32,
    pub dark: bool,
    pub reduced_motion: bool,
    /// The window fills the screen, which changes the picture of a button for that, see `sp.window_buttons`
    pub maximized: bool,
    pub active: bool,
    pub scene: Scene,
    pub requests: Vec<Request>,
    /// Mixed into the ids of nodes, see [`Ui::each`]
    pub scope: u64,
    /// Another frame is wanted even if nothing happens
    pub awake: bool,
    /// Something is still on its way to where it should be. Unlike `awake` not for endless animations.
    pub unsettled: bool,
    /// When the app wants a frame although nothing happens, as in `now`. See [`Ui::wake_in`].
    pub wake_at: f64,
    /// When the person last did something with this window
    pub used_at: f64,
    /// Seconds without input after which endless animations only get [`EASY_RATE`]
    pub easy_after: f64,
    /// The window is hidden, minimized or covered
    pub hidden: bool,
    /// Answers the app hasn't taken
    pub answers: Vec<Answered>,
    /// Input changed something, so declare once more before painting
    pub again: bool,
    /// How often the app has declared for this frame, counted by [`Ui::begin`]
    pub passes: u32,
    /// The node that has the keyboard, 0 for none
    pub focus: u64,
    /// The focus came from the keyboard, so it should be seen
    pub focus_shown: bool,
    pub input: Input,
    pub texts: Texts,
    pub motions: Motions,
    pub marks: Vec<Mark>,
    pub brush: Brush,
    /// What widgets said with [`Ui::describe`]
    pub said: Vec<Said>,
    pub spans: Vec<Span>,
    pub outlines: Vec<Outline>,
    /// What [`PaintsId`]s are ranges of
    pub(crate) paint_list: Vec<Paint>,
    pub images: Images,
    /// Nodes in the order they're painted, which is also what's on top for the pointer, from the bottom. See [`arrange`].
    pub order: Vec<u32>,
    pub theme: Theme,
    /// The family of all text without a `font` of its own, also in toasts, menus and canvases. Empty for the system's.
    /// Not in the theme, which is copied all the time and replaced when the system goes dark.
    pub font: String,
    /// What scrolling, lists, tables and tabs remember, see `scroll.blood` and `rows.blood`
    pub(crate) rolls: Rolls,
    /// What menus, toasts, tooltips and the like remember
    pub floats: Floats,
    /// Where [`Ui::toast`] shows its messages
    pub toast_place: From,
    /// How far they stay from the edges of the window: `ui.toast_pad = sp.edges(24.0)`, or `ui.toast_pad.b = 56.0` above a
    /// bar at the bottom
    pub toast_pad: Edges,
    /// The smallest and the largest window the user can make, in points, 0 for no limit. [`WindowOptions`] says so, and
    /// the lint keeps to it.
    pub least_size: Vec2,
    pub most_size: Vec2,
}

impl Ui {
    pub fn new(fonts: Rc<dyn Fonts>) -> Ui {
        todo!()
    }

    /// The kept half of `id`, made when it's new.
    pub(crate) fn keep(&mut self, id: u64) -> u32 {
        todo!()
    }

    /// Starts a node inside the open one. Everything until [`Ui::shut`] is inside it. Widgets are made of this,
    /// apps use [`Ui::row`] and the like.
    pub fn start(&mut self, style: Style) -> u32 {
        todo!()
    }

    pub fn shut(&mut self) {
        todo!()
    }

    /// A column, the plain container. With `flow` in the style it's that instead.
    pub fn col(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    pub fn row(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    pub fn stack(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    pub fn grid(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// A box with nothing in it: a spacer, a line, a swatch.
    pub fn block(&mut self, style: Style) {
        todo!()
    }

    pub fn text(&mut self, text: &str, style: Style) {
        todo!()
    }

    /// Text with more than one style that wraps as one paragraph:
    /// `ui.rich(size: 14.0) { mut p => p.text("12:40 ", fg: t.muted); p.text(message) }`
    pub fn rich(&mut self, style: Style, body: impl FnOnce(&mut Paragraph)) {
        todo!()
    }
}

#[derive(Clone, Debug)]
pub struct Paragraph {
    pub(crate) pool: String,
    pub(crate) spans: Vec<Span>,
}

impl Paragraph {
    /// Adds text. What isn't given is as in the paragraph's own style.
    pub fn text(&mut self, text: &str, look: Span) {
        todo!()
    }
}

impl Ui {
    /// The id of the node being declared, to anchor something to it or to talk to it from elsewhere.
    pub fn id(&self) -> u64 {
        todo!()
    }

    /// The node being declared.
    #[inline]
    pub fn here(&self) -> u32 {
        todo!()
    }

    /// Keys everything inside with `id` too, without making a box. For lists: `ui.each(item.id) { ui => row(mut ui, item) }`
    pub fn each(&mut self, id: u64, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// Something small that belongs to the open node and lives as long as it: `ui.state(Toggle {}) { mut t => .. }`.
    /// `T` needs `@derive(bind.Pack)`.
    pub fn state<T: 'static>(&mut self, first: T) -> &mut T {
        todo!()
    }
}
