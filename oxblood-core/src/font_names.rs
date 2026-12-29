//! The family names written in a font file, read the same way on every system.
//!
//! A font has up to two. `Inter SemiBold` is of the family `Inter` to designers and browsers (number 16 in its table of
//! names), and one of its own to old Windows programs (number 1), where a family has only regular, bold and italics.

use crate::*;

/// The names of the families in a TTF, OTF or TTC file, all of which are good for [`Style::font`]. The first is the one to
/// take, usually: with it the weight chooses among the files of a family. Empty when it's no such file.
pub fn font_families(file: &[u8]) -> Vec<String> {
    todo!()
}

/// The same for each font in the file.
pub fn font_names(file: &[u8]) -> Vec<Vec<String>> {
    todo!()
}
