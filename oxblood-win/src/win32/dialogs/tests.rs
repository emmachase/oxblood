use super::*;

#[test]
fn the_texts_of_a_dialog_and_which_are_left_out() {
    let kind = |name: &str, endings: &[&str]| FileKind {
        name: name.into(),
        endings: endings.iter().map(|ending| (*ending).into()).collect(),
    };
    let kinds = [kind("Pictures", &["png", "jpg"]), kind("All", &[])];
    let ask = DialogAsk::new("", "C:/ä", "x", &kinds, 0, true);
    assert_eq!((&ask.title, &ask.folder), (&None, &Some(wide("C:\\ä"))));
    assert_eq!((&ask.name, &ask.ending), (&Some(wide("x")), &Some(wide("png"))));
    assert_eq!(ask.kinds, [(wide("Pictures"), wide("*.png;*.jpg")), (wide("All"), wide("*.*"))]);
    assert_eq!(DialogAsk::new("", "", "", &kinds[1..], 0, true).ending, None);
}
