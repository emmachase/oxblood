use super::*;

#[test]
fn scrolling_is_told_apart_by_its_phases() {
    // An ordinary wheel
    assert_eq!(turned(false, 0, 0), Turned::Now(Phase::Notch));
    // Two fingers: they rest, begin, move, stop and leave
    assert_eq!(turned(true, 32, 0), Turned::Not);
    assert_eq!(turned(true, BEGAN, 0), Turned::Now(Phase::Moving));
    assert_eq!(turned(true, CHANGED, 0), Turned::Now(Phase::Moving));
    assert_eq!(turned(true, STATIONARY, 0), Turned::Now(Phase::Moving));
    assert_eq!(turned(true, ENDED, 0), Turned::Maybe);
    assert_eq!(turned(true, CANCELLED, 0), Turned::Maybe);
    // What comes after
    assert_eq!(turned(true, 0, BEGAN), Turned::Now(Phase::Coasting));
    assert_eq!(turned(true, 0, CHANGED), Turned::Now(Phase::Coasting));
    assert_eq!(turned(true, 0, ENDED), Turned::Now(Phase::Ended));
    // A mouse with a fine wheel
    assert_eq!(turned(true, 0, 0), Turned::Now(Phase::Moving));
}
