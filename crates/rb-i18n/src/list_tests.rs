use super::*;

const THREE: [&str; 3] = ["Login", "Checkout", "Cart"];

#[test]
fn english_writes_the_serial_comma_and_the_unit_list_as_a_comma_join() {
    assert_eq!(
        format_list_in("en", &THREE, ListStyle::Conjunction),
        "Login, Checkout, and Cart"
    );
    assert_eq!(
        format_list_in("en", &["a", "b"], ListStyle::Conjunction),
        "a and b"
    );
    assert_eq!(
        format_list_in("en", &THREE, ListStyle::Unit),
        THREE.join(", "),
        "English unit lists read as the comma join they replace"
    );
}

#[test]
fn german_joins_the_last_unit_item_with_und_but_not_a_pair() {
    assert_eq!(
        format_list_in("de", &THREE, ListStyle::Unit),
        "Login, Checkout und Cart"
    );
    assert_eq!(format_list_in("de", &["a", "b"], ListStyle::Unit), "a, b");
    assert_eq!(
        format_list_in("de-AT", &["a", "b"], ListStyle::Conjunction),
        "a und b"
    );
}

#[test]
fn spanish_writes_e_before_an_i_sound() {
    assert_eq!(
        format_list_in("es", &["Login", "idea"], ListStyle::Conjunction),
        "Login e idea"
    );
    assert_eq!(
        format_list_in("es", &["Login", "Hijo"], ListStyle::Unit),
        "Login e Hijo"
    );
    assert_eq!(
        format_list_in("es", &["Login", "hielo"], ListStyle::Conjunction),
        "Login y hielo",
        "hie- and hia- are no i sound"
    );
    assert_eq!(
        format_list_in("es", &["idea", "Login"], ListStyle::Conjunction),
        "idea y Login",
        "only the item after the y counts"
    );
}

#[test]
fn french_joins_with_et() {
    assert_eq!(
        format_list_in("fr", &THREE, ListStyle::Conjunction),
        "Login, Checkout et Cart"
    );
    assert_eq!(format_list_in("fr", &["a", "b"], ListStyle::Unit), "a et b");
}

#[test]
fn the_pseudo_locale_and_an_unknown_language_write_english() {
    assert_eq!(
        format_list_in("en-XA", &THREE, ListStyle::Conjunction),
        "Login, Checkout, and Cart"
    );
    assert_eq!(
        format_list_in("zz", &THREE, ListStyle::Unit),
        "Login, Checkout, Cart"
    );
}

#[test]
fn no_item_is_empty_and_one_item_is_itself() {
    let none: [&str; 0] = [];
    assert_eq!(format_list_in("de", &none, ListStyle::Conjunction), "");
    assert_eq!(format_list_in("de", &["Login"], ListStyle::Unit), "Login");
    let owned = vec!["a".to_owned(), "b".to_owned()];
    assert_eq!(
        format_list_in("en", &owned, ListStyle::Unit),
        "a, b",
        "owned strings work alike"
    );
}
