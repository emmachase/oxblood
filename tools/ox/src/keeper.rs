//! The process that stays: it keeps the app's pipes open between calls of `ox`. The app itself never listens anywhere,
//! it reads commands from its input like in a terminal.

use std::{
    collections::hash_map::RandomState,
    fs::{self, File, OpenOptions},
    hash::{BuildHasher, Hasher},
    io::{self, BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, sync_channel},
    thread,
    time::{Duration, Instant},
};

use oxblood_drive::{Answered, Asked, answer_line, ask_line};

use crate::{
    args::{Trouble, trouble_with},
    lines::read_line,
    sessions::{Session, forget_session, sessions_folder},
};

/// Without a call for this long everything ends by itself.
const FORGOTTEN: Duration = Duration::from_secs(1800);
/// The app gets this long for one command, longer than any `--max` that makes sense.
pub const PATIENCE: Duration = Duration::from_secs(600);
const MOST: usize = 64 << 20;

struct Keeper {
    session: Session,
    folder: PathBuf,
    app: Child,
    /// What the app writes, line by line
    lines: Receiver<String>,
    asked: u64,
}

/// What the app came to when it was asked.
enum Got {
    Answer(String),
    Slow,
    Gone,
}

/// What `ox start` starts, detached. Ends together with the app.
pub fn keep(name: &str, program: &str, args: &[String]) -> Result<(), Trouble> {
    let folder = sessions_folder()?;
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let session = Session {
        name: name.to_owned(),
        port: door.local_addr()?.port(),
        token: new_token(),
        pid: std::process::id(),
        program: program.to_owned(),
    };

    let log = log_path(&folder, name);
    File::create(&log)?;
    // It ends when its input does, so nothing is left if this process dies
    let mut app = detached(&mut Command::new(program))
        .args(args)
        .arg("--drive")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(OpenOptions::new().append(true).open(&log)?)
        .spawn()
        .map_err(trouble_with(program))?;
    let lines = lines_of(&mut app);
    let mut k = Keeper { session, folder, app, lines, asked: 0 };
    let done = k.serve(door);
    k.end();
    // Whatever is left of it
    let _ = k.app.kill();
    let _ = k.app.wait();
    Ok(done?)
}

/// Keys from the system's random numbers, which nobody can guess from what's hashed with them.
fn new_token() -> String {
    let key = RandomState::new();
    (0..2)
        .map(|i| {
            let mut hasher = key.build_hasher();
            hasher.write_u64(i);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

/// Away from this terminal: Ctrl+C there doesn't reach it, and on Windows it opens no console window.
pub fn detached(command: &mut Command) -> &mut Command {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    #[cfg(windows)]
    {
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(command, CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
    }
    command
}

fn lines_of(app: &mut Child) -> Receiver<String> {
    // An app that prints a lot while nobody asks waits, as with any pipe
    let (to, lines) = sync_channel(1024);
    if let Some(out) = app.stdout.take() {
        thread::spawn(move || {
            let mut out = BufReader::new(out);
            let mut line = Vec::new();
            while matches!(out.read_until(b'\n', &mut line), Ok(n) if n > 0) {
                if line.last() == Some(&b'\n') {
                    line.pop();
                }
                if to.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                    return;
                }
                line.clear();
            }
        });
    }
    lines
}

pub fn log_path(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.log"))
}

impl Keeper {
    fn serve(&mut self, door: TcpListener) -> io::Result<()> {
        self.session.save(&self.folder)?;
        // Waiting for a caller has no time limit, waiting for the thread that does it has
        let (to, callers) = sync_channel(0);
        thread::spawn(move || {
            for caller in door.incoming().flatten() {
                if to.send(caller).is_err() {
                    return;
                }
            }
        });
        let mut last = Instant::now();
        while let Ok(caller) = callers.recv_timeout(FORGOTTEN.saturating_sub(last.elapsed())) {
            match self.answer(caller) {
                Ok(true) => last = Instant::now(),
                Ok(false) => break,
                // Somebody without the token, or gone in the middle of it
                Err(_) => {}
            }
        }
        Ok(())
    }

    /// One call: the token, a command, its answer. False when there's nothing left to keep.
    fn answer(&mut self, mut caller: TcpStream) -> io::Result<bool> {
        let mut bytes = Vec::new();
        let token = read_line(&mut caller, &mut bytes, 200, Duration::from_secs(2))?;
        if token.as_ref() != Some(&self.session.token) {
            return Ok(true);
        }
        // An empty call only asks whether somebody is here
        let Some(line) = read_line(&mut caller, &mut bytes, MOST, Duration::from_secs(10))? else { return Ok(true) };
        let Ok(asked) = Asked::parse(&line) else { return Ok(true) };
        let quits = asked.words.first().is_some_and(|verb| verb == "quit");
        self.asked += 1;
        let (mut text, goes_on) = match self.ask_app(&ask_line(self.asked, &asked.words, &asked.input)) {
            Got::Answer(text) => (text, !quits),
            Got::Slow => {
                let why = format!("the app hasn't answered for {} s. ox stop ends it", PATIENCE.as_secs());
                (answer_line(0, false, 0, &why, &[]), !quits)
            }
            Got::Gone => (answer_line(self.asked, false, 0, &self.how_it_ended(), &[]), false),
        };
        // Before the answer, so whoever got it can start the app again
        if !goes_on {
            self.end();
        }
        text.push('\n');
        // Whether or not the caller still listens
        let _ = caller.write_all(text.as_bytes());
        Ok(goes_on)
    }

    /// Writes a command and reads until its answer.
    fn ask_app(&mut self, line: &str) -> Got {
        let sent = self.app.stdin.as_mut().is_some_and(|input| input.write_all(format!("{line}\n").as_bytes()).is_ok());
        if !sent {
            return Got::Gone;
        }
        let until = Instant::now() + PATIENCE;
        loop {
            let text = match self.lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(text) => text,
                Err(RecvTimeoutError::Timeout) => return Got::Slow,
                Err(RecvTimeoutError::Disconnected) => return Got::Gone,
            };
            // What the app prints by itself goes to the log, late answers to nobody
            match Answered::parse(&text) {
                Ok(answer) if answer.id == self.asked => return Got::Answer(text),
                Ok(_) => {}
                Err(_) => self.log(&text),
            }
        }
    }

    fn log(&self, line: &str) {
        if let Ok(mut file) = OpenOptions::new().append(true).open(log_path(&self.folder, &self.session.name)) {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
    }

    fn how_it_ended(&mut self) -> String {
        let mut out = self.wait().map_or("the app closed its output".into(), exit_text);
        let log = fs::read(log_path(&self.folder, &self.session.name)).unwrap_or_default();
        let tail = last_lines(&String::from_utf8_lossy(&log), 15);
        if !tail.is_empty() {
            out += &format!(". It wrote:\n{tail}");
        }
        out
    }

    /// Up to 2 seconds for the app to end.
    fn wait(&mut self) -> Option<ExitStatus> {
        let until = Instant::now() + Duration::from_secs(2);
        loop {
            let exit = self.app.try_wait().ok()?;
            if exit.is_some() || Instant::now() >= until {
                return exit;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Closing the input asks the app to end, after 2 seconds it has to.
    fn end(&mut self) {
        forget_session(&self.folder, &self.session.name);
        self.app.stdin = None;
        self.wait();
    }
}

fn exit_text(exit: ExitStatus) -> String {
    #[cfg(unix)]
    if let Some(number) = std::os::unix::process::ExitStatusExt::signal(&exit) {
        return format!("the app was ended by signal {number}");
    }
    format!("the app ended with code {}", exit.code().unwrap_or(-1))
}

pub fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].iter().flat_map(|line| [line, "\n"]).collect()
}
