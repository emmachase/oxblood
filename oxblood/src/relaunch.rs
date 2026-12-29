//! Starting the program again: `if ox::relaunch(&["--updated"], false) == ox::Relaunch::Started { win.close() }`.

use crate::{drive, platform};

/// What became of [`relaunch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relaunch {
    /// It runs, so this one should end
    Started,
    /// The user said no when the system asked
    Refused,
    Failed,
}

/// Starts the program's file again, with these arguments and in the same folder: for apps that put a new version in its
/// place, or need more rights for something. A new one has the rights of this one, or with `elevated` those of an
/// administrator, for which Windows asks the user and this waits. Linux has no way for that, so it's `Failed`.
///
/// When it's `Started`, end this one soon. If the app calls [`Window::single`](crate::Window::single), the new one waits
/// there until this one is gone, up to 10 seconds, instead of handing its arguments over and ending.
///
/// A driven app starts nothing, so it's `Refused` there.
pub fn relaunch(arguments: &[&str], elevated: bool) -> Relaunch {
    if drive::is_asked_for() { Relaunch::Refused } else { platform::relaunch(arguments, elevated) }
}

/// Whether the program has the rights of an administrator, or is root.
pub fn is_elevated() -> bool {
    platform::is_elevated()
}
