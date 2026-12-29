//! `TextSpec::features`: names of features and axes with an optional number, as in CSS.

/// One entry: an axis if the font has one of that name, otherwise a feature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub tag: u32,
    pub value: f32,
}

/// Reads `"tnum, ss01, liga 0, wdth 90"`. Quotes around names, `on` and `off` work too, as copied from CSS.
/// What makes no sense is left out. Of the same name twice the last counts.
pub fn parse_settings(text: &str) -> Vec<Setting> {
    let mut out: Vec<Setting> = Vec::new();
    for part in text.split(',') {
        let mut words = part.split_whitespace();
        let Some(tag) = words.next().and_then(tag_of) else { continue };
        let Some(value) = words.next().map_or(Some(1.0), value_of) else { continue };
        if words.next().is_some() {
            continue;
        }
        out.retain(|s| s.tag != tag);
        out.push(Setting { tag, value });
    }
    out
}

/// Four letters as a number, the first in the lowest byte.
fn tag_of(word: &str) -> Option<u32> {
    let name = match *word.as_bytes() {
        [a, b, c, d] => [a, b, c, d],
        [open @ (b'"' | b'\''), a, b, c, d, close] if open == close => [a, b, c, d],
        _ => return None,
    };
    Some(u32::from_le_bytes(name))
}

fn value_of(word: &str) -> Option<f32> {
    match word {
        "on" => Some(1.0),
        "off" => Some(0.0),
        number => number.parse().ok(),
    }
}

#[cfg(test)]
mod tests;
