use std::path::Path;

use crate::{
    args::*,
    keeper::last_lines,
    lines::take_line,
    new::{app_name, manifest},
    pack::kind_at,
    sessions::Session,
};

fn words<const N: usize>(words: [&str; N]) -> Vec<String> {
    words.map(String::from).to_vec()
}

#[test]
fn options_of_ox_stand_before_the_command() {
    let a = Args::parse(&words(["-s", "two", "--json", "click", "#a", "--double", "-s"])).unwrap();
    assert!(a.session.as_deref() == Some("two") && a.json && a.words == ["click", "#a", "--double", "-s"]);
    assert!(Args::parse(&[]).unwrap().words.is_empty());
}

#[test]
fn a_sessions_name_cant_leave_its_folder() {
    assert!(is_name("my-app_2") && !is_name("../x") && !is_name("a b") && !is_name(""));
    assert!(Args::parse(&words(["-s", "../x", "snap"])).is_err());
    assert!(Args::parse(&words(["-s"])).is_err());
}

#[test]
fn a_session_is_named_after_its_program() {
    assert_eq!(name_of("C:\\apps\\My App.exe"), "My-App");
    assert_eq!(name_of("build/tasks"), "tasks");
    assert_eq!(name_of("x/"), "app");
}

#[test]
fn a_programs_name_may_have_any_letters() {
    assert_eq!(name_of("C:\\apps\\Größe.exe"), "Gr--e");
    assert_eq!(name_of("/opt/日本"), "--");
    assert_eq!(name_of("a/🩸.exe"), "-");
}

#[test]
fn files_stay_on_this_side() {
    let mut shot = words(["shot", "--of", "#a", "out/x.png", "--zoom=2"]);
    assert_eq!(take_file(&mut shot), Ok(Files::Write("out/x.png".into())));
    assert_eq!(shot, ["shot", "--of", "#a", "--zoom=2"]);
    let mut replay = words(["replay", "steps.jsonl"]);
    assert_eq!(take_file(&mut replay), Ok(Files::Read("steps.jsonl".into())));
    assert_eq!(replay, ["replay"]);
    let mut click = words(["click", "logo.png"]);
    assert!(take_file(&mut click) == Ok(Files::None) && click.len() == 2);
    assert!(take_file(&mut words(["shot"])).is_err());
}

#[test]
fn a_session_survives_its_file() {
    let s =
        Session { name: "a".into(), port: 51234, token: "00ff".into(), pid: 77, program: "C:\\a b\\\"x\".exe".into() };
    let back = Session::from_json("a", &s.to_json()).unwrap();
    assert!(back.port == 51234 && back.pid == 77 && back.token == "00ff" && back.program == s.program);
    assert!(Session::from_json("a", "{}").is_err());
    assert!(Session::from_json("a", "").is_err());
}

#[test]
fn lines_come_out_whole_whatever_pieces_they_came_in() {
    let mut bytes = b"on".to_vec();
    let mut from = 0;
    assert_eq!(take_line(&mut bytes, &mut from), None);
    assert_eq!(from, 2);
    bytes.extend_from_slice(b"e\ntwo\nth");
    assert_eq!(take_line(&mut bytes, &mut from).as_deref(), Some("one"));
    assert_eq!(take_line(&mut bytes, &mut from).as_deref(), Some("two"));
    assert_eq!(take_line(&mut bytes, &mut from), None);
}

#[test]
fn the_end_of_a_log_has_no_empty_lines() {
    assert_eq!(last_lines("a\n\nb\nc\n\n", 2), "b\nc\n");
    assert_eq!(last_lines("", 2), "");
}

#[test]
fn a_folders_name_becomes_that_of_a_crate() {
    assert_eq!(app_name("C:\\code\\My App-2"), "my_app_2");
    assert_eq!(app_name("2048"), "app_2048");
    assert_eq!(app_name("ox"), "ox_app");
    let text = manifest("x", Path::new("/a \"b\""));
    assert!(text.starts_with("[package]\nname = \"x\"\n"));
    assert!(!text.contains('@') && text.contains("\\\"b\\\""), "{text}");
}

#[test]
fn the_kind_of_a_program_is_found_in_its_header() {
    let mut exe = vec![0; 300];
    exe[..2].copy_from_slice(b"MZ");
    exe[60] = 0x80;
    exe[128..130].copy_from_slice(b"PE");
    exe[152] = 0x0b;
    exe[153] = 0x02;
    assert_eq!(kind_at(&exe), Ok(220));
    assert!(kind_at(&exe[..100]).is_err());
    exe[152] = 0;
    assert!(kind_at(&exe).is_err());
}
