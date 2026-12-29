//! One small file for each running app, in a folder of the user's. It says where its keeper listens and has the token
//! without which that doesn't answer.

use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use oxblood_drive::json::{self, Bad, Cursor};

use crate::args::{Trouble, fail};

#[derive(Clone, Debug)]
pub struct Session {
    pub name: String,
    pub port: u16,
    pub token: String,
    pub pid: u32,
    /// The app's path
    pub program: String,
}

/// Where sessions are, or `OX_HOME`.
pub fn sessions_folder() -> Result<PathBuf, Trouble> {
    for (name, inside) in [
        ("OX_HOME", ""),
        ("LOCALAPPDATA", "oxblood/ox"),
        ("XDG_RUNTIME_DIR", "oxblood-ox"),
        ("HOME", ".cache/oxblood-ox"),
    ] {
        if let Some(home) = env::var_os(name).filter(|home| !home.is_empty()) {
            let home = PathBuf::from(home);
            return Ok(if inside.is_empty() { home } else { home.join(inside) });
        }
    }
    fail!("there's no home folder to keep sessions in, set OX_HOME to one")
}

impl Session {
    pub fn to_json(&self) -> String {
        let mut out = format!("{{\"port\":{},\"pid\":{},\"token\":", self.port, self.pid);
        json::push_str(&mut out, &self.token);
        out.push_str(",\"program\":");
        json::push_str(&mut out, &self.program);
        out.push('}');
        out
    }

    pub fn from_json(name: &str, text: &str) -> Result<Session, Bad> {
        let c = Cursor::new(text);
        Ok(Session {
            name: name.to_owned(),
            port: c.field("port")?.as_u64()?.try_into().map_err(|_| Bad)?,
            pid: c.field("pid")?.as_u64()?.try_into().map_err(|_| Bad)?,
            token: c.field("token")?.as_str()?,
            program: c.field("program")?.as_str()?,
        })
    }

    /// Readable by the user only: 0600 where files have modes, and on Windows the profile folder's own rights.
    pub fn save(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        // Readers see all of it or nothing
        let new = folder.join(format!("{}.json.new", self.name));
        let _ = fs::remove_file(&new);
        write_private(&new, &self.to_json())?;
        fs::rename(&new, session_path(folder, &self.name))
    }
}

fn session_path(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.json"))
}

fn write_private(path: &Path, text: &str) -> io::Result<()> {
    let mut how = OpenOptions::new();
    how.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    how.open(path)?.write_all(text.as_bytes())
}

pub fn load_session(folder: &Path, name: &str) -> Option<Session> {
    let text = fs::read_to_string(session_path(folder, name)).ok()?;
    Session::from_json(name, &text).ok()
}

pub fn forget_session(folder: &Path, name: &str) {
    let _ = fs::remove_file(session_path(folder, name));
}

/// By name.
pub fn all_sessions(folder: &Path) -> Vec<Session> {
    let Ok(files) = fs::read_dir(folder) else { return Vec::new() };
    let mut out: Vec<Session> = files
        .flatten()
        .filter_map(|file| load_session(folder, file.file_name().to_str()?.strip_suffix(".json")?))
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
