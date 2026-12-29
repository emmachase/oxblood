//! Pictures in boxes: where they go, which part of them, and what's outside their edges.

use crate::*;

/// A picture and how it's shown.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    pub(crate) image: ImageId,
    /// In points, 0 when there's no such picture
    pub(crate) size: Vec2,
    pub(crate) fit: Fit,
    pub(crate) at: Vec2,
    pub(crate) beyond: Beyond,
    pub(crate) silhouette: bool,
    pub(crate) tint: Color,
    /// In pixels, empty when `fit` says it
    pub(crate) whole: Rect,
}

impl Shown {
    /// Where all of the picture would be when shown in `r`, which can be larger than `r`. In pixels.
    pub(crate) fn place(&self, r: Rect, k: f32) -> Rect {
        if !self.whole.is_empty() {
            return self.whole;
        }
        let contain = (r.w / self.size.x).min(r.h / self.size.y);
        let grow = match self.fit {
            Fit::Stretch => return r,
            Fit::Cover => (r.w / self.size.x).max(r.h / self.size.y),
            Fit::Contain => contain,
            Fit::Shrink => contain.min(k),
            Fit::None => k,
        };
        let w = self.size.x * grow;
        let h = self.size.y * grow;
        // As in CSS, 0.5 is in the middle whether it's too large or too small
        let x = (r.w - w) * self.at.x;
        let y = (r.h - h) * self.at.y;
        rect(r.x + if w < r.w { x.round() } else { x }, r.y + if h < r.h { y.round() } else { y }, w, h)
    }

    /// The part of `r` that has something of it.
    pub(crate) fn area(&self, r: Rect, k: f32) -> Rect {
        if self.beyond != Beyond::Clear {
            return r;
        }
        let some = r.intersect(self.place(r, k));
        // One that fills the box can come out a hair smaller
        let off = (some.x - r.x).max(some.y - r.y).max(r.right() - some.right()).max(r.bottom() - some.bottom());
        if off < 0.01 { r } else { some }
    }
}

/// Whether something of `area` lies where the round corners of `r` cut.
fn meets_corners(area: Rect, r: Rect, c: Corners) -> bool {
    let (l, t) = (area.x - r.x, area.y - r.y);
    let (e, b) = (r.right() - area.right(), r.bottom() - area.bottom());
    l.max(t) < c.tl || e.max(t) < c.tr || e.max(b) < c.br || l.max(b) < c.bl
}

impl Brush {
    /// Paints it in the box `r`, in pixels. With a `spill` its edges go on that far outside, for a blur that shouldn't
    /// fade there.
    pub(crate) fn picture(&mut self, s: Spot, r: Rect, radii: Corners, p: Shown, spill: f32) {
        if p.size.x <= 0.0 || p.size.y <= 0.0 || r.is_empty() {
            return;
        }
        let whole = p.place(r, s.k);
        let mut area = p.area(r, s.k);
        if area.is_empty() || whole.is_empty() {
            return;
        }
        let mut beyond = p.beyond;
        if beyond == Beyond::Clear && area == r {
            // Its edge is the one of the box, which is smoothed already
            if r.intersect(whole) != r {
                beyond = Beyond::Clamp;
            }
        } else if beyond == Beyond::Clear && meets_corners(area, r, radii) {
            area = r;
        }
        if spill > 0.0 {
            area = area.inset(0.0 - spill);
            if beyond == Beyond::Clear {
                beyond = Beyond::Clamp;
            }
        }
        let radii = if area == r { radii } else { Corners::DEFAULT };
        let mut q = self.boxed(s, area, BoxLook { radii, ..BoxLook::DEFAULT });
        if q.rect.is_empty() {
            return;
        }
        q.shape = Shape::Image;
        q.b = p.image.n;
        q.c = self.put([
            (q.rect.x - whole.x) / whole.w,
            (q.rect.y - whole.y) / whole.h,
            q.rect.w / whole.w,
            q.rect.h / whole.h,
        ]);
        q.color = p.tint.alpha(s.opacity).pack();
        let mode = match beyond {
            Beyond::Clear => 0,
            Beyond::Clamp => 2,
            Beyond::Repeat => 4,
            Beyond::Mirror => 6,
        };
        q.flags = mode | if p.silhouette { 8 } else { 0 };
        self.put_quad(q);
    }
}
