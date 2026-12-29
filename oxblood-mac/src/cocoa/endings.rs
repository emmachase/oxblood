//! Which files a dialog lets the user choose.

use oxblood_core::FileKind;

/// The endings of all kinds, each once. None when one of the kinds is any file.
pub fn endings_of(kinds: &[FileKind]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for kind in kinds {
        if kind.endings.is_empty() {
            return Vec::new();
        }
        for ending in &kind.endings {
            if ending == "*" {
                return Vec::new();
            }
            if !out.contains(&ending.as_str()) {
                out.push(ending);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
