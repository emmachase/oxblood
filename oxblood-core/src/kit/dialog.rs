//! Dialogs, questions and sheets. While a modal one is open nothing else can be used, Tab stays in it, and the focus
//! goes back to where it was afterwards.
//!
//! The app says whether it's open and hears when the user closes it, like with [`Ui::popover`]:
//! ```ignore
//! if (ui.dialog("Edit name", app.editing) { ui =>
//!     let _ = ui.text_field("Name", mut app.name)
//!     ui.dialog_buttons { ui =>
//!         if ui.button("Cancel") { ui.close() }
//!         if ui.button("Save", tone: .Accent) || ui.enter_pressed() {
//!             save(mut app)
//!             ui.close()
//!         }
//!     }
//! }) is .Some(_) { app.editing = false }
//! if ui.confirm("Delete it?", "It can't be brought back.", mut app.asking, yes: "Delete", tone: .Danger) is .Some(true) { .. }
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
        /// so `h: .Fill` works in it: a toolbar over a list that scrolls by itself, or columns that do.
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
        /// `.Danger` makes the answer red, and Enter doesn't give it by accident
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

impl Ui {
    /// A box in the middle of the window, while `open`. `.Some` when it should close: by Escape or [`Ui::close`] in it. What
    /// doesn't fit scrolls, unless `scroll` is false.
    pub fn dialog(
        &mut self,
        title: &str,
        open: bool,
        options: DialogOptions,
        body: impl FnOnce(&mut Ui),
    ) -> Option<Closed> {
        todo!()
    }
}

/// How the inside of a dialog or sheet works.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InDialog {
    pub(crate) bare: bool,
    pub(crate) scroll: bool,
    pub(crate) escape: bool,
    pub(crate) outside: bool,
}

impl Ui {
    /// The row of buttons at the end of a dialog.
    pub fn dialog_buttons(&mut self, style: Style, body: impl FnOnce(&mut Ui)) {
        todo!()
    }

    /// Enter, wherever the focus is in the dialog around, unless it's on a button or something else that Enter is for. For
    /// the button that stands for it: `if ui.button("Save") || ui.enter_pressed() { .. }`
    pub fn enter_pressed(&mut self) -> bool {
        todo!()
    }

    /// Asks something, while `open`. The answer comes once, and Escape is no. Enter gives the answer that has the focus,
    /// which is `yes` unless that's dangerous.
    /// ```ignore
    /// if ui.confirm("Delete it?", "It can't be brought back.", mut app.asking, yes: "Delete", tone: .Danger) is .Some(true) { .. }
    /// ```
    pub fn confirm(&mut self, title: &str, text: &str, open: &mut bool, options: ConfirmOptions) -> Option<bool> {
        todo!()
    }

    /// A panel along an edge of the window, while `open`. `.Some` when it should close: by Escape, a press next to it, pushing
    /// it back or [`Ui::close`] in it. One that isn't `modal` is only closed by the last two.
    /// ```ignore
    /// if (ui.sheet("Settings", app.settings, from: .Bottom) { ui => .. }) is .Some(_) { app.settings = false }
    /// ```
    pub fn sheet(
        &mut self,
        title: &str,
        open: bool,
        options: SheetOptions,
        body: impl FnOnce(&mut Ui),
    ) -> Option<Closed> {
        todo!()
    }

    /// Moves the open node with the pointer toward the edge it came from, and says whether it's far or fast enough to go.
    pub(crate) fn pushed_out(&mut self, from: Edge, length: f32) -> bool {
        todo!()
    }
}
