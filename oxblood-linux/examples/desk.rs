//! Uses the bus without a window: does what each line of its input says and prints what it's told. For
//! `tools/linux/fake_desktop.py`.

use oxblood_core::{Answer, Event, FileKind, Question};
use oxblood_linux::bus::{self, Desk, Icon};
use oxblood_linux::wayland::{PollFd, seconds, sleep_on};
use std::io::BufRead;

fn main() {
    let mut desk = Desk::open();
    desk.settle(1.0);
    println!("open {}", desk.is_open());
    while listen_once(&mut desk) {}
    drop(desk);
    println!("closed");
}

/// False when the input ended.
fn listen_once(desk: &mut Desk) -> bool {
    for e in desk.take() {
        match e {
            bus::Event::Of(Event::Dark(on)) => println!("dark {on}"),
            bus::Event::Of(Event::ReducedMotion(on)) => println!("reduced {on}"),
            bus::Event::Of(Event::Answer { key, answer }) => match answer {
                Answer::Paths(paths) => println!("{key} paths {}", paths.join("|")),
                Answer::Item(n) => println!("{key} item {n}"),
                Answer::Cancelled => println!("{key} cancelled"),
            },
            bus::Event::Of(_) => {}
            bus::Event::Token { token, now } => println!("token {token} {now}"),
        }
    }
    let mut fds = vec![PollFd { fd: 0, events: 1, revents: 0 }];
    fds.extend(desk.wait_entry());
    sleep_on(&mut fds, desk.next_due() - seconds());
    desk.turn();
    if fds[0].revents == 0 {
        return true;
    }
    // All that's there, since nothing wakes us for what stays in the buffer
    let mut input = std::io::stdin().lock();
    let bytes = input.fill_buf().unwrap_or_default().to_vec();
    input.consume(bytes.len());
    for line in String::from_utf8_lossy(&bytes).lines() {
        obey(desk, &line.split(' ').collect::<Vec<_>>());
    }
    !bytes.is_empty()
}

fn obey(desk: &mut Desk, words: &[&str]) {
    let kinds = vec![FileKind { name: "Pictures".into(), endings: vec!["png".into(), "jpg".into()] }];
    match words[0] {
        "open" => {
            let q = Question::OpenFile { title: "Open some".into(), kinds, many: true, folder: "/tmp".into() };
            ask(desk, words[1], &q);
        }
        "save" => {
            let q = Question::SaveFile { title: "Save".into(), kinds, name: "data.json".into(), folder: String::new() };
            ask(desk, words[1], &q);
        }
        "folder" => ask(desk, words[1], &Question::PickFolder { title: "Where".into(), folder: String::new() }),
        "notify" => desk.notify(words[1], "Done & dusted", "It took <1 s", &words[2..]),
        "reveal" => desk.reveal(words[1]),
        "tray" => {
            // 1 by 1 pixel, half see-through
            let icon = Icon { w: 1, h: 1, rgba: vec![1, 2, 3, 128] };
            desk.tray("tray", words[1], &["&Show", "", "Quit"], icon);
        }
        "no-tray" => desk.no_tray(),
        "single" => println!("single {}", desk.single(words[1])),
        "login" => {
            let started = bus::start_at_login(words[1], words[2] == "on", "--hidden");
            println!("login {started} {}", bus::starts_at_login(words[1]));
        }
        _ => println!("what is {}?", words[0]),
    }
}

fn ask(desk: &mut Desk, key: &str, question: &Question) {
    if !desk.ask_file(key, question, "wayland:abc") {
        println!("{key}: nobody to ask");
    }
}
