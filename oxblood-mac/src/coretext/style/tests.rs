use super::*;

#[test]
fn weights_and_core_texts_numbers_for_them_lead_to_each_other() {
    assert_eq!([400.0, 700.0, 900.0].map(trait_of_weight), [0.0, 0.4, 0.62]);
    // In the middle between 0 and 0.23
    assert!((trait_of_weight(450.0) - 0.115).abs() < 0.0001);
    assert_eq!([0.0, 2000.0].map(trait_of_weight), [-0.8, 0.62]);
    for w in [100.0, 250.0, 400.0, 510.0, 700.0, 860.0, 900.0] {
        assert!((weight_of_trait(trait_of_weight(w)) - w).abs() < 0.01, "{w}");
    }
    assert_eq!([-1.0, 1.0].map(weight_of_trait), [100.0, 900.0]);
}

#[test]
fn the_nearest_style_is_the_one_css_would_take() {
    let of = |weight| FontStyle { weight, ..FontStyle::default() };
    let family = [
        of(300.0),
        of(400.0),
        of(700.0),
        FontStyle { italic: true, ..of(400.0) },
        FontStyle { width: -0.2, ..of(400.0) },
    ];
    let nearest = |weight| nearest_style(family, weight, false);
    assert_eq!([400.0, 500.0, 600.0, 900.0].map(nearest), [1, 1, 2, 2]);
    // Light text goes lighter first
    assert_eq!([350.0, 100.0].map(nearest), [0, 0]);
    // The only one that's slanted, whatever its weight
    assert_eq!(nearest_style(family, 700.0, true), 3);
    // Below 400 comes before above 500, but 500 before both
    assert_eq!(nearest_style([600.0, 300.0].map(of), 400.0, false), 1);
    assert_eq!(nearest_style([600.0, 300.0, 500.0].map(of), 400.0, false), 2);
}

#[test]
fn names_written_in_a_file_go_to_the_font_they_belong_to() {
    let names = |all: &[&str]| all.iter().map(|n| (*n).to_owned()).collect::<Vec<String>>();
    let own = |told: &str, written: &[Vec<String>], i, count| own_names(told.into(), written, i, count);
    // A file with one font, which may be listed once for each named style
    assert_eq!(own("Inter", &[names(&["Inter", "Inter Thin"])], 3, 9), ["Inter", "Inter Thin"]);
    // A collection
    let two = [names(&["A"]), names(&["A", "A Bold"])];
    assert_eq!(own("A", &two, 1, 2), ["A", "A Bold"]);
    // Nobody can tell which is which
    assert_eq!(own("A", &two, 1, 5), ["A"]);
    assert_eq!(own("A", &[], 0, 1), ["A"]);
}
