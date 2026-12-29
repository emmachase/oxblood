//! `ox pack`: the last step before giving a program to people.

use std::fs;

use crate::{
    args::{Trouble, fail, trouble_with},
    resources::with_icon,
};

/// Where the kind of a Windows program is written, or why there's none.
pub fn kind_at(exe: &[u8]) -> Result<usize, Trouble> {
    if exe.len() >= 64 && exe.starts_with(b"MZ") {
        let pe = u32::from_le_bytes([exe[60], exe[61], exe[62], exe[63]]) as usize;
        // The optional header is 24 bytes behind the signature and starts with 0x20b when it's for 64 bits
        if exe.len() >= pe + 94 && exe[pe..].starts_with(b"PE") && exe[pe + 24..].starts_with(&[0x0b, 0x02]) {
            return Ok(pe + 92);
        }
    }
    fail!("this isn't a 64 bit Windows program")
}

const WINDOWS: u8 = 2;
const CONSOLE: u8 = 3;

/// For a console program Windows opens a console window next to the app's own.
pub fn pack(words: &[String]) -> Result<String, Trouble> {
    let (path, icon) = match words {
        [path] => (path, None),
        [path, flag, icon] if flag == "--icon" => (path, Some(icon)),
        _ => fail!("say which program: ox pack my-app.exe, or ox pack my-app.exe --icon my-app.ico"),
    };
    let mut exe = fs::read(path).map_err(trouble_with(path))?;
    let at = kind_at(&exe)?;
    if exe[at] == WINDOWS && icon.is_none() {
        return Ok(format!("{path} is ready already\n"));
    }
    if exe[at] != WINDOWS && exe[at] != CONSOLE {
        fail!("this is neither a console program nor one with windows");
    }
    exe[at] = WINDOWS;
    if let Some(icon) = icon {
        exe = with_icon(&exe, &fs::read(icon).map_err(trouble_with(icon))?)?;
    }
    fs::write(path, &exe).map_err(trouble_with(path))?;
    let and = if icon.is_some() { " and has its icon" } else { "" };
    Ok(format!("{path} opens without a console now{and}, {} KB\n", exe.len() / 1024))
}
