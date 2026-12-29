//! PNG files, as much as pictures of windows need: writing RGBA, reading what's not interlaced with 8 bits a channel.

use std::ops::RangeInclusive;

use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib_with_limit};

use crate::Picture;

const START: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const SIZES: RangeInclusive<usize> = 1..=20000;

/// Straight RGBA, 4 bytes a pixel, as the bytes of a PNG file.
pub fn encode(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut head = [0; 13];
    head[..4].copy_from_slice(&w.to_be_bytes());
    head[4..8].copy_from_slice(&h.to_be_bytes());
    // 8 bits, RGBA, and the only compression, filter and order there are
    head[8..].copy_from_slice(&[8, 6, 0, 0, 0]);

    // Each row as the difference to the one above, which is good for flat areas
    let stride = w as usize * 4;
    let mut rows = Vec::with_capacity((stride + 1) * h as usize);
    for y in 0..h as usize {
        rows.push(2);
        let row = &rgba[y * stride..(y + 1) * stride];
        if y == 0 {
            rows.extend_from_slice(row);
        } else {
            let above = &rgba[(y - 1) * stride..y * stride];
            rows.extend(row.iter().zip(above).map(|(now, above)| now.wrapping_sub(*above)));
        }
    }

    let mut out = START.to_vec();
    push_chunk(&mut out, b"IHDR", &head);
    push_chunk(&mut out, b"IDAT", &compress_to_vec_zlib(&rows, 4));
    push_chunk(&mut out, b"IEND", &[]);
    out
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let from = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let sum = crc32(&out[from..]);
    out.extend_from_slice(&sum.to_be_bytes());
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            bit += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |c, b| CRC_TABLE[usize::from(c as u8 ^ b)] ^ (c >> 8))
}

/// Why a file can't be read as a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadPng {
    pub why: String,
}

fn bad(why: impl Into<String>) -> BadPng {
    BadPng { why: why.into() }
}

fn u32_at(b: &[u8], at: usize) -> usize {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize
}

pub fn decode(b: &[u8]) -> Result<Picture, BadPng> {
    if b.len() < 33 || !b.starts_with(&START) {
        return Err(bad("not a PNG file"));
    }
    let w = u32_at(b, 16);
    let h = u32_at(b, 20);
    let channels = match b[25] {
        6 => 4,
        2 => 3,
        _ => 0,
    };
    if b[24] != 8 || channels == 0 || b[28] != 0 {
        return Err(bad("only 8 bit RGB and RGBA without interlacing"));
    }
    if !SIZES.contains(&w) || !SIZES.contains(&h) {
        return Err(bad(format!("{w} x {h} pixels")));
    }
    let mut packed = Vec::new();
    let mut at = 8;
    while at + 12 <= b.len() {
        let len = u32_at(b, at);
        if at + 12 + len > b.len() {
            return Err(bad("cut off"));
        }
        if &b[at + 4..at + 8] == b"IDAT" {
            packed.extend_from_slice(&b[at + 8..at + 8 + len]);
        }
        at += 12 + len;
    }
    let stride = w * channels;
    let size = (stride + 1) * h;
    let mut raw = decompress_to_vec_zlib_with_limit(&packed, size).map_err(|_| bad("damaged"))?;
    if raw.len() != size {
        return Err(bad("too short"));
    }
    if !undo_filters(&mut raw, stride, channels) {
        return Err(bad("unknown filter"));
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in raw.chunks_exact(stride + 1) {
        if channels == 4 {
            rgba.extend_from_slice(&row[1..]);
        } else {
            rgba.extend(row[1..].as_chunks().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]));
        }
    }
    Ok(Picture { w, h, rgba })
}

/// Turns differences to the left and above back into bytes, in place.
fn undo_filters(raw: &mut [u8], stride: usize, channels: usize) -> bool {
    for row in (1..raw.len()).step_by(stride + 1) {
        let filter = raw[row - 1];
        if filter > 4 {
            return false;
        }
        let first = row == 1;
        for i in row..row + stride {
            let edge = i < row + channels;
            let a = if edge { 0 } else { raw[i - channels] };
            let b = if first { 0 } else { raw[i - stride - 1] };
            let c = if edge || first { 0 } else { raw[i - stride - 1 - channels] };
            let guess = match filter {
                1 => a,
                2 => b,
                3 => a.midpoint(b),
                4 => paeth(a, b, c),
                _ => 0,
            };
            raw[i] = raw[i].wrapping_add(guess);
        }
    }
    true
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let far = |x: u8| (p - i32::from(x)).abs();
    if far(a) <= far(b) && far(a) <= far(c) {
        a
    } else if far(b) <= far(c) {
        b
    } else {
        c
    }
}
