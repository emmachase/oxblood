//! `TextSpec::features`: names of features and axes with an optional number, as in CSS.

/// One entry of `TextSpec::features`: an axis if the font has one of that name, otherwise a feature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    /// Four letters as a number like in fonts, the first in the highest byte
    pub tag: u32,
    pub value: f32,
}

pub const WEIGHT_AXIS: u32 = u32::from_be_bytes(*b"wght");
pub const OPTICAL_AXIS: u32 = u32::from_be_bytes(*b"opsz");

/// Reads `"tnum, ss01, liga 0, wdth 90"`. Quotes around names, `on` and `off` work too, as copied from CSS.
/// What makes no sense is left out. Of the same name twice the last counts.
pub fn parse_settings(text: &str) -> Vec<Setting> {
    let mut out: Vec<Setting> = Vec::new();
    for setting in text.split(',').filter_map(parse_setting) {
        out.retain(|s| s.tag != setting.tag);
        out.push(setting);
    }
    out
}

fn parse_setting(part: &str) -> Option<Setting> {
    let mut words = part.split_whitespace();
    let tag = tag_of(words.next()?)?;
    let value = words.next().map_or(Some(1.0), value_of)?;
    words.next().is_none().then_some(Setting { tag, value })
}

fn tag_of(word: &str) -> Option<u32> {
    let name = match word.as_bytes() {
        [first @ (b'"' | b'\''), name @ .., last] if first == last && name.len() == 4 => name,
        name => name,
    };
    name.try_into().ok().map(u32::from_be_bytes)
}

fn value_of(word: &str) -> Option<f32> {
    match word {
        "on" => Some(1.0),
        "off" => Some(0.0),
        number => number.parse().ok(),
    }
}

pub fn tag_text(tag: u32) -> String {
    String::from_utf8_lossy(&tag.to_be_bytes()).into_owned()
}

#[cfg(test)]
mod tests;
