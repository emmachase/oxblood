//! Dialogs, questions and sheets. While a modal one is open nothing else can be used, Tab stays in it, and the focus
//! goes back to where it was afterwards.
//!
//! The app says whether it's open and hears when the user closes it, like with [`Ui::popover`]:
//! ```ignore
//! let closed = ui.dialog("Edit name", app.editing, DialogOptions::DEFAULT, |ui| {
//!     ui.text_field("Name", &mut app.name, FieldOptions::DEFAULT);
//!     ui.dialog_buttons(style(), |ui| {
//!         if ui.button("Cancel", style()) { ui.close() }
//!         if ui.button("Save", style().accent()) || ui.enter_pressed() {
//!             save(app);
//!             ui.close();
//!         }
//!     });
//! });
//! if closed.is_some() { app.editing = false }
//! ```

use crate::*;

options! {
    #[derive(Clone, Debug)]
    pub struct DialogOptions {
        /// Escape closes it
        pub escape: bool = true,
        /// So does a press next to it
        pub outside: bool = false,
        /// What's in it scrolls when it's more than fits, and is as high as it wants to be. Without, it gets the room there is,
        /// so `h(Len::Fill)` works in it: a toolbar over a list that scrolls by itself, or columns that do.
        pub scroll: bool = true,
        /// Leaves out the heading, the title is only told to assistive technology then
        pub bare: bool = false,
        /// Of the box, 440 wide unless `w` says something else, and never bigger than the window. Padding, gap, how things
        /// flow and `fade_ends` are for what's inside, as in [`Ui::scroll`], and the heading starts where that does.
        pub style: Style = Style::DEFAULT,
    }
}

options! {
    #[derive(Clone, Debug)]
    pub struct ConfirmOptions {
        pub yes: Str = Str::from_static("OK"),
        /// Empty for a message with one button
        pub no: Str = Str::from_static("Cancel"),
        /// [`Tone::Danger`] makes the answer red, and Enter doesn't give it by accident
        pub tone: Tone = Tone::Accent,
        pub style: Style = Style::DEFAULT,
    }
}

/// The edge of the window a sheet comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

options! {
    #[derive(Clone, Debug)]
    pub struct SheetOptions {
        pub from: Edge = Edge::Right,
        /// What's behind it is dark and can't be used. Without, it's a drawer that stays open beside the rest.
        pub modal: bool = true,
        pub bare: bool = false,
        /// It can be pushed back to where it came from with the pointer
        pub drag: bool = true,
        /// As in [`DialogOptions::scroll`]
        pub scroll: bool = true,
        /// As in [`DialogOptions::style`]. `w` is for sheets from the sides, 360 by default, and `h` for the others, which are
        /// as high as what's in them.
        pub style: Style = Style::DEFAULT,
    }
}

pub(crate) const DIALOG_WIDE: f32 = 440.0;

pub(crate) const SHEET_WIDE: f32 = 360.0;

/// So much of a sheet has to be pushed away for it to close
pub(crate) const SHEET_PART: f32 = 0.35;

/// Or this fast, in points per second
pub(crate) const SHEET_FAST: f32 = 700.0;

/// How the inside of a dialog or sheet works.
#[derive(Clone, Copy, Debug)]
struct InDialog {
    bare: bool,
    scroll: bool,
    escape: bool,
    outside: bool,
}

/// Also with a size of the app's own it isn't larger than the window.
fn held_in(mut s: Style, most: Vec2) -> Style {
    s.max_w = or_else(s.max_w, most.x);
    s.max_h = or_else(s.max_h, most.y);
    s
}

impl Ui {
    /// A box in the middle of the window, while `open`. `Some` when it should close: by Escape or [`Ui::close`] in it. What
    /// doesn't fit scrolls, unless `scroll` is false.
    pub fn dialog(
        &mut self,
        title: &str,
        open: bool,
        options: DialogOptions,
        body: impl FnOnce(&mut Ui),
    ) -> Option<Closed> {
        if !open {
            return None;
        }
        let DialogOptions { escape, outside, scroll, bare, style } = options;
        let how = InDialog { bare, scroll, escape, outside };
        let enter = self.start_dialog(title, how, style);
        body(self);
        let closed = self.end_inside(how, enter);
        self.shut();
        closed
    }

    fn start_dialog(&mut self, title: &str, how: InDialog, mut style: Style) -> bool {
        let inside = take_area_style(&mut style);
        self.shade(title);
        let most = vec2((self.size.x - WINDOW_MARGIN * 2.0).max(0.0), (self.size.y - WINDOW_MARGIN * 2.0).max(0.0));
        let base = Style {
            key: format!("dialog {title}").into(),
            label: title.into(),
            role: Role::Dialog,
            place: Place::Center,
            modal: true,
            w: Len::Px(DIALOG_WIDE),
            max_w: most.x,
            max_h: most.y,
            clip: true,
            ..self.panel_style()
        };
        self.start(held_in(self.dress(base, style), most));
        self.start_inside(title, how, inside)
    }

    /// Starts what's in a dialog or sheet, `inside` being what its style said about that. Gives what [`Ui::end_inside`]
    /// needs: whether something in the dialog around this one waits for Enter.
    fn start_inside(&mut self, title: &str, how: InDialog, mut inside: Style) -> bool {
        let t = self.theme;
        if self.appears() {
            self.set_focus(self.id());
        }
        inside.key = Str::from_static("body");
        inside.role = Role::None;
        inside.h = if how.scroll { Len::Fit } else { Len::Fill };
        let base = Style {
            scroll_y: how.scroll,
            pad_x: 20.0,
            pad_t: if how.bare { 20.0 } else { 6.0 },
            pad_b: 20.0,
            gap: t.gap,
            ..Style::DEFAULT
        };
        let inner = base.under(inside);
        if !how.bare {
            let room = inner.padding();
            let heading = Style {
                role: Role::Heading,
                size: t.size * 1.2,
                weight: Weight::Semibold,
                pad_l: room.l,
                pad_r: room.r,
                pad_t: 18.0,
                pad_b: 4.0,
                ..Style::DEFAULT
            };
            self.text(title, heading);
        }
        self.start(inner);
        std::mem::take(&mut self.floats.enter)
    }

    /// Ends what [`Ui::start_inside`] started and says how the dialog around it, now the open node, was closed.
    fn end_inside(&mut self, how: InDialog, around: bool) -> Option<Closed> {
        self.shut();
        if std::mem::replace(&mut self.floats.enter, around) {
            self.listen_for_enter();
        }
        if how.escape {
            self.wants_input(ASK_ESCAPE);
        }
        if how.outside {
            self.wants_input(ASK_OUTSIDE);
        }
        self.take_closed()
    }

    /// Covers what's behind a modal box with the theme's `shade`.
    fn shade(&mut self, title: &str) {
        let clear = Look { opacity: 0.0, ..Look::DEFAULT };
        self.block(Style {
            key: format!("shade {title}").into(),
            place: Place::Window,
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            bg: self.theme.shade,
            enter: clear,
            exit: clear,
            motion: self.theme.motion,
            ..Style::DEFAULT
        });
    }
}

impl Ui {
    /// The row of buttons at the end of a dialog.
    pub fn dialog_buttons(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        let base = Style {
            role: Role::Group,
            flow: Flow::Row,
            wrap: true,
            justify: Justify::End,
            gap: self.theme.gap,
            pad_t: 8.0,
            w: Len::Fill,
            ..Style::DEFAULT
        };
        self.start(self.dress(base, style));
        body(self);
        self.shut();
    }

    /// Enter, wherever the focus is in the dialog around, unless it's on a button or something else that Enter is for. For
    /// the button that stands for it: `if ui.button("Save", style()) || ui.enter_pressed() { .. }`
    pub fn enter_pressed(&mut self) -> bool {
        self.floats.enter = true;
        let mut at = self.here() as usize;
        while at != 0 && self.nodes[at].style.role != Role::Dialog {
            at = self.nodes[at].parent as usize;
        }
        let id = self.nodes[at].id;
        let fired = self.input.fired.is_some_and(|f| f.node == id && f.keys == Shortcut::new(Key::Enter));
        self.used(fired)
    }

    /// For the open node, when all in it is declared and it's clear what has the focus.
    fn listen_for_enter(&mut self) {
        self.input.read_focus = true;
        let at = self.find_node(self.focus);
        if at != NIL {
            let s = &self.nodes[at as usize].style;
            if s.pressable && !matches!(s.role, Role::Checkbox | Role::Switch | Role::Radio) {
                return;
            }
        }
        let node = self.id();
        self.input.shortcuts.push(InputShortcut { node, keys: Shortcut::new(Key::Enter) });
    }

    /// Asks something, while `open`. The answer comes once, and Escape is no. Enter gives the answer that has the focus,
    /// which is `yes` unless that's dangerous.
    /// ```ignore
    /// let how = ConfirmOptions::DEFAULT.yes("Delete").tone(Tone::Danger);
    /// if ui.confirm("Delete it?", "It can't be brought back.", &mut app.asking, how) == Some(true) { .. }
    /// ```
    pub fn confirm(&mut self, title: &str, text: &str, open: &mut bool, options: ConfirmOptions) -> Option<bool> {
        if !*open {
            return None;
        }
        let ConfirmOptions { yes, no, tone, style } = options;
        let mut answer = None;
        let closed = self.dialog(title, true, DialogOptions { style, ..DialogOptions::DEFAULT }, |ui| {
            let new = ui.appears();
            if !text.is_empty() {
                ui.text(text, Style { w: Len::Fill, ..Style::DEFAULT });
            }
            ui.dialog_buttons(Style::DEFAULT, |ui| {
                if !no.is_empty() {
                    if ui.button(&no, Style::DEFAULT) {
                        answer = Some(false);
                    }
                    if new && tone == Tone::Danger {
                        ui.set_focus(ui.last_id());
                    }
                }
                if ui.button(&yes, Style { tone, ..Style::DEFAULT }) {
                    answer = Some(true);
                }
                if new && (tone != Tone::Danger || no.is_empty()) {
                    ui.set_focus(ui.last_id());
                }
            });
        });
        if closed.is_some() && answer.is_none() {
            answer = Some(false);
        }
        if answer.is_some() {
            *open = false;
            self.declare_again();
        }
        answer
    }

    /// A panel along an edge of the window, while `open`. `Some` when it should close: by Escape, a press next to it, pushing
    /// it back or [`Ui::close`] in it. One that isn't `modal` is only closed by the last two.
    /// ```ignore
    /// let how = SheetOptions::DEFAULT.from(Edge::Bottom);
    /// if ui.sheet("Settings", app.settings, how, |ui| ..).is_some() { app.settings = false }
    /// ```
    pub fn sheet(
        &mut self,
        title: &str,
        open: bool,
        options: SheetOptions,
        body: impl FnOnce(&mut Ui),
    ) -> Option<Closed> {
        if !open {
            return None;
        }
        let SheetOptions { from, modal, bare, drag, scroll, style } = options;
        let how = InDialog { bare, scroll, escape: modal, outside: modal };
        let (length, enter) = self.start_sheet(title, from, modal, how, style);
        body(self);
        let mut closed = self.end_inside(how, enter);
        if drag && self.pushed_out(from, length) && closed.is_none() {
            closed = Some(Closed::Pushed);
        }
        self.shut();
        closed
    }

    /// Gives how far the sheet goes into the window, and what [`Ui::end_inside`] needs.
    fn start_sheet(&mut self, title: &str, from: Edge, modal: bool, how: InDialog, mut style: Style) -> (f32, bool) {
        let inside = take_area_style(&mut style);
        if modal {
            self.shade(title);
        }
        let side = matches!(from, Edge::Left | Edge::Right);
        let reach = |far: Edge| if from == far { UNSET } else { 0.0 };
        let base = Style {
            key: format!("sheet {title}").into(),
            label: title.into(),
            role: Role::Dialog,
            place: Place::Window,
            modal,
            clip: true,
            max_w: self.size.x,
            max_h: self.size.y,
            radius: 0.0,
            w: if side { Len::Px(SHEET_WIDE) } else { Len::Fill },
            left: reach(Edge::Right),
            right: reach(Edge::Left),
            top: reach(Edge::Bottom),
            bottom: reach(Edge::Top),
            ..self.panel_style()
        };
        let n = self.start(held_in(self.dress(base, style), self.size)) as usize;
        let r = self.laid();
        let (x, y) = match from {
            Edge::Left => (-r.w, 0.0),
            Edge::Right => (r.w, 0.0),
            Edge::Top => (0.0, -r.h),
            Edge::Bottom => (0.0, r.h),
        };
        let out = Look { x, y, ..Look::DEFAULT };
        self.nodes[n].style.enter = out;
        self.nodes[n].style.exit = out;
        (if side { r.w } else { r.h }, self.start_inside(title, how, inside))
    }

    /// Moves the open node with the pointer toward the edge it came from, and says whether it's far or fast enough to go.
    pub(crate) fn pushed_out(&mut self, from: Edge, length: f32) -> bool {
        let ends = self.drag_ended();
        let total = self.drag_total();
        let back = if matches!(from, Edge::Left | Edge::Top) { -1.0 } else { 1.0 };
        let (total, grip, channel) = match from {
            Edge::Left | Edge::Right => (total.x, Grip::MoveX, Channel::MoveX),
            Edge::Top | Edge::Bottom => (total.y, Grip::MoveY, Channel::MoveY),
        };
        let way = total * back;
        if ends {
            let kept = self.nodes[self.here() as usize].kept as usize;
            let speed = self.kept[kept].channels.speed[channel as usize] * back;
            return way > length * SHEET_PART || (way > 0.0 && speed > SHEET_FAST);
        }
        if self.input.dragging && self.input.held == self.id() {
            self.drive_node(grip, way.max(0.0) * back);
        }
        false
    }
}

#[cfg(test)]
mod tests;
