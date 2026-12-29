//! What goes over the pipe: one JSON object a line, and recordings, which are the same.

use crate::{
    json::{Bad, Cursor, push_str},
    *,
};

/// `{"id":7,"do":["click","#save"],"input":".."}`
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub id: u64,
    pub words: Vec<String>,
    pub input: String,
}

impl Asked {
    pub fn parse(line: &str) -> Result<Asked, Refused> {
        let text = line.trim();
        if !text.starts_with('{') {
            return Ok(Asked { words: split_words(text), ..Asked::default() });
        }
        Asked::from_json(text).map_err(|Bad| Refused::new("that isn't {\"id\":1,\"do\":[\"snap\"]}"))
    }

    fn from_json(text: &str) -> Result<Asked, Bad> {
        let c = Cursor::new(text);
        let mut out = Asked {
            id: c.opt_u64("id")?.unwrap_or(0),
            input: c.opt_str("input")?.unwrap_or_default(),
            words: Vec::new(),
        };
        let mut list = c.field("do")?;
        while let Some(word) = list.next_elem()? {
            out.words.push(word.as_str()?);
        }
        Ok(out)
    }
}

pub fn ask_line(id: u64, words: &[impl AsRef<str>], input: &str) -> String {
    let mut out = format!("{{\"id\":{id},\"do\":[");
    for (i, word) in words.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_str(&mut out, word.as_ref());
    }
    out.push(']');
    if !input.is_empty() {
        out.push_str(",\"input\":");
        push_str(&mut out, input);
    }
    out.push('}');
    out
}

/// `{"id":7,"ok":true,"rev":3,"text":"..","save":"<base64 of a file>"}`
pub fn answer_line(id: u64, ok: bool, rev: u64, text: &str, save: &[u8]) -> String {
    let mut out = format!("{{\"id\":{id},\"ok\":{ok},\"rev\":{rev},\"text\":");
    push_str(&mut out, text);
    if !save.is_empty() {
        out.push_str(",\"save\":\"");
        push_base64(&mut out, save);
        out.push('"');
    }
    out.push('}');
    out
}

#[derive(Clone, Debug, Default)]
pub struct Answered {
    pub id: u64,
    pub ok: bool,
    pub text: String,
    pub save: Vec<u8>,
}

impl Answered {
    pub fn parse(line: &str) -> Result<Answered, Refused> {
        Answered::from_json(line)
            .map_err(|Bad| Refused::new(format!("the app wrote something that isn't an answer: {}", quote(line, 200))))
    }

    fn from_json(line: &str) -> Result<Answered, Bad> {
        let c = Cursor::new(line);
        Ok(Answered {
            id: c.field("id")?.as_u64()?,
            ok: c.field("ok")?.as_bool()?,
            text: c.field("text")?.as_str()?,
            save: match c.opt_str("save")? {
                Some(text) => from_base64(&text).ok_or(Bad)?,
                None => Vec::new(),
            },
        })
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn push_base64(out: &mut String, bytes: &[u8]) {
    out.reserve(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let bits = part.iter().zip([16, 8, 0]).fold(0, |bits, (b, by)| bits | u32::from(*b) << by);
        for (i, by) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= part.len() { BASE64[(bits >> by & 63) as usize].into() } else { '=' });
        }
    }
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let letters = text.strip_suffix("==").or_else(|| text.strip_suffix('=')).unwrap_or(text);
    let mut out = Vec::with_capacity(letters.len() / 4 * 3 + 2);
    for part in letters.as_bytes().chunks(4) {
        let mut bits = 0;
        for c in part {
            bits = bits << 6
                | u32::from(match c {
                    b'A'..=b'Z' => c - b'A',
                    b'a'..=b'z' => c - b'a' + 26,
                    b'0'..=b'9' => c - b'0' + 52,
                    b'+' => 62,
                    b'/' => 63,
                    _ => return None,
                });
        }
        bits <<= 6 * (4 - part.len());
        let [_, bytes @ ..] = bits.to_be_bytes();
        let (whole, rest) = bytes.split_at(part.len() - 1);
        // What's left over has to be 0
        if rest.iter().any(|b| *b != 0) {
            return None;
        }
        out.extend_from_slice(whole);
    }
    Some(out)
}

/// First what the window looked like at the start, then each action with its answer.
pub(crate) fn recording(start: &str, log: &[(String, String)]) -> String {
    let mut out = String::from("{\"start\":");
    push_str(&mut out, start);
    out.push_str("}\n");
    for (action, text) in log {
        out.push_str("{\"do\":");
        push_str(&mut out, action);
        out.push_str(",\"text\":");
        push_str(&mut out, text);
        out.push_str("}\n");
    }
    out
}

pub(crate) type Recording = (String, Vec<(String, String)>);

pub(crate) fn parse_recording(text: &str) -> Result<Recording, Refused> {
    recording_from_json(text).map_err(|Bad| Refused::new("that file isn't a recording made with ox record"))
}

fn recording_from_json(text: &str) -> Result<Recording, Bad> {
    let mut lines = text.lines().filter(|line| !line.trim().is_empty()).map(Cursor::new);
    let start = lines.next().ok_or(Bad)?.field("start")?.as_str()?;
    let log = lines.map(|c| Ok((c.field("do")?.as_str()?, c.field("text")?.as_str()?))).collect::<Result<_, Bad>>()?;
    Ok((start, log))
}
