//! Wheels and touchpads.

use oxblood_core::Phase;

/// Points for a line of a wheel, as browsers have it: 3 lines are 100
pub const LINE: f32 = 33.333332;

/// How long after the fingers left a touchpad it can begin to coast, in seconds. macOS sends that as gestures of its own
/// and doesn't say beforehand whether there will be one.
pub const MAY_COAST: f64 = 0.06;

// NSEventPhase
const BEGAN: u64 = 1;
const STATIONARY: u64 = 2;
const CHANGED: u64 = 4;
const ENDED: u64 = 8;
const CANCELLED: u64 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    /// Tell the tree with this phase
    Now(Phase),
    /// The fingers are gone. That's the end, unless it coasts before [`MAY_COAST`] is over.
    Maybe,
    /// Nothing moved
    Not,
}

/// Whether the fingers left, by `NSEvent.phase`.
pub fn is_over(phase: u64) -> bool {
    phase & (ENDED | CANCELLED) != 0
}

/// What a scroll event means. `phase` is about the fingers, `momentum` about what comes after them.
pub fn turned(precise: bool, phase: u64, momentum: u64) -> Turned {
    if !precise {
        Turned::Now(Phase::Notch)
    } else if is_over(momentum) {
        Turned::Now(Phase::Ended)
    } else if momentum != 0 {
        Turned::Now(Phase::Coasting)
    } else if is_over(phase) {
        Turned::Maybe
    } else if phase == 0 || phase & (BEGAN | STATIONARY | CHANGED) != 0 {
        // Wheels with fine steps have no phases
        Turned::Now(Phase::Moving)
    } else {
        Turned::Not
    }
}

/// A line away from the hand makes things a tenth larger.
pub fn pinch_scale(lines: f32) -> f32 {
    1.1f32.powf(lines)
}

#[cfg(test)]
mod tests;
