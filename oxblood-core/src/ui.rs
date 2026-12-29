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
    /// The window fills the screen, which changes the picture of a button for that, see [`Ui::window_buttons`]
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
    /// What scrolling, lists, tables and tabs remember, see `scroll.rs` and `kit/rows.rs`
    pub(crate) rolls: Rolls,
    /// What menus, toasts, tooltips and the like remember
    pub floats: Floats,
    /// Where [`Ui::toast`] shows its messages
    pub toast_place: From,
    /// How far they stay from the edges of the window: `ui.toast_pad = edges(24.0)`, or `ui.toast_pad.b = 56.0` above a
    /// bar at the bottom
    pub toast_pad: Edges,
    /// The smallest and the largest window the user can make, in points, 0 for no limit. [`WindowOptions`] says so, and
    /// the lint keeps to it.
    pub least_size: Vec2,
    pub most_size: Vec2,
}

impl Ui {
    pub fn new(fonts: Rc<dyn Fonts>) -> Ui {
        Ui {
            fonts,
            nodes: Vec::new(),
            open: Vec::new(),
            text_pool: String::new(),
            old_nodes: Vec::new(),
            old_pool: String::new(),
            old_marks: Vec::new(),
            old_spans: Vec::new(),
            old_outlines: Vec::new(),
            old_paint_list: Vec::new(),
            kept: Vec::new(),
            index: IdMap::default(),
            frame: 0,
            now: 0.0,
            dt: 0.0,
            size: Vec2 { x: 800.0, y: 600.0 },
            scale: 1.0,
            dark: true,
            reduced_motion: false,
            maximized: false,
            active: true,
            scene: Scene::default(),
            requests: Vec::new(),
            scope: 0,
            awake: false,
            unsettled: false,
            wake_at: NEVER,
            used_at: 0.0,
            easy_after: 30.0,
            hidden: false,
            answers: Vec::new(),
            again: false,
            passes: 0,
            focus: 0,
            focus_shown: false,
            input: Input::new(),
            texts: Texts::new(),
            motions: Motions::new(),
            marks: Vec::new(),
            brush: Brush::new(),
            said: Vec::new(),
            spans: Vec::new(),
            outlines: Vec::new(),
            paint_list: Vec::new(),
            images: Images::default(),
            order: Vec::new(),
            theme: Theme::default(),
            font: String::new(),
            rolls: Rolls::default(),
            floats: Floats::default(),
            toast_place: From::BottomRight,
            toast_pad: edges(16.0),
            least_size: Vec2::DEFAULT,
            most_size: Vec2::DEFAULT,
        }
    }

    /// The kept half of `id`, made when it's new.
    pub(crate) fn keep(&mut self, mut id: u64) -> u32 {
        loop {
            let k = match self.index.get(&id) {
                Some(k) => *k,
                None => {
                    let k = self.free_slot();
                    self.kept[k as usize] = Kept { since: self.now, ..Kept::new(id, self.frame, 0) };
                    self.index.insert(id, k);
                    k
                }
            };
            let kept = &mut self.kept[k as usize];
            if kept.seen != self.frame || self.frame == 0 {
                kept.twins = 0;
                kept.seen = self.frame;
                return k;
            }
            // The same key twice: tell them apart by which one it is, the lint reports it
            kept.twins += 1;
            id = id_nth(id, 0x5a, u64::from(kept.twins));
        }
    }

    /// Starts a node inside the open one. Everything until [`Ui::shut`] is inside it. Widgets are made of this,
    /// apps use [`Ui::row`] and the like.
    pub fn start(&mut self, mut style: Style) -> u32 {
        let n = self.nodes.len() as u32;
        let parent = self.open.last().copied().unwrap_or(NIL);
        let parent_id = self.nodes.get(parent as usize).map_or(0, |p| p.id) ^ self.scope;
        let id = if !style.key.is_empty() {
            id_of(parent_id, style.key.as_bytes())
        } else if style.pressable && !style.label.is_empty() {
            id_of(parent_id, style.label.as_bytes())
        } else {
            self.next_unnamed(parent_id, style.role.hash())
        };
        if style.flow == Flow::Default {
            style.flow = Flow::Column;
        }
        let k = self.keep(id);
        let kept = &mut self.kept[k as usize];
        kept.node = n;
        self.nodes.push(Node::new(kept.id, parent, k, style));
        if parent != NIL {
            let last = std::mem::replace(&mut self.nodes[parent as usize].last, n);
            if last == NIL {
                self.nodes[parent as usize].first = n;
            } else {
                self.nodes[last as usize].next = n;
            }
        }
        self.open.push(n);
        n
    }

    /// The id for a node without a key: how many with the same role came before it in the same parent, and in the same
    /// [`Ui::each`], so what's in one doesn't depend on what's in the others.
    fn next_unnamed(&mut self, parent_id: u64, role: u64) -> u64 {
        let first = id_nth(parent_id, role, 0);
        let Some(k) = self.index.get(&first) else { return first };
        let kept = &mut self.kept[*k as usize];
        if kept.seen != self.frame || self.frame == 0 {
            kept.twins = 0;
            return first;
        }
        kept.twins += 1;
        id_nth(parent_id, role, u64::from(kept.twins))
    }

    /// Ends the node of the last [`Ui::start`].
    pub fn shut(&mut self) {
        self.open.pop();
    }

    /// A column, the plain container. With `flow` in the style it's that instead.
    pub fn col(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        self.start(style);
        body(self);
        self.shut();
    }

    pub fn row(&mut self, mut style: Style, body: impl FnOnce(&mut Ui)) {
        if style.flow == Flow::Default {
            style.flow = Flow::Row;
        }
        self.col(style, body);
    }

    pub fn stack(&mut self, mut style: Style, body: impl FnOnce(&mut Ui)) {
        if style.flow == Flow::Default {
            style.flow = Flow::Stack;
        }
        self.col(style, body);
    }

    pub fn grid(&mut self, mut style: Style, body: impl FnOnce(&mut Ui)) {
        style.flow = Flow::Grid;
        self.col(style, body);
    }

    /// A box with nothing in it: a spacer, a line, a swatch.
    pub fn block(&mut self, style: Style) {
        self.start(style);
        self.shut();
    }

    pub fn text(&mut self, text: &str, mut style: Style) {
        if style.role == Role::None {
            style.role = Role::Text;
        }
        let n = self.start(style);
        let node = &mut self.nodes[n as usize];
        node.text_from = self.text_pool.len() as u32;
        self.text_pool.push_str(text);
        node.text_to = self.text_pool.len() as u32;
        self.shut();
    }

    /// Text with more than one style that wraps as one paragraph:
    /// `ui.rich(style().size(14.0), |p| { p.text("12:40 ", span().fg(t.muted)); p.text(message, span()) })`
    pub fn rich(&mut self, mut style: Style, body: impl FnOnce(&mut Paragraph)) {
        if style.role == Role::None {
            style.role = Role::Text;
        }
        let n = self.start(style);
        let mut p = Paragraph { pool: std::mem::take(&mut self.text_pool), spans: std::mem::take(&mut self.spans) };
        let node = &mut self.nodes[n as usize];
        node.text_from = p.pool.len() as u32;
        node.spans_from = p.spans.len() as u32;
        body(&mut p);
        node.text_to = p.pool.len() as u32;
        node.spans_to = p.spans.len() as u32;
        self.text_pool = p.pool;
        self.spans = p.spans;
        self.shut();
    }
}

/// What [`Ui::rich`] is filled with.
#[derive(Debug)]
pub struct Paragraph {
    pool: String,
    spans: Vec<Span>,
}

impl Paragraph {
    /// Adds text. What isn't given is as in the paragraph's own style.
    pub fn text(&mut self, text: &str, mut look: Span) {
        look.from = self.pool.len() as u32;
        self.pool.push_str(text);
        look.to = self.pool.len() as u32;
        self.spans.push(look);
    }
}

impl Ui {
    /// The id of the node being declared, to anchor something to it or to talk to it from elsewhere.
    pub fn id(&self) -> u64 {
        self.nodes[self.here() as usize].id
    }

    /// The node being declared.
    #[inline]
    pub fn here(&self) -> u32 {
        *self.open.last().expect("a node is open")
    }

    /// Keys everything inside with `id` too, without making a box. For lists: `ui.each(item.id, |ui| row(ui, item))`
    pub fn each(&mut self, id: u64, body: impl FnOnce(&mut Ui)) {
        let before = self.scope;
        self.scope = id_nth(before, 0x11, id);
        body(self);
        self.scope = before;
    }

    /// Something small that belongs to the open node and lives as long as it: `ui.state(Toggle::default()).on = true`.
    /// It starts as `first`, also when the node kept another type before.
    pub fn state<T: 'static>(&mut self, first: T) -> &mut T {
        let state = &mut self.kept_here().state;
        if !state.as_ref().is_some_and(|s| s.is::<T>()) {
            *state = Some(Box::new(first));
        }
        state.as_mut().and_then(|s| s.downcast_mut()).expect("it was just made")
    }
}

#[cfg(test)]
mod tests;
