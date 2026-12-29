//! The resources of a Windows program: icons, its version, its manifest. They're a tree of kinds, names and languages at the
//! end of the file, which is taken apart into a list and written anew.

use std::cmp::Ordering;

use crate::{
    args::{Trouble, fail},
    pack::kind_at,
};

/// A number, or a name in UTF-16 when there's `text`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResourceName {
    pub id: u32,
    pub text: Vec<u8>,
}

impl ResourceName {
    pub fn number(id: u32) -> Self {
        Self { id, text: Vec::new() }
    }

    /// Texts come before numbers, both from small to large.
    fn order(&self, b: &Self) -> Ordering {
        fn letters(text: &[u8]) -> impl Iterator<Item = u16> {
            text.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c))
        }
        match (self.text.is_empty(), b.text.is_empty()) {
            (true, true) => self.id.cmp(&b.id),
            (false, false) => letters(&self.text).cmp(letters(&b.text)),
            (a, b) => a.cmp(&b),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Resource {
    pub kind: ResourceName,
    pub name: ResourceName,
    pub language: u32,
    pub page: u32,
    pub data: Vec<u8>,
}

pub const RT_ICON: u32 = 3;
pub const RT_GROUP_ICON: u32 = 14;

/// The highest bit says that a name is a text, and that behind an entry there's another directory.
const HIGH: usize = 0x8000_0000;

fn cut(b: &[u8], from: usize, len: usize) -> Result<&[u8], Trouble> {
    match b.get(from..from + len) {
        Some(part) => Ok(part),
        None => fail!("the file ends too early"),
    }
}

fn u16_at(b: &[u8], at: usize) -> Result<usize, Trouble> {
    let part = cut(b, at, 2)?;
    Ok(u16::from_le_bytes([part[0], part[1]]).into())
}

fn u32_at(b: &[u8], at: usize) -> Result<usize, Trouble> {
    let part = cut(b, at, 4)?;
    Ok(u32::from_le_bytes([part[0], part[1], part[2], part[3]]) as usize)
}

fn put_u32(b: &mut [u8], at: usize, value: usize) {
    b[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
}

fn push_u16(b: &mut Vec<u8>, value: usize) {
    b.extend_from_slice(&(value as u16).to_le_bytes());
}

fn push_u32(b: &mut Vec<u8>, value: usize) {
    b.extend_from_slice(&(value as u32).to_le_bytes());
}

/// Where things are in a program: the header, its table of sections and how many those are.
struct Sections {
    pe: usize,
    table: usize,
    count: usize,
}

impl Sections {
    fn of(exe: &[u8]) -> Result<Sections, Trouble> {
        let pe = kind_at(exe)? - 92;
        Ok(Sections { pe, table: pe + 24 + u16_at(exe, pe + 20)?, count: u16_at(exe, pe + 6)? })
    }

    /// Where in the file the place `rva` of the running program is.
    fn in_file(&self, exe: &[u8], rva: usize) -> Result<usize, Trouble> {
        for i in 0..self.count {
            let at = self.table + i * 40;
            let from = u32_at(exe, at + 12)?;
            if rva >= from && rva - from < u32_at(exe, at + 16)? {
                return Ok(u32_at(exe, at + 20)? + rva - from);
            }
        }
        fail!("its resources are nowhere in the file")
    }
}

/// All of a program, in their order.
pub fn resources_of(exe: &[u8]) -> Result<Vec<Resource>, Trouble> {
    let s = Sections::of(exe)?;
    let rva = u32_at(exe, s.pe + 152)?;
    let mut out = Vec::new();
    if rva == 0 {
        return Ok(out);
    }
    let root = s.in_file(exe, rva)?;
    for (kind, names) in entries_of(exe, root, 0)? {
        for (name, languages) in entries_of(exe, root, names)? {
            for (language, leaf) in entries_of(exe, root, languages)? {
                let at = root + leaf;
                let data = cut(exe, s.in_file(exe, u32_at(exe, at)?)?, u32_at(exe, at + 4)?)?;
                out.push(Resource {
                    kind: kind.clone(),
                    name: name.clone(),
                    language: language.id,
                    page: u32_at(exe, at + 8)? as u32,
                    data: data.to_vec(),
                });
            }
        }
    }
    Ok(out)
}

/// What's in one directory, and where that goes on.
fn entries_of(exe: &[u8], root: usize, dir: usize) -> Result<Vec<(ResourceName, usize)>, Trouble> {
    let at = root + dir;
    let count = u16_at(exe, at + 12)? + u16_at(exe, at + 14)?;
    (0..count)
        .map(|i| {
            let name = u32_at(exe, at + 16 + i * 8)?;
            let who = if name & HIGH == 0 {
                ResourceName::number(name as u32)
            } else {
                let text = root + (name & !HIGH);
                ResourceName { id: 0, text: cut(exe, text + 2, u16_at(exe, text)? * 2)?.to_vec() }
            };
            Ok((who, u32_at(exe, at + 20 + i * 8)? & !HIGH))
        })
        .collect()
}

/// One directory: its entries are those of `from..to` that differ in what `level` compares.
struct Folder {
    level: u32,
    from: usize,
    to: usize,
    at: usize,
    starts: Vec<usize>,
}

impl Folder {
    fn new(level: u32, from: usize, to: usize) -> Self {
        Self { level, from, to, at: 0, starts: Vec::new() }
    }

    fn same(&self, a: &Resource, b: &Resource) -> bool {
        match self.level {
            0 => a.kind == b.kind,
            1 => a.name == b.name,
            _ => a.language == b.language,
        }
    }

    /// What an entry is called, a number for a language.
    fn name<'a>(&self, r: &'a Resource) -> Option<&'a ResourceName> {
        match self.level {
            0 => Some(&r.kind),
            1 => Some(&r.name),
            _ => None,
        }
    }
}

/// The section with these resources, for the place `rva` of the running program.
pub fn resource_section(all: &[Resource], rva: usize) -> Vec<u8> {
    let mut list: Vec<&Resource> = all.iter().collect();
    list.sort_by(|a, b| {
        a.kind.order(&b.kind).then_with(|| a.name.order(&b.name)).then_with(|| a.language.cmp(&b.language))
    });
    // Directories level by level, then where the data is, the names, and the data
    let mut folders = vec![Folder::new(0, 0, list.len())];
    let mut end = 0;
    let mut next = 0;
    while next < folders.len() {
        let f = &mut folders[next];
        let (level, from, to) = (f.level, f.from, f.to);
        let starts: Vec<usize> = (from..to).filter(|&i| i == from || !f.same(list[i - 1], list[i])).collect();
        f.at = end;
        f.starts.clone_from(&starts);
        end += 16 + starts.len() * 8;
        if level < 2 {
            let ends = starts.iter().skip(1).copied().chain([to]);
            folders.extend(starts.iter().zip(ends).map(|(from, to)| Folder::new(level + 1, *from, to)));
        }
        next += 1;
    }
    let leaves = end;
    let texts_at = leaves + list.len() * 16;
    let mut texts = Vec::new();
    let mut out = Vec::new();
    let mut child = 1;
    for f in &folders {
        let named = f.starts.iter().filter(|i| f.name(list[**i]).is_some_and(|name| !name.text.is_empty())).count();
        out.extend_from_slice(&[0; 12]);
        push_u16(&mut out, named);
        push_u16(&mut out, f.starts.len() - named);
        for &i in &f.starts {
            let Some(name) = f.name(list[i]) else {
                push_u32(&mut out, list[i].language as usize);
                push_u32(&mut out, leaves + i * 16);
                continue;
            };
            if name.text.is_empty() {
                push_u32(&mut out, name.id as usize);
            } else {
                push_u32(&mut out, (texts_at + texts.len()) | HIGH);
                push_u16(&mut texts, name.text.len() / 2);
                texts.extend_from_slice(&name.text);
            }
            push_u32(&mut out, folders[child].at | HIGH);
            child += 1;
        }
    }
    let mut at = (texts_at + texts.len()).next_multiple_of(8);
    for r in &list {
        push_u32(&mut out, rva + at);
        push_u32(&mut out, r.data.len());
        push_u32(&mut out, r.page as usize);
        push_u32(&mut out, 0);
        at = (at + r.data.len()).next_multiple_of(8);
    }
    out.extend_from_slice(&texts);
    for r in &list {
        out.resize(out.len().next_multiple_of(8), 0);
        out.extend_from_slice(&r.data);
    }
    out
}

/// The program with these resources instead of its own. They go into a section at its end: the one it has for them when
/// that's the last, otherwise a new one.
pub fn with_resources(exe: &[u8], all: &[Resource]) -> Result<Vec<u8>, Trouble> {
    let s = Sections::of(exe)?;
    if u32_at(exe, s.pe + 168)? != 0 {
        fail!("it's signed, and that has to come after this");
    }
    let memory_step = u32_at(exe, s.pe + 56)?;
    let file_step = u32_at(exe, s.pe + 60)?;
    if memory_step == 0 || file_step == 0 || s.count == 0 {
        fail!("its header makes no sense");
    }
    let mut out = exe.to_vec();
    let mut entry = s.table + (s.count - 1) * 40;
    let old = u32_at(exe, s.pe + 152)?;
    let mut raw = u32_at(exe, entry + 20)?;
    let mut rva = u32_at(exe, entry + 12)?;
    let mut before = u32_at(exe, entry + 16)?;
    if old != 0 && old == rva && raw + before == exe.len() {
        out.truncate(raw);
    } else {
        before = 0;
        entry += 40;
        rva = u32_at(exe, s.pe + 80)?;
        if cut(exe, entry, 40)?.iter().any(|b| *b != 0) || entry + 40 > u32_at(exe, s.pe + 84)? {
            fail!("its header has no room for another section");
        }
        out.resize(out.len().next_multiple_of(file_step), 0);
        raw = out.len();
        out[s.pe + 6..s.pe + 8].copy_from_slice(&(s.count as u16 + 1).to_le_bytes());
        // It only has data to read
        out[entry..entry + 5].copy_from_slice(b".rsrc");
        put_u32(&mut out, entry + 36, 0x4000_0040);
    }
    let section = resource_section(all, rva);
    out.extend_from_slice(&section);
    out.resize(out.len().next_multiple_of(file_step), 0);
    let size = out.len() - raw;
    put_u32(&mut out, entry + 8, section.len());
    put_u32(&mut out, entry + 12, rva);
    put_u32(&mut out, entry + 16, size);
    put_u32(&mut out, entry + 20, raw);
    // All initialized data, the whole program in memory, the checksum that only drivers need, and where the resources are
    put_u32(&mut out, s.pe + 32, u32_at(exe, s.pe + 32)? + size - before);
    put_u32(&mut out, s.pe + 80, (rva + section.len()).next_multiple_of(memory_step));
    put_u32(&mut out, s.pe + 88, 0);
    put_u32(&mut out, s.pe + 152, rva);
    put_u32(&mut out, s.pe + 156, section.len());
    Ok(out)
}

/// The program with the pictures of an `.ico` file as its icon, instead of any it had. It's number 1, where the windows of
/// `oxblood-win` look for theirs.
pub fn with_icon(exe: &[u8], ico: &[u8]) -> Result<Vec<u8>, Trouble> {
    let mut all = resources_of(exe)?;
    all.retain(|r| !r.kind.text.is_empty() || (r.kind.id != RT_ICON && r.kind.id != RT_GROUP_ICON));
    all.extend(icon_resources(ico)?);
    with_resources(exe, &all)
}

/// Each picture on its own, and a list of them.
fn icon_resources(ico: &[u8]) -> Result<Vec<Resource>, Trouble> {
    if ico.len() < 22 || !ico.starts_with(&[0, 0, 1, 0]) {
        fail!("the icon has to be an .ico file");
    }
    let count = u16_at(ico, 4)?;
    if count == 0 {
        fail!("the icon has no pictures");
    }
    let mut out = Vec::new();
    let mut list = ico[..6].to_vec();
    for i in 0..count {
        let at = 6 + i * 16;
        let data = cut(ico, u32_at(ico, at + 12)?, u32_at(ico, at + 8)?)?;
        list.extend_from_slice(cut(ico, at, 4)?);
        // One plane of 32 bits, where the file leaves it open
        push_u16(&mut list, u16_at(ico, at + 4)?.max(1));
        push_u16(
            &mut list,
            match u16_at(ico, at + 6)? {
                0 => 32,
                bits => bits,
            },
        );
        push_u32(&mut list, data.len());
        push_u16(&mut list, i + 1);
        out.push(Resource {
            kind: ResourceName::number(RT_ICON),
            name: ResourceName::number(i as u32 + 1),
            data: data.to_vec(),
            ..Resource::default()
        });
    }
    out.push(Resource {
        kind: ResourceName::number(RT_GROUP_ICON),
        name: ResourceName::number(1),
        data: list,
        ..Resource::default()
    });
    Ok(out)
}

#[cfg(test)]
mod tests;
