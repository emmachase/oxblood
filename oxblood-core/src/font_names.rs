//! The family names written in a font file, read the same way on every system.
//!
//! A font has up to two. `Inter SemiBold` is of the family `Inter` to designers and browsers (number 16 in its table of
//! names), and one of its own to old Windows programs (number 1), where a family has only regular, bold and italics.

/// The names of the families in a TTF, OTF or TTC file, all of which are good for [`Style::font`](crate::Style::font).
/// The first is the one to take, usually: with it the weight chooses among the files of a family. Empty when it's no such
/// file.
pub fn font_families(file: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    for name in font_names(file).into_iter().flatten() {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The same for each font in the file.
pub fn font_names(file: &[u8]) -> Vec<Vec<String>> {
    // How many and where come after a version
    if be32(file, 0) != u32::from_be_bytes(*b"ttcf") {
        return vec![names_at(file, 0)];
    }
    let count = be32(file, 8).min(1000) as usize;
    (0..count).map(|i| names_at(file, be32(file, 12 + i * 4) as usize)).collect()
}

/// 0 behind the end, so that broken files need no care.
fn be16(file: &[u8], at: usize) -> u16 {
    file.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}

/// Each half is 0 where it's behind the end.
fn be32(file: &[u8], at: usize) -> u32 {
    u32::from(be16(file, at)) << 16 | u32::from(be16(file, at + 2))
}

/// The font whose list of tables is at `at`: its typographic family, if it has one, and the one for Windows.
fn names_at(file: &[u8], at: usize) -> Vec<String> {
    let mut table = 0;
    for i in 0..usize::from(be16(file, at + 4)) {
        if be32(file, at + 12 + i * 16) == u32::from_be_bytes(*b"name") {
            table = be32(file, at + 20 + i * 16) as usize;
        }
    }
    let mut out = Vec::new();
    if table == 0 {
        return out;
    }
    for which in [16, 1] {
        let name = name_in(file, table, which);
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Name number `which`, in English if there's a choice.
fn name_in(file: &[u8], table: usize, which: u16) -> String {
    let texts = table + usize::from(be16(file, table + 4));
    let mut best = 0;
    let mut found = (0, &[][..]);
    for i in 0..usize::from(be16(file, table + 2)) {
        let r = table + 6 + i * 12;
        if be16(file, r + 6) != which {
            continue;
        }
        let system = be16(file, r);
        // Windows in American English, Windows, Unicode, old Macs in English
        let good = match (system, be16(file, r + 4)) {
            (3, 0x409) => 4,
            (3, _) => 3,
            (0, _) => 2,
            (1, 0) => 1,
            _ => 0,
        };
        if good <= best {
            continue;
        }
        let from = texts + usize::from(be16(file, r + 10));
        let Some(bytes) = file.get(from..from + usize::from(be16(file, r + 8))) else { continue };
        best = good;
        found = (system, bytes);
    }
    let (system, bytes) = found;
    if system == 1 {
        // Only ASCII is the same there
        bytes.iter().map(|b| if b.is_ascii() { char::from(*b) } else { '?' }).collect()
    } else {
        let units = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes([b[0], b[1]]));
        char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
    }
}

#[cfg(test)]
mod tests;
