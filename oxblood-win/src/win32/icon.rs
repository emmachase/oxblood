//! The icon of a window, in its title bar, the taskbar and Alt+Tab. Without one it has the program's.

use super::Window;
use super::desk::OwnIcon;
use super::sys::{DefWindowProcW, GetDpiForWindow, GetSystemMetricsForDpi, HIcon, Hwnd, WM_GETICON, WM_SETICON};

/// Pixels of an icon, straight RGBA, 4 bytes each. Next to the clock Windows wants 16 by 16 at 100%.
#[derive(Clone, Debug, Default)]
pub struct Icon {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// The numbers of the small and the large one in messages, and their widths: SM_CXSMICON and SM_CXICON
const KINDS: [(usize, i32); 2] = [(0, 49), (1, 11)];

impl Window {
    /// The same picture in one or more sizes. Windows wants 16 and 32 pixels at 100%, and scales the next larger one.
    pub fn icon(&self, icons: &[Icon]) {
        let dpi = GetDpiForWindow(self.handle());
        for (kind, width) in KINDS {
            let Some(best) = best_icon(icons, GetSystemMetricsForDpi(width, dpi) as u32) else { return };
            if let Some(made) = OwnIcon::new(best) {
                // The window gives it back when it's destroyed
                self.call(move |pane| drop(swap_icon(pane.window(), kind, made)));
            }
        }
    }
}

/// Gives a window an icon and returns the one it had.
fn swap_icon(window: Hwnd, kind: usize, icon: OwnIcon) -> Option<OwnIcon> {
    // SAFETY: an icon's handle isn't an address
    let old = unsafe { DefWindowProcW(window, WM_SETICON, kind, icon.into_raw().0) };
    OwnIcon::from_raw(HIcon(old))
}

/// The smallest that's large enough, or the largest.
fn best_icon(icons: &[Icon], size: u32) -> Option<&Icon> {
    icons.iter().reduce(|best, icon| {
        let better = if best.w < size { icon.w > best.w } else { icon.w >= size && icon.w < best.w };
        if better { icon } else { best }
    })
}

/// Gives back those of a window that goes. The program's own don't count here.
pub(super) fn free_icons(window: Hwnd) {
    for (kind, _) in KINDS {
        // SAFETY: only numbers
        let icon = unsafe { DefWindowProcW(window, WM_GETICON, kind, 0) };
        drop(OwnIcon::from_raw(HIcon(icon)));
    }
}

#[cfg(test)]
mod tests;
