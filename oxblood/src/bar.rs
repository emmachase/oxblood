//! The parts of an app's own title bar.

use oxblood_core::{BAR, BAR_CLOSE, BAR_MAXIMIZE, BAR_MINIMIZE, Rect, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPart {
    Bar,
    Minimize,
    Maximize,
    Close,
    /// Something of the app's that lies on it
    Inside,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BarArea {
    pub(crate) part: BarPart,
    pub(crate) rect: Rect,
}

/// In the order they are painted.
pub(crate) fn bar_areas(ui: &Ui) -> Vec<BarArea> {
    let mut areas = Vec::new();
    let mut bar = Rect::default();
    for node in &ui.nodes {
        let rect = ui.kept[node.kept as usize].visible;
        let part = match node.style.key.as_str() {
            BAR => {
                bar = rect;
                BarPart::Bar
            }
            BAR_MINIMIZE => BarPart::Minimize,
            BAR_MAXIMIZE => BarPart::Maximize,
            BAR_CLOSE => BarPart::Close,
            _ if (node.style.pressable || node.style.focusable) && !rect.intersect(bar).is_empty() => BarPart::Inside,
            _ => continue,
        };
        if !rect.is_empty() {
            areas.push(BarArea { part, rect });
        }
    }
    areas
}

/// The innermost part at a point. The bar comes before what lies on it.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn bar_part_at(areas: &[BarArea], at: oxblood_core::Vec2) -> Option<BarPart> {
    areas.iter().rev().find(|area| area.rect.contains(at)).map(|area| area.part)
}
