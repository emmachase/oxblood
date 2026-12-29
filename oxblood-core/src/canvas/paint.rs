//! Turns [`Mark`]s into the records of a [`Scene`].

use crate::*;

/// How far curves may be off, in pixels
pub(crate) const CURVE_OFF: f32 = 0.05;

/// Paints a range of [`Ui::marks`]. Point 0, 0 is where `base` says, and `inside` is the node inside its border, in pixels.
pub(crate) fn paint_marks(ui: &Ui, b: &mut Brush, first: u32, end: u32, base: Spot, inside: Rect) {
    todo!()
}

pub(crate) fn times(c: Corners, k: f32) -> Corners {
    todo!()
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StrokeLook {
    pub(crate) half: f32,
    pub(crate) cap: Cap,
    pub(crate) dash: f32,
    pub(crate) color: u32,
    pub(crate) gradient: u32,
}

/// Closer than this, points are one.
pub(crate) const SAME_POINT: f32 = 0.02;

impl Brush {
    /// A filled outline as curves in bands.
    pub(crate) fn outline(
        &mut self,
        pool: &MarkPool,
        s: Spot,
        ops: &[PathOp],
        map: PathMap,
        even_odd: bool,
        fill: Fill,
    ) {
        todo!()
    }
}

pub(crate) fn put_bands(b: &mut Brush, bands: &Bands) -> u32 {
    todo!()
}

/// One line of shaped text of a canvas.
#[derive(Clone, Debug)]
pub(crate) struct Label {
    pub(crate) key: u64,
    pub(crate) para: Para,
    pub(crate) used: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Labels {
    pub(crate) index: IdMap<u32>,
    pub(crate) items: Vec<Label>,
    pub(crate) font: String,
}

impl Labels {
    pub(crate) fn new() -> Labels {
        todo!()
    }
}

/// More than this many are looked through for ones that aren't used anymore
pub(crate) const LABELS_KEPT: u64 = 512;

impl Labels {
    pub(crate) fn tidy(&mut self, now: u64) {
        todo!()
    }

    pub(crate) fn find(
        &mut self,
        fonts: &dyn Fonts,
        text: &str,
        size: f32,
        weight: u32,
        italic: bool,
        now: u64,
    ) -> u32 {
        todo!()
    }
}
