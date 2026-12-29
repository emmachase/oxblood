//! The small part of regular expressions that finding names needs: `.` `*` `+` `?` `[a-z]` `\d` `\w` `\s` `^` `$` `|`.

/// What's wrong with a pattern.
pub fn pattern_fault(pattern: &str) -> Option<&'static str> {
    let p = pattern.as_bytes();
    let mut at = 0;
    while at < p.len() {
        match p[at] {
            b'(' | b')' | b'{' => return Some("groups and counts aren't supported, write a|b"),
            b'\\' if at + 1 == p.len() => return Some("nothing after the last \\"),
            b'[' if set_end(p, at) == p.len() + 1 => return Some("[ without ]"),
            _ => at = atom_end(p, at),
        }
    }
    None
}

/// Whether some part of `text` fits. `/save/i` ignores case.
pub fn pattern_fits(pattern: &str, text: &str, any_case: bool) -> bool {
    if any_case {
        return any_branch_fits(pattern.to_ascii_lowercase().as_bytes(), text.to_ascii_lowercase().as_bytes());
    }
    any_branch_fits(pattern.as_bytes(), text.as_bytes())
}

fn any_branch_fits(p: &[u8], t: &[u8]) -> bool {
    let mut from = 0;
    loop {
        let to = branch_end(p, from);
        if branch_fits(&p[from..to], t) {
            return true;
        }
        if to >= p.len() {
            return false;
        }
        from = to + 1;
    }
}

fn branch_end(p: &[u8], from: usize) -> usize {
    let mut at = from;
    while at < p.len() && p[at] != b'|' {
        at = atom_end(p, at);
    }
    at.min(p.len())
}

fn branch_fits(p: &[u8], t: &[u8]) -> bool {
    match p {
        [b'^', rest @ ..] => fits_here(rest, t),
        _ => (0..=t.len()).any(|start| fits_here(p, &t[start..])),
    }
}

/// Just past the `]`, or past the end plus one when there's none.
fn set_end(p: &[u8], at: usize) -> usize {
    // A ] right at the start stands for itself
    let mut i = if p.get(at + 1) == Some(&b'^') { at + 3 } else { at + 2 };
    while i < p.len() && p[i] != b']' {
        i += 1;
    }
    if i < p.len() { i + 1 } else { p.len() + 1 }
}

fn atom_end(p: &[u8], at: usize) -> usize {
    match p[at] {
        b'\\' => at + 2,
        b'[' => set_end(p, at),
        _ => at + 1,
    }
}

fn fits_here(p: &[u8], t: &[u8]) -> bool {
    if p.is_empty() {
        return true;
    }
    if p == b"$" {
        return t.is_empty();
    }
    let (atom, rest) = p.split_at(atom_end(p, 0));
    let (least, most) = match rest.first() {
        Some(b'*') => (0, t.len()),
        Some(b'+') => (1, t.len()),
        Some(b'?') => (0, 1),
        _ => return !t.is_empty() && atom_fits(atom, t[0]) && fits_here(rest, &t[1..]),
    };
    let count = t.iter().take(most).take_while(|c| atom_fits(atom, **c)).count();
    (least..=count).rev().any(|n| fits_here(&rest[1..], &t[n..]))
}

fn atom_fits(atom: &[u8], c: u8) -> bool {
    match atom {
        b"." => true,
        [b'\\', class, ..] => class_fits(*class, c),
        [b'[', set @ .., _] => {
            let (not, mut set) = match set {
                [b'^', rest @ ..] => (true, rest),
                _ => (false, set),
            };
            let mut found = false;
            loop {
                set = match set {
                    [] => return found != not,
                    [b'\\', class, rest @ ..] => {
                        found |= class_fits(*class, c);
                        rest
                    }
                    [from, b'-', to, rest @ ..] => {
                        found |= (*from..=*to).contains(&c);
                        rest
                    }
                    [one, rest @ ..] => {
                        found |= c == *one;
                        rest
                    }
                };
            }
        }
        _ => atom[0] == c,
    }
}

fn class_fits(class: u8, c: u8) -> bool {
    match class {
        b'd' => c.is_ascii_digit(),
        b'w' => c >= 128 || c == b'_' || c.is_ascii_alphanumeric(),
        b's' => c.is_ascii_whitespace(),
        _ => class == c,
    }
}
