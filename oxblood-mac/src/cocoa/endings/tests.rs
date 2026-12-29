use super::*;

#[test]
fn one_kind_for_any_file_allows_all_of_them() {
    let kind = |name: &str, endings: &[&str]| FileKind {
        name: name.into(),
        endings: endings.iter().map(|e| (*e).into()).collect(),
    };
    let pictures = || kind("Pictures", &["png", "jpg"]);
    assert_eq!(endings_of(&[pictures(), kind("More", &["jpg", "gif"])]), ["png", "jpg", "gif"]);
    assert!(endings_of(&[pictures(), kind("All", &["*"])]).is_empty());
    assert!(endings_of(&[pictures(), kind("All", &[])]).is_empty());
}
