//! Which font of a family fits best.

/// A font of a family. `width` is 0 for the usual one, less for narrow and more for wide ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontStyle {
    pub weight: f32,
    pub italic: bool,
    pub width: f32,
}

impl Default for FontStyle {
    fn default() -> Self {
        Self { weight: 400.0, italic: false, width: 0.0 }
    }
}

/// What AppKit has for `NSFont.Weight`, for 100, 200 and so on
const TRAITS: [f32; 9] = [-0.8, -0.6, -0.4, 0.0, 0.23, 0.3, 0.4, 0.56, 0.62];

/// Core Text's number for a weight, straight between the ones that have a name.
pub fn trait_of_weight(weight: f32) -> f32 {
    let w = weight.clamp(100.0, 900.0) / 100.0 - 1.0;
    let i = (w as usize).min(7);
    TRAITS[i] + (TRAITS[i + 1] - TRAITS[i]) * (w - i as f32)
}

pub fn weight_of_trait(x: f32) -> f32 {
    if x <= TRAITS[0] {
        return 100.0;
    }
    match (0..8).find(|i| x <= TRAITS[i + 1]) {
        Some(i) => (i as f32 + 1.0 + (x - TRAITS[i]) / (TRAITS[i + 1] - TRAITS[i])) * 100.0,
        None => 900.0,
    }
}

/// How far a style is from what's wanted, as CSS sees it: the width counts most, then the slant, then the weight. Bold
/// text rather gets bolder, light text lighter, and 400 and 500 stand in for each other first.
fn misfit(s: FontStyle, weight: f32, italic: bool) -> f32 {
    let off = (s.weight - weight).abs();
    let wrong = if weight > 500.0 {
        s.weight < weight
    } else if weight < 400.0 {
        s.weight > weight
    } else {
        s.weight > 500.0 || s.weight < weight
    };
    let far = if (400.0..=500.0).contains(&weight) && s.weight > 500.0 { 1000.0 } else { 0.0 };
    s.width.abs() * 100000.0
        + (if s.italic != italic { 10000.0 } else { 0.0 })
        + (if wrong { 1000.0 } else { 0.0 })
        + far
        + off
}

/// The place of the one that fits best, the first of several. 0 without any.
pub fn nearest_style(styles: impl IntoIterator<Item = FontStyle>, weight: f32, italic: bool) -> usize {
    let misfits = styles.into_iter().map(|s| misfit(s, weight, italic));
    misfits.enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |(i, _)| i)
}

/// The names of entry `i` of a file: what Core Text says, and what's written in the font it belongs to, if that's clear.
pub fn own_names(told: String, written: &[Vec<String>], i: usize, count: usize) -> Vec<String> {
    let mut out = vec![told];
    let font = match written {
        [only] => only,
        all if all.len() == count => &all[i],
        _ => return out,
    };
    for name in font {
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests;
