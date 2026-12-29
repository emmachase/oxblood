//! What's painted over what. Painting goes through [`Ui::order`] forward and the pointer backward, so they always agree.

use crate::*;

impl Place {
    /// Above everything that isn't, wherever it's declared.
    pub fn floats(self) -> bool {
        todo!()
    }
}

/// Fills [`Ui::order`]: parents before what's inside, siblings by `z` and then by declaration, and floating nodes after
/// everything else. A float inside a float comes after it. One with a higher `z` comes after all others and theirs.
pub(crate) fn arrange(ui: &mut Ui) {
    todo!()
}
