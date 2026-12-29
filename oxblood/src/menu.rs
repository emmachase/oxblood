//! A menu for [`Question::Menu`](crate::Question::Menu) on systems that have none of their own, like Wayland: the
//! core's, at the pointer. It can't be bigger than the window.

use oxblood_core::{Answer, Place, Popover, Ui, Vec2, style};

/// Declares it at `at`, after everything else in the window. The answer comes when it closes.
pub(crate) fn drawn_menu(ui: &mut Ui, items: &[String], at: Vec2) -> Option<Answer> {
    let mut chosen = None;
    // A box of its own, so nothing of the app's has the same name
    ui.start(style().key("system menu").place(Place::Absolute).left(0.0).top(0.0).w(0.0).h(0.0));
    let closed = ui.menu(true, Popover::DEFAULT.style(style().left(at.x).top(at.y)), |ui| {
        for (i, item) in items.iter().enumerate() {
            if item.is_empty() {
                ui.menu_line();
            } else if ui.menu_item(&item_label(item), Default::default()) {
                chosen = Some(i as u32);
            }
        }
    });
    ui.shut();
    match (chosen, closed) {
        (Some(n), _) => Some(Answer::Item(n)),
        (None, Some(_)) => Some(Answer::Cancelled),
        (None, None) => None,
    }
}

/// A `&` marks the key of an item, and two are one. The core finds items by their first letters instead.
fn item_label(item: &str) -> String {
    item.replace("&&", "\0").replace('&', "").replace('\0', "&")
}

#[cfg(test)]
mod tests;
