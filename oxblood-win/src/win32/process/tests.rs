use super::*;

#[test]
fn words_of_a_command_line() {
    assert!(has_word("\"C:\\a b\\app.exe\" --drive x", "--drive"));
    assert!(!has_word("app.exe --driver", "--drive"));
}
