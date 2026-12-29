//! What an app asks the system for without an answer. With one it's [`Ui::ask`].

use crate::*;

impl Ui {
    /// Opens a web or mail address with the user's browser or mail program:
    /// `if ui.button("Help", style()) { ui.open_url(HELP); }`.
    /// Anything else could start a program, so nothing happens and it's false.
    pub fn open_url(&mut self, url: &str) -> bool {
        let safe = is_web_address(url);
        if safe {
            self.requests.push(Request::OpenUrl(url.into()));
        }
        safe
    }

    /// Changes the window's title, which the taskbar shows too. Say it when it changes, not in every frame.
    pub fn set_title(&mut self, title: &str) {
        self.requests.push(Request::Title(title.into()));
    }
}

/// `https`, `http` or `mailto`, the only ones that [`Ui::open_url`] takes.
pub fn is_web_address(url: &str) -> bool {
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|start| url.get(..start.len()).is_some_and(|s| s.eq_ignore_ascii_case(start)))
}

#[cfg(test)]
mod tests;
