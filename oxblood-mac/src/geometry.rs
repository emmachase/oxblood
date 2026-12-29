//! Places and rectangles as AppKit, Core Graphics and Core Text have them. y goes up.

/// CGPoint, CGSize and NSPoint
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub(crate) struct Pair {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// CGRect and NSRect
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub(crate) struct Bounds {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
}

const _: () = assert!(size_of::<Pair>() == 16 && size_of::<Bounds>() == 32);
