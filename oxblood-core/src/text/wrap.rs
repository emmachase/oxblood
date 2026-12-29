//! Shaping a text once, finding where it may be broken, and breaking it. The rules are the ones of UAX #14 that matter
//! in an interface: at spaces, after hyphens, and around Chinese, Japanese and Korean characters.

use crate::*;

/// How much wider than the box a line may be, so that rounding never breaks a text in the box made for it.
pub(crate) const WRAP_SLACK: f32 = 0.02;

/// How many bytes the newline at `at` has, 0 when there's none.
#[inline]
pub(crate) fn newline_len(b: &[u8], at: usize) -> usize {
    todo!()
}

/// Fills in everything about `p` that doesn't depend on a width. `parts` have a style of their own.
pub(crate) fn shape_para(fonts: &dyn Fonts, p: &mut Para, parts: &[TextPart]) {
    todo!()
}

/// Adds `spacing` after every cluster.
pub(crate) fn space_out(s: &mut Shaped, spacing: f32) {
    todo!()
}

#[inline]
pub(crate) fn is_break_space(c: u32) -> bool {
    todo!()
}

/// Characters of Chinese, Japanese and Korean, which may be broken between.
pub(crate) fn is_cjk(c: u32) -> bool {
    todo!()
}

/// Doesn't go to the start of a line: closing brackets, punctuation, small kana.
pub(crate) fn no_line_start(c: u32) -> bool {
    todo!()
}

/// Doesn't go to the end of a line: opening brackets.
pub(crate) fn no_line_end(c: u32) -> bool {
    todo!()
}

/// Whether a line may end between `b` and `c`, with `a` before them. None is a space.
#[inline]
pub(crate) fn may_break(a: u32, b: u32, c: u32) -> bool {
    todo!()
}

/// Breaks the text into lines and places them.
pub(crate) fn wrap_para(fonts: &dyn Fonts, p: &mut Para, fit: ParaFit) {
    todo!()
}
