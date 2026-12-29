use super::*;

#[test]
fn strings_come_back_as_they_were() {
    let text = "a\"\\/\u{1}\u{8}\t\n\u{1f}ä\u{2028}🩸";
    let mut out = String::new();
    push_str(&mut out, text);
    assert_eq!(out, "\"a\\\"\\\\/\\u0001\\b\\t\\n\\u001fä\u{2028}🩸\"");
    assert_eq!(Cursor::new(&out).as_str().unwrap(), text);
    assert_eq!(Cursor::new(r#""\ud83e\ude78 \ud83e""#).as_str().unwrap(), "🩸 \u{fffd}");
}

#[test]
fn fields_are_found_behind_any_others() {
    let c = Cursor::new(r#" {"a": {"id": [1, {"x": "}"}], "b": -1.5e3}, "n": null, "id" : 7 , "l": [ "x", "y" ]}"#);
    assert_eq!(c.opt_u64("id"), Ok(Some(7)));
    assert!(c.opt_u64("n") == Ok(None) && c.opt_u64("none") == Ok(None));
    assert!(c.field("a").unwrap().field("b").unwrap().as_u64().is_err());
    let mut list = c.field("l").unwrap();
    let mut words = Vec::new();
    while let Some(word) = list.next_elem().unwrap() {
        words.push(word.as_str().unwrap());
    }
    assert_eq!(words, ["x", "y"]);
}

#[test]
fn what_isnt_json_is_refused() {
    for text in [
        "",
        "{",
        "{\"a\" 1}",
        "{\"a\":01,\"b\":1}",
        "{\"a\":tru,\"b\":1}",
        "{\"a\":\"\n\",\"b\":1}",
        "{\"a\":1 \"b\":1}",
    ] {
        assert!(Cursor::new(text).field("b").is_err(), "{text}");
    }
    let deep = format!("{{\"a\":{}", "[".repeat(100_000));
    assert!(Cursor::new(&deep).field("b").is_err());
}
