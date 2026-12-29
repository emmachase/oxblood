use super::*;

fn refused(line: &str) -> String {
    Command::parse(&split_words(line)).unwrap_err().why
}

#[test]
fn words_and_flags_are_told_apart() {
    let c = Command::parse(&split_words("shot out.png --of 'button \"Save\"' --zoom=3")).unwrap();
    assert!(c.verb == "shot" && c.words == ["out.png"] && c.value("of") == Some("button \"Save\""));
    assert!(c.number("zoom", 1.0).unwrap() == 3.0 && c.number("pad", 4.0).unwrap() == 4.0);
}

#[test]
fn strip_leaves_the_flags_of_its_action_alone() {
    let c = Command::parse(&split_words("strip a.png --every 50 click '#x' --double")).unwrap();
    assert!(c.words == ["a.png", "click", "#x", "--double"] && c.value("every") == Some("50"));
}

#[test]
fn mistakes_in_commands_say_whats_right() {
    assert_eq!(refused("clik '#a'"), "there's no 'clik'. Did you mean click? help lists everything");
    assert_eq!(refused("click '#a' --triple"), "click has no --triple: click <sel> [--double] [--right] [--at x,y]");
    assert_eq!(refused("shot a.png --zoom"), "--zoom needs a value: shot <out.png> [--of sel] [--pad n] [--zoom n]");
    assert_eq!(
        refused("click"),
        "click needs more: click <sel> [--double] [--right] [--at x,y]\n# starts a comment in most shells, quote selectors: '#save'"
    );
}

#[test]
fn words_survive_being_joined_and_split() {
    let words = ["type", "#name", "it's", "say \"hi\"", "it's \"it\"", "", "ä b"].map(String::from);
    assert_eq!(split_words(&join_words(&words)), words);
}

#[test]
fn keys_know_their_modifiers_and_what_they_type() {
    let s = Stroke::parse("ctrl+Shift+s").unwrap();
    assert!(s.key == Key::S && s.mods == Mods { ctrl: true, shift: true, ..Mods::DEFAULT } && s.text.is_empty());
    assert_eq!(Stroke::parse("shift+a").unwrap().text, "A");
    assert_eq!(Stroke::parse("7").unwrap().key, Key::D7);
    assert_eq!(Stroke::parse("space").unwrap().text, " ");
    assert!(Stroke::parse("hello").unwrap_err().why.starts_with("there's no key 'hello'."));
}

#[test]
fn a_swapped_letter_is_one_mistake() {
    assert_eq!(damerau_levenshtein("--depht", "--depth"), 1);
    assert_eq!(damerau_levenshtein("kitten", "sitting"), 3);
    assert_eq!(damerau_levenshtein("", "abc"), 3);
}
