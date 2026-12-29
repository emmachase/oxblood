use std::rc::Rc;

use crate::*;

#[test]
fn only_web_and_mail_addresses_are_opened() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    assert!(ui.open_url("HTTPS://blood-lang.org/a?b=c"));
    assert!(ui.open_url("mailto:a@b.c") && ui.open_url("http://localhost:8000"));
    let bad = ["", "calc.exe", "file:///c:/windows/system32/calc.exe", "https:/a", "-https://a", "javascript:alert(1)"];
    for url in bad {
        assert!(!ui.open_url(url));
    }
    assert_eq!(ui.requests.len(), 3);
    assert!(matches!(&ui.requests[0], Request::OpenUrl(url) if url == "HTTPS://blood-lang.org/a?b=c"));
}

#[test]
fn a_title_is_asked_for() {
    let mut ui = Ui::new(Rc::new(MonoFonts));
    ui.set_title("notes.txt - Editor");
    assert!(matches!(&ui.requests[..], [Request::Title(title)] if title == "notes.txt - Editor"));
}
