use super::*;

fn push16(b: &mut Vec<u8>, n: usize) {
    b.extend((n as u16).to_be_bytes());
}

fn push32(b: &mut Vec<u8>, n: usize) {
    b.extend((n as u32).to_be_bytes());
}

/// A font with nothing but names: system, language, number and text. `base` is where it will be in the file.
fn only_names(base: usize, names: &[(usize, usize, usize, &str)]) -> Vec<u8> {
    let mut b = Vec::new();
    push32(&mut b, 0x10000);
    push16(&mut b, 1);
    for _ in 0..3 {
        push16(&mut b, 0);
    }
    push32(&mut b, 0x6e616d65);
    push32(&mut b, 0);
    push32(&mut b, base + 28);
    push32(&mut b, 0);
    push16(&mut b, 0);
    push16(&mut b, names.len());
    push16(&mut b, 6 + names.len() * 12);
    let mut texts = Vec::new();
    for &(system, language, number, text) in names {
        let from = texts.len();
        if system == 1 {
            texts.extend(text.as_bytes());
        } else {
            texts.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
        }
        push16(&mut b, system);
        push16(&mut b, 1);
        push16(&mut b, language);
        push16(&mut b, number);
        push16(&mut b, texts.len() - from);
        push16(&mut b, from);
    }
    b.extend(texts);
    b
}

#[test]
fn a_fonts_families_the_typographic_one_first() {
    let file = only_names(
        0,
        &[
            (1, 0, 1, "Old Mac"),
            (3, 0x407, 1, "Möwe Halbfett"),
            (3, 0x409, 1, "Gull SemiBold"),
            (3, 0x409, 2, "Regular"),
            (3, 0x409, 16, "Gull"),
        ],
    );
    assert_eq!(font_families(&file), ["Gull", "Gull SemiBold"]);
    // Any language before none, and once when both are the same
    assert_eq!(font_families(&only_names(0, &[(3, 0x407, 1, "Möwe"), (3, 0x407, 16, "Möwe")])), ["Möwe"]);
    assert_eq!(font_families(&only_names(0, &[(1, 0, 1, "Old Mac")])), ["Old Mac"]);
}

#[test]
fn a_file_with_several_fonts_and_files_that_arent_fonts() {
    let first = only_names(20, &[(3, 0x409, 1, "One")]);
    let second = only_names(20 + first.len(), &[(3, 0x409, 1, "Two"), (3, 0x409, 16, "One")]);
    let mut file = Vec::new();
    push32(&mut file, 0x74746366);
    push32(&mut file, 0x10000);
    push32(&mut file, 2);
    push32(&mut file, 20);
    push32(&mut file, 20 + first.len());
    file.extend(first);
    file.extend(second);
    assert_eq!(font_names(&file), [vec!["One"], vec!["One", "Two"]]);
    assert_eq!(font_families(&file), ["One", "Two"]);
    assert!(font_families(&[]).is_empty() && font_families(&[1, 2, 3]).is_empty());
    // Cut off anywhere it's still no crash
    for n in 0..file.len() {
        font_families(&file[..n]);
    }
}
