//! The side of a single `ox` command: finds the keeper and asks it.

use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use oxblood_drive::{Answered, ask_line};

use crate::{
    args::{Trouble, fail, message, name_of, trouble_with},
    keeper::{PATIENCE, detached, last_lines},
    lines::read_line,
    sessions::{Session, all_sessions, forget_session, load_session},
};

/// `None` when nobody answers there any more.
pub fn call(s: &Session, line: &str) -> Result<Option<String>, Trouble> {
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, s.port));
    let Ok(stream) = TcpStream::connect_timeout(&at, Duration::from_secs(2)) else { return Ok(None) };
    match talk(stream, &s.token, line) {
        Ok(answer) => Ok(answer),
        Err(e) => fail!("talking to '{}' failed: {}", s.name, message(&e)),
    }
}

fn talk(mut stream: TcpStream, token: &str, line: &str) -> io::Result<Option<String>> {
    stream.write_all(format!("{token}\n{line}\n").as_bytes())?;
    read_line(&mut stream, &mut Vec::new(), 1 << 30, PATIENCE + Duration::from_secs(10))
}

/// Whether its keeper is there. Another program may have got the port since, so only connecting isn't enough.
pub fn is_alive(s: &Session) -> bool {
    matches!(call(s, &ask_line(1, &["help"], "")), Ok(Some(_)))
}

/// The session that's meant: the named one, or the only one.
pub fn choose(folder: &Path, name: Option<&str>) -> Result<Session, Trouble> {
    if let Some(name) = name {
        return match load_session(folder, name) {
            Some(s) => Ok(s),
            None => fail!("no app runs as '{name}', ox list shows what does"),
        };
    }
    let mut all = all_sessions(folder);
    if all.len() > 1 {
        let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
        fail!("several apps run: {}. Say which: ox -s {} snap", names.join(", "), names[0]);
    }
    match all.pop() {
        Some(only) => Ok(only),
        None => fail!("no app runs. Start one: ox start path/to/app.exe"),
    }
}

/// The whole path of a program, whose `.exe` may be left out.
fn find_program(program: &str) -> Result<PathBuf, Trouble> {
    let Some(found) = [program.to_owned(), format!("{program}.exe")].into_iter().find(|p| Path::new(p).is_file())
    else {
        fail!("there's no program {program}. Build it first: cargo build");
    };
    // The real path has a prefix on Windows that many programs don't understand
    let path = if cfg!(windows) { std::path::absolute(&found) } else { fs::canonicalize(&found) };
    path.map_err(trouble_with(&found))
}

/// Starts the keeper, waits until it listens and gives the first look at the app.
pub fn start(folder: &Path, wanted: Option<&str>, program: &str, args: &[String]) -> Result<String, Trouble> {
    let path = find_program(program)?;
    let name = wanted.map_or_else(|| name_of(&path.to_string_lossy()), str::to_owned);
    if let Some(old) = load_session(folder, &name) {
        if is_alive(&old) {
            fail!("'{name}' runs already. ox -s {name} stop ends it, or give this one a name: ox -s other start ..");
        }
        forget_session(folder, &name);
    }
    fs::create_dir_all(folder).map_err(trouble_with(&folder.to_string_lossy()))?;
    let trouble = folder.join(format!("{name}.trouble"));
    let _ = fs::remove_file(&trouble);

    #[cfg(windows)]
    keep_own_output();
    let mut keeper = detached(&mut Command::new(env::current_exe()?))
        .args(["__keep", &name])
        .arg(&path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(&trouble)?)
        .spawn()?;
    let until = Instant::now() + Duration::from_secs(10);
    let session = loop {
        let session = load_session(folder, &name);
        if session.is_some() || !matches!(keeper.try_wait(), Ok(None)) || Instant::now() > until {
            break session;
        }
        thread::sleep(Duration::from_millis(20));
    };
    let why = fs::read(&trouble).unwrap_or_default();
    // The keeper still has it open, on Windows it stays until the next start
    let _ = fs::remove_file(&trouble);
    let Some(session) = session else {
        fail!("couldn't start it: {}", last_lines(&String::from_utf8_lossy(&why), 5));
    };
    let Some(line) = call(&session, &ask_line(1, &["snap"], ""))? else { fail!("'{name}' ended at once") };
    let a = Answered::parse(&line)?;
    if !a.ok {
        return Err(Trouble { why: a.text });
    }
    Ok(format!("'{name}' runs. ox stop ends it\n{}", a.text))
}

/// Whoever started this reads its output to the end, which wouldn't come while the keeper has a handle of it too.
#[cfg(windows)]
fn keep_own_output() {
    use std::{ffi::c_void, os::windows::io::AsRawHandle};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetHandleInformation(handle: *mut c_void, mask: u32, flags: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    for handle in [io::stdin().as_raw_handle(), io::stdout().as_raw_handle(), io::stderr().as_raw_handle()] {
        // SAFETY: it only clears a flag of a handle of this process, and an invalid one is refused.
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }
}
