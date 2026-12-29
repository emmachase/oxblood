//! What a Linux desktop offers an app, over D-Bus: its theme, file dialogs, notifications, the tray, a single instance.
//! Speaks D-Bus itself, without a library.

mod desk;
mod files;
mod login;
pub mod message;
mod notes;
mod reveal;
mod settings;
mod single;
mod tray;
pub mod value;

pub use desk::{Desk, Event};
pub use login::{start_at_login, starts_at_login};
pub use single::start_token;
pub use tray::Icon;

/// What's in the environment under this name, or nothing.
fn variable(name: &str) -> String {
    std::env::var_os(name).map(|v| v.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Where a link goes, or nothing.
fn link_at(path: &str) -> String {
    std::fs::read_link(path).map(|to| to.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `a%20b` is `a b`. A `%` without two digits stays, and what isn't UTF-8 then becomes `U+FFFD`.
pub(crate) fn percent_decode(text: &str) -> String {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [c, after @ ..] = rest {
        let digit = |i: usize| after.get(i).and_then(|&c| char::from(c).to_digit(16));
        if *c == b'%'
            && let (Some(high), Some(low)) = (digit(0), digit(1))
        {
            out.push((high * 16 + low) as u8);
            rest = &after[2..];
        } else {
            out.push(*c);
            rest = after;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests;
