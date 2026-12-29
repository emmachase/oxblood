//! How far something is, or that it's still going on.

use crate::*;

/// `part` between 0 and 1, and 0 when it isn't a number.
fn known_part(part: f32) -> f32 {
    if part.is_nan() { 0.0 } else { part.clamp(0.0, 1.0) }
}

impl Ui {
    /// A bar that's filled up to `part`, 0 to 1: `ui.progress("Download", app.loaded / app.total, style())`. It moves there
    /// by itself.
    pub fn progress(&mut self, label: &str, part: f32, style: Style) {
        let to = known_part(part);
        let fill = self.start_bar(label, style);
        self.tell_part(to);
        self.block(Style { w: Len::Share(to), radius: 999.0, bg: fill, ..Style::DEFAULT });
        self.block(Style { w: Len::Share(1.0 - to), ..Style::DEFAULT });
        self.shut();
    }

    /// A bar for when nobody knows how far it is: a piece of it runs from one end to the other.
    pub fn progress_busy(&mut self, label: &str, style: Style) {
        let fill = self.start_bar(label, style);
        self.describe(Meaning { busy: true, ..Meaning::DEFAULT });
        if self.reduced_motion {
            // Something that breathes in place instead
            let faint = 0.35 + 0.65 * self.pulse(2.4, 15.0);
            self.block(Style { w: Len::Fill, radius: 999.0, bg: fill, opacity: faint, ..Style::DEFAULT });
        } else {
            // Its ends run at different speeds, so it gets longer on the way
            let at = self.cycle(1.6, 0.0);
            let from = (at * 1.6 - 0.6).clamp(0.0, 1.0);
            let to = (at * 1.6).clamp(0.0, 1.0);
            // Drawn and not laid out, because boxes stand on whole pixels
            self.canvas(all_of_it(), |p| {
                let left = p.size.x * soft(from);
                let area = rect(left, 0.0, p.size.x * soft(to) - left, p.size.y);
                p.rect(area, Ink { radius: p.size.y * 0.5, color: fill, snap: false, ..Ink::DEFAULT });
            });
        }
        self.shut();
    }

    /// The same as [`Ui::progress`] as a ring, as high as a control: `ui.progress_ring("Battery", 0.8, style().w(48.0))`
    pub fn progress_ring(&mut self, label: &str, part: f32, style: Style) {
        let to = known_part(part);
        let t = self.theme;
        let fill = t.of(if style.tone == Tone::Plain { Tone::Accent } else { style.tone });
        let base = ring_style(label, &style, t.height(self.text_size(style.size)));
        let s = self.dress(base, style);
        self.start(s);
        self.tell_part(to);
        let at = self.animate("part", to, SMOOTH);
        self.canvas(all_of_it(), |p| {
            let (middle, radius, width) = ring_in(p.size);
            p.circle(middle, radius, Ink { color: t.muted.alpha(0.25), width, ..Ink::DEFAULT });
            if at > 0.0 {
                p.arc(middle, radius, -0.25, at, Ink { color: fill, width, cap: Cap::Round, ..Ink::DEFAULT });
            }
        });
        self.shut();
    }

    /// Something is going on: a turning arc, a little larger than the text. In a button: `ui.spinner("Saving", style())`
    /// instead of its icon.
    pub fn spinner(&mut self, label: &str, style: Style) {
        let ink = if style.tone == Tone::Plain { NO_COLOR } else { self.theme.of(style.tone) };
        let base = ring_style(label, &style, (self.text_size(style.size) * 1.25).round());
        let s = self.dress(base, style);
        self.start(s);
        self.describe(Meaning { busy: true, ..Meaning::DEFAULT });
        // With reduced motion it only breathes
        let (turn, long, opacity) = if self.reduced_motion {
            (0.0, 0.75, 0.4 + 0.6 * self.pulse(2.4, 15.0))
        } else {
            (self.cycle(0.9, 0.0), 0.25 + 0.4 * self.pulse(1.8, 0.0), 1.0)
        };
        self.canvas(Style { opacity, motion: Motion::None, ..all_of_it() }, |p| {
            let (middle, radius, width) = ring_in(p.size);
            p.arc(middle, radius, turn, long, Ink { color: ink, width, cap: Cap::Round, ..Ink::DEFAULT });
        });
        self.shut();
    }

    /// Opens the track of a bar and gives the color to fill it with.
    fn start_bar(&mut self, label: &str, style: Style) -> Color {
        let t = self.theme;
        let fill = t.of(if style.tone == Tone::Plain { Tone::Accent } else { style.tone });
        let h = (self.text_size(style.size) * 0.4).round().max(4.0);
        let base = Style {
            key: label.into(),
            label: label.into(),
            role: Role::Progress,
            flow: Flow::Row,
            w: Len::Fill,
            min_w: h * 8.0,
            h: Len::Px(h),
            radius: 999.0,
            clip: true,
            bg: t.muted.alpha(0.25),
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        self.start(s);
        fill
    }

    fn tell_part(&mut self, part: f32) {
        self.describe(Meaning {
            value: format!("{}%", (part * 100.0).round() as u32).into(),
            now: part,
            min: 0.0,
            max: 1.0,
            ..Meaning::DEFAULT
        });
    }

    /// Holds the place of something that's still loading, a box that breathes: `ui.skeleton(style().w(120.0))`. It's as high
    /// as a line of text unless you say otherwise.
    pub fn skeleton(&mut self, style: Style) {
        let t = self.theme;
        let base = Style {
            role: Role::Progress,
            w: Len::Fill,
            h: Len::Px(self.text_size(style.size).round()),
            radius: t.radius * 0.5,
            bg: t.text.alpha(0.12),
            ..Style::DEFAULT
        };
        let s = self.dress(base, style);
        let n = self.start(s);
        self.describe(Meaning { busy: true, ..Meaning::DEFAULT });
        if !self.reduced_motion {
            let breath = 0.5 + 0.5 * self.pulse(1.8, 20.0);
            self.nodes[n as usize].style.opacity *= breath;
        }
        self.shut();
    }
}

/// The style of a canvas that fills the widget it's a part of.
fn all_of_it() -> Style {
    Style { w: Len::Fill, h: Len::Fill, role: Role::Group, ..Style::DEFAULT }
}

fn ring_style(label: &str, own: &Style, usual: f32) -> Style {
    let side = Len::Px(own_side(own).unwrap_or(usual));
    Style { key: label.into(), label: label.into(), role: Role::Progress, w: side, h: side, ..Style::DEFAULT }
}

/// The side of something square when the app said how wide or high it is.
pub(crate) fn own_side(own: &Style) -> Option<f32> {
    match (own.w, own.h) {
        (Len::Px(side), _) | (_, Len::Px(side)) => Some(side),
        _ => None,
    }
}

/// The middle, radius and width of a ring that just fits.
pub(crate) fn ring_in(size: Vec2) -> (Vec2, f32, f32) {
    let side = size.x.min(size.y);
    let width = (side * 0.11).max(1.75);
    (vec2(size.x * 0.5, size.y * 0.5), ((side - width) * 0.5).max(0.0), width)
}

/// Slow at both ends
fn soft(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}
