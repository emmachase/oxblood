//! Reading lines from a socket without ever waiting longer than asked.

use std::{
    io::{self, Read},
    net::TcpStream,
    time::{Duration, Instant},
};

/// Takes the first whole line out of `bytes`. `from` is how far was searched already, for long lines in many pieces.
pub fn take_line(bytes: &mut Vec<u8>, from: &mut usize) -> Option<String> {
    let Some(len) = bytes[*from..].iter().position(|b| *b == b'\n') else {
        *from = bytes.len();
        return None;
    };
    let rest = bytes.split_off(*from + len + 1);
    let mut line = std::mem::replace(bytes, rest);
    line.pop();
    *from = 0;
    Some(String::from_utf8(line).unwrap_or_default())
}

/// `None` when the other side closed, was too slow or sent more than `most` without a line's end.
pub fn read_line(
    stream: &mut TcpStream,
    bytes: &mut Vec<u8>,
    most: usize,
    patience: Duration,
) -> io::Result<Option<String>> {
    let until = Instant::now() + patience;
    let mut from = 0;
    let mut piece = [0; 16 * 1024];
    loop {
        if let Some(line) = take_line(bytes, &mut from) {
            return Ok(Some(line));
        }
        let left = until.saturating_duration_since(Instant::now());
        if bytes.len() > most || left.is_zero() {
            return Ok(None);
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut piece) {
            Ok(0) => return Ok(None),
            Ok(n) => bytes.extend_from_slice(&piece[..n]),
            Err(e) => match e.kind() {
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted => {}
                _ => return Err(e),
            },
        }
    }
}
