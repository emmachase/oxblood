use super::*;

#[test]
fn where_the_program_is_also_with_a_new_file_in_its_place() {
    assert_eq!(without_deleted("/opt/an app (deleted)"), "/opt/an app");
    assert_eq!(without_deleted("/opt/app"), "/opt/app");
    assert!(program_file().starts_with('/'));
}

#[test]
fn a_program_gets_its_arguments_as_they_are_and_one_that_doesnt_exist_isnt_started() {
    // It ends with 7 when they are what they should be
    let check = "[ \"$1\" = 'two words' ] && [ \"$2\" = '' ] && [ \"$3\" = 'a\"b\\' ] && exit 7";
    let mut child = start_program("/bin/sh", &["-c", check, "sh", "two words", "", "a\"b\\"]).unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(7));
    assert!(start_program::<&str>("/no/such program", &[]).is_none());
}
