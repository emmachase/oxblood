use std::iter::once;
use std::thread;
use std::time::Duration;

use oxblood_core::Event;

use super::super::desk::mark_of;
use super::super::process::arguments_in;
use super::super::tests::{HiddenDesktop, events_until};
use super::super::{Options, seconds};
use super::*;

#[test]
fn arguments_come_back_as_they_were() {
    let all = [
        "plain",
        "",
        "two words",
        "C:\\folder\\",
        "C:\\my folder\\",
        "\"",
        "say \"hi\"",
        "\\\"",
        "a\\\\\"b",
        "tab\there",
        "ends \\\\",
        "--x=\"C:\\a b\\\"",
        "größe 😀",
        "\\",
        "%PATH%",
        "a&b|c^d",
        "'one'",
    ];
    // The first word of a line has rules of its own, so there's one before
    let line = wide(&format!("app.exe {}", command_line(&all)));
    // SAFETY: it ends in a 0
    assert_eq!(unsafe { arguments_in(line.as_ptr()) }, all);
    // As Microsoft writes them in the documentation of CommandLineToArgvW
    assert_eq!(command_line(&["a b", "c\\", "d e\\", "f\"g"]), r#""a b" c\ "d e\\" "f\"g""#);
    assert_eq!(command_line(&[]), "");
}

#[test]
fn what_windows_says_about_a_start() {
    assert_eq!(launched(true, 1223), Launched::Started);
    assert_eq!(launched(false, 1223), Launched::Refused);
    assert_eq!(launched(false, 2), Launched::Failed);
}

#[test]
fn starting_a_program_that_exists_and_one_that_doesnt() {
    // Hidden, and it ends at once
    let start = |file, arguments| launch(file, arguments, "C:\\Windows", "open", 0);
    assert_eq!(start("C:\\Windows\\System32\\cmd.exe", "/c exit"), Launched::Started);
    assert_eq!(start("C:\\Windows\\no such.exe", ""), Launched::Failed);
    assert!(env::current_exe().unwrap().to_string_lossy().ends_with(".exe"));
    is_elevated();
}

#[test]
fn a_new_instance_waits_for_the_one_that_started_it_others_hand_over() {
    let usual = GetThreadDesktop(GetCurrentThreadId());
    let desktop = HiddenDesktop::new();
    // Windows are only found on the desktop of the thread that looks
    assert_ne!(SetThreadDesktop(desktop.0), 0);
    let name = "relaunch-test";
    let mark = mark_of(name);
    let old = desktop.open(Options::default());
    // SAFETY: the name ends in a 0, and nobody else has what's made here
    let mutex = unsafe {
        let mutex = CreateMutexW(ptr::null(), 0, mark.as_ptr());
        SetPropW(old.handle(), mark.as_ptr(), 1);
        OwnedHandle::from_raw_handle(mutex)
    };
    assert!(!is_leaving(old.handle()));
    let new = desktop.open(Options::default());
    let is_answer = |e: &Event| matches!(e, Event::Answer { .. });
    assert!(!new.single(name));
    events_until(&old, is_answer);

    // This one goes 300 ms later
    mark_leaving(true);
    assert!(is_leaving(old.handle()));
    let start = seconds();
    let goes = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        drop(mutex);
    });
    assert!(new.single(name));
    goes.join().unwrap();
    let took = seconds() - start;
    assert!(took > 0.25 && took < 3.0, "{took}");
    assert!(!old.events().iter().any(is_answer));
    mark_leaving(false);
    assert!(!once(&old).chain(once(&new)).any(|w| is_leaving(w.handle())));
    drop((old, new));
    SetThreadDesktop(usual);
}
