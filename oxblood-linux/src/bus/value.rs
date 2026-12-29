//! Values as D-Bus sends them: one after the other, each at a multiple of its size. A signature says what they are, one
//! letter each: `u` a number, `s` a text, `as` a list of texts, `a{sv}` names with values of any kind.

use std::borrow::Cow;

#[derive(Clone, Debug, Default)]
pub struct Writer {
    pub bytes: Vec<u8>,
}

/// A list that isn't finished.
#[derive(Clone, Copy, Debug)]
#[must_use = "a list needs its size, see `Writer::close`"]
pub struct OpenList {
    size_at: usize,
    from: usize,
}

impl Writer {
    pub const fn new() -> Self {
        Self { bytes: Vec::new() }
    }

    pub fn align(&mut self, to: usize) {
        self.bytes.resize(self.bytes.len().next_multiple_of(to), 0);
    }

    /// `y`
    pub fn byte(&mut self, v: u8) {
        self.bytes.push(v);
    }

    /// `u`
    pub fn uint(&mut self, v: u32) {
        self.align(4);
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }

    /// `i`
    pub fn int(&mut self, v: i32) {
        self.uint(v as u32);
    }

    /// `b`
    pub fn flag(&mut self, v: bool) {
        self.uint(v.into());
    }

    /// `s`, and `o` for the path of an object. The bus throws out who sends a zero inside of one, so those are left
    /// out.
    pub fn text(&mut self, text: &str) {
        self.uint(0);
        let from = self.bytes.len();
        self.bytes.extend(text.bytes().filter(|&c| c != 0));
        self.put_size(from - 4, from);
        self.bytes.push(0);
    }

    /// `g`, which also starts a `v`: the value follows it.
    pub fn kind(&mut self, signature: &str) {
        self.bytes.push(signature.len() as u8);
        self.bytes.extend_from_slice(signature.as_bytes());
        self.bytes.push(0);
    }

    /// Starts an `a`. `align` is 8 for `(..)` and `{..}`, 4 for texts, lists and numbers, 1 for bytes and `v`.
    pub fn open(&mut self, align: usize) -> OpenList {
        self.uint(0);
        let size_at = self.bytes.len() - 4;
        self.align(align);
        OpenList { size_at, from: self.bytes.len() }
    }

    pub fn close(&mut self, list: OpenList) {
        self.put_size(list.size_at, list.from);
    }

    /// The size of what's there since `from`.
    fn put_size(&mut self, at: usize, from: usize) {
        let size = (self.bytes.len() - from) as u32;
        self.bytes[at..at + 4].copy_from_slice(&size.to_le_bytes());
    }

    /// Starts an entry of an `a{sv}`. The value follows it.
    pub fn entry(&mut self, name: &str, kind: &str) {
        self.align(8);
        self.text(name);
        self.kind(kind);
    }

    /// `as`
    pub fn texts<T: AsRef<str>>(&mut self, list: &[T]) {
        let all = self.open(4);
        for t in list {
            self.text(t.as_ref());
        }
        self.close(all);
    }
}

/// Reads values back. After anything that can't be, `broken` stays true and all it reads is empty.
#[derive(Clone, Debug, Default)]
pub struct Reader<'a> {
    pub bytes: &'a [u8],
    pub at: usize,
    pub broken: bool,
}

/// Values can be in each other this deep.
const DEEPEST: usize = 64;

impl<'a> Reader<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0, broken: false }
    }

    /// Goes over `n` bytes at a multiple of `align` and returns them.
    fn pass(&mut self, n: usize, align: usize) -> Option<&'a [u8]> {
        let start = self.at.next_multiple_of(align);
        if self.broken || start > self.bytes.len() || n > self.bytes.len() - start {
            self.broken = true;
            return None;
        }
        self.at = start + n;
        Some(&self.bytes[start..self.at])
    }

    /// `(..)` and `{..}` start at a multiple of 8.
    pub fn align(&mut self, to: usize) {
        self.pass(0, to);
    }

    pub fn byte(&mut self) -> u8 {
        self.pass(1, 1).map_or(0, |b| b[0])
    }

    pub fn uint(&mut self) -> u32 {
        self.pass(4, 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn int(&mut self) -> i32 {
        self.uint() as i32
    }

    pub fn flag(&mut self) -> bool {
        self.uint() != 0
    }

    pub fn text(&mut self) -> Cow<'a, str> {
        let n = self.uint() as usize;
        self.words(n)
    }

    pub fn kind(&mut self) -> Cow<'a, str> {
        let n = self.byte().into();
        self.words(n)
    }

    /// `n` bytes and a zero.
    fn words(&mut self, n: usize) -> Cow<'a, str> {
        self.pass(n + 1, 1).map_or(Cow::Borrowed(""), |b| String::from_utf8_lossy(&b[..n]))
    }

    /// Starts a list and returns where it ends, for `while r.more(end) { .. }`.
    pub fn open(&mut self, align: usize) -> usize {
        let n = self.uint() as usize;
        self.align(align);
        let from = self.at;
        if self.pass(n, 1).is_none() {
            return 0;
        }
        self.at = from;
        from + n
    }

    pub fn more(&self, end: usize) -> bool {
        !self.broken && self.at < end
    }

    pub fn texts(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let end = self.open(4);
        while self.more(end) {
            out.push(self.text().into_owned());
        }
        out
    }

    /// Whether the next `v` is a `kind`, whose value comes next then. Otherwise it's passed over.
    pub fn holds(&mut self, kind: &str) -> bool {
        let found = self.kind();
        if found == kind {
            return !self.broken;
        }
        self.skip(&found);
        false
    }

    /// Passes over values.
    pub fn skip(&mut self, signature: &str) {
        let signature = signature.as_bytes();
        let mut i = 0;
        while i < signature.len() && !self.broken {
            self.skip_one(signature, &mut i, 0);
        }
    }

    fn skip_one(&mut self, signature: &[u8], i: &mut usize, depth: usize) {
        if *i >= signature.len() || depth > DEEPEST {
            self.broken = true;
            return;
        }
        let c = signature[*i];
        *i += 1;
        match c {
            b'y' => _ = self.byte(),
            b'n' | b'q' => _ = self.pass(2, 2),
            b'b' | b'i' | b'u' | b'h' => _ = self.uint(),
            b'x' | b't' | b'd' => _ = self.pass(8, 8),
            b's' | b'o' => _ = self.text(),
            b'g' => _ = self.kind(),
            b'v' => {
                let inner = self.kind();
                self.skip_one(inner.as_bytes(), &mut 0, depth + 1);
            }
            b'a' => {
                let end = self.open(signature.get(*i).map_or(1, |&c| align_of(c)));
                if !self.broken {
                    self.at = end;
                }
                pass_type(signature, i);
            }
            b'(' | b'{' => {
                self.align(8);
                while *i < signature.len() && !matches!(signature[*i], b')' | b'}') && !self.broken {
                    self.skip_one(signature, i, depth + 1);
                }
                *i += 1;
            }
            _ => self.broken = true,
        }
    }
}

fn align_of(c: u8) -> usize {
    match c {
        b'y' | b'g' | b'v' => 1,
        b'n' | b'q' => 2,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => 4,
    }
}

/// Goes over one whole type in a signature.
fn pass_type(signature: &[u8], i: &mut usize) {
    let mut open = 0;
    while *i < signature.len() {
        let c = signature[*i];
        *i += 1;
        match c {
            b'a' => continue,
            b'(' | b'{' => open += 1,
            b')' | b'}' if open > 0 => open -= 1,
            _ => {}
        }
        if open == 0 {
            return;
        }
    }
}
