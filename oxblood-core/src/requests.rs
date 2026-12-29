//! What an app asks the system for without an answer. With one it's [`Ui::ask`].

use crate::*;

impl Ui {
    /// Opens a web or mail address with the user's browser or mail program: `if ui.button("Help") { ui.open_url(HELP) }`.
    /// Anything else could start a program, so nothing happens and it's false.
    pub fn open_url(&mut self, url: &str) -> bool {
        todo!()
    }

    /// Changes the window's title, which the taskbar shows too. Say it when it changes, not in every frame.
    pub fn set_title(&mut self, title: &str) {
        todo!()
    }
}

/// `https`, `http` or `mailto`, the only ones that [`Ui::open_url`] takes.
pub fn is_web_address(url: &str) -> bool {
    todo!()
}
