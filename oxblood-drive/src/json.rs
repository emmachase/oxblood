//! As much JSON as the protocol needs. A cursor reads values where they are, nothing is kept in between.

/// It isn't JSON, or something else than what was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bad;

/// Deeper than this nobody nests.
const MOST_DEPTH: u32 = 128;

/// Points at a value.
#[derive(Clone, Copy, Debug)]
pub struct Cursor<'a> {
    src: &'a str,
    at: usize,
    /// In the middle of an array, behind an element
    in_array: bool,
}

impl<'a> Cursor<'a> {
    pub fn new(src: &'a str) -> Self {
        Self::at(src, 0)
    }

    fn at(src: &'a str, at: usize) -> Self {
        Self { src, at: skip_space(src, at), in_array: false }
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.at).copied()
    }

    /// The first member of an object with this name.
    pub fn field(&self, key: &str) -> Result<Cursor<'a>, Bad> {
        self.find(key)?.ok_or(Bad)
    }

    fn find(&self, key: &str) -> Result<Option<Cursor<'a>>, Bad> {
        let src = self.src;
        let mut at = expect(src, self.at, b'{')?;
        if byte(src, at) == Some(b'}') {
            return Ok(None);
        }
        loop {
            let (name, end) = read_str(src, at)?;
            at = expect(src, skip_space(src, end), b':')?;
            if name == key {
                return Ok(Some(Cursor::at(src, at)));
            }
            at = skip_space(src, skip_value(src, at, 1)?);
            match byte(src, at) {
                Some(b',') => at = skip_space(src, at + 1),
                Some(b'}') => return Ok(None),
                _ => return Err(Bad),
            }
        }
    }

    /// `None` when it isn't there or null.
    fn opt(&self, key: &str) -> Result<Option<Cursor<'a>>, Bad> {
        Ok(self.find(key)?.filter(|c| !c.src[c.at..].starts_with("null")))
    }

    pub fn opt_u64(&self, key: &str) -> Result<Option<u64>, Bad> {
        self.opt(key)?.map(|c| c.as_u64()).transpose()
    }

    pub fn opt_str(&self, key: &str) -> Result<Option<String>, Bad> {
        self.opt(key)?.map(|c| c.as_str()).transpose()
    }

    /// The elements of an array, one with each call.
    pub fn next_elem(&mut self) -> Result<Option<Cursor<'a>>, Bad> {
        if self.in_array {
            match self.peek() {
                Some(b',') => self.at = skip_space(self.src, self.at + 1),
                Some(b']') => return Ok(None),
                _ => return Err(Bad),
            }
        } else {
            self.at = expect(self.src, self.at, b'[')?;
            self.in_array = true;
            if self.peek() == Some(b']') {
                return Ok(None);
            }
        }
        let value = Cursor::at(self.src, self.at);
        self.at = skip_space(self.src, skip_value(self.src, self.at, 1)?);
        Ok(Some(value))
    }

    pub fn as_str(&self) -> Result<String, Bad> {
        read_str(self.src, self.at).map(|(text, _)| text)
    }

    pub fn as_u64(&self) -> Result<u64, Bad> {
        let end = skip_scalar(self.src, self.at)?;
        let text = &self.src[self.at..end];
        if text.bytes().all(|c| c.is_ascii_digit()) { text.parse().map_err(|_| Bad) } else { Err(Bad) }
    }

    pub fn as_bool(&self) -> Result<bool, Bad> {
        let end = skip_scalar(self.src, self.at)?;
        self.src[self.at..end].parse().map_err(|_| Bad)
    }
}

fn byte(src: &str, at: usize) -> Option<u8> {
    src.as_bytes().get(at).copied()
}

fn skip_space(src: &str, mut at: usize) -> usize {
    while matches!(byte(src, at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        at += 1;
    }
    at
}

/// Behind the character `c` and the space after it.
fn expect(src: &str, at: usize, c: u8) -> Result<usize, Bad> {
    if byte(src, at) == Some(c) { Ok(skip_space(src, at + 1)) } else { Err(Bad) }
}

/// Where the value at `at` ends.
fn skip_value(src: &str, at: usize, depth: u32) -> Result<usize, Bad> {
    let (close, named) = match byte(src, at) {
        Some(b'"') => return read_str(src, at).map(|(_, end)| end),
        Some(b'{') => (b'}', true),
        Some(b'[') => (b']', false),
        _ => return skip_scalar(src, at),
    };
    if depth >= MOST_DEPTH {
        return Err(Bad);
    }
    let mut at = skip_space(src, at + 1);
    if byte(src, at) == Some(close) {
        return Ok(at + 1);
    }
    loop {
        if named {
            let (_, end) = read_str(src, at)?;
            at = expect(src, skip_space(src, end), b':')?;
        }
        at = skip_space(src, skip_value(src, at, depth + 1)?);
        match byte(src, at) {
            Some(b',') => at = skip_space(src, at + 1),
            Some(c) if c == close => return Ok(at + 1),
            _ => return Err(Bad),
        }
    }
}

/// Where a number, `true`, `false` or `null` ends.
fn skip_scalar(src: &str, at: usize) -> Result<usize, Bad> {
    let rest = src.get(at..).ok_or(Bad)?;
    let len = rest.find([' ', '\t', '\n', '\r', ',', ']', '}']).unwrap_or(rest.len());
    let text = &rest[..len];
    if matches!(text, "true" | "false" | "null") || is_number(text) { Ok(at + len) } else { Err(Bad) }
}

fn is_number(text: &str) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    let (text, power) = match text.split_once(['e', 'E']) {
        Some((text, power)) => (text, Some(power.strip_prefix(['+', '-']).unwrap_or(power))),
        None => (text, None),
    };
    let text = text.strip_prefix('-').unwrap_or(text);
    let (whole, part) = match text.split_once('.') {
        Some((whole, part)) => (whole, Some(part)),
        None => (text, None),
    };
    digits(whole)
        && (whole.len() == 1 || !whole.starts_with('0'))
        && part.is_none_or(digits)
        && power.is_none_or(digits)
}

/// The string at `at`, and where it ends.
fn read_str(src: &str, at: usize) -> Result<(String, usize), Bad> {
    if byte(src, at) != Some(b'"') {
        return Err(Bad);
    }
    let mut out = String::new();
    let mut at = at + 1;
    loop {
        let rest = &src[at..];
        let len = rest.find(|c: char| c == '"' || c == '\\' || c < ' ').ok_or(Bad)?;
        out.push_str(&rest[..len]);
        at += len + 1;
        match rest.as_bytes()[len] {
            b'"' => return Ok((out, at)),
            b'\\' => {}
            _ => return Err(Bad),
        }
        let c = byte(src, at).ok_or(Bad)?;
        at += 1;
        out.push(match c {
            b'"' | b'\\' | b'/' => c.into(),
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let high = read_hex(src, at)?;
                at += 4;
                let mut code = high;
                if (0xd800..0xdc00).contains(&high) && src[at..].starts_with("\\u") {
                    let low = read_hex(src, at + 2)?;
                    if (0xdc00..0xe000).contains(&low) {
                        code = 0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00);
                        at += 6;
                    }
                }
                // Half of a pair says nothing
                char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
            }
            _ => return Err(Bad),
        });
    }
}

fn read_hex(src: &str, at: usize) -> Result<u32, Bad> {
    let text = src.get(at..at + 4).ok_or(Bad)?;
    if text.bytes().all(|c| c.is_ascii_hexdigit()) { u32::from_str_radix(text, 16).map_err(|_| Bad) } else { Err(Bad) }
}

/// Appends `text` in quotes.
pub fn push_str(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests;
