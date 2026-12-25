use crate::result::of;

#[test]
fn a_function_with_an_effect_that_is_not_known_is_named() {
    assert_eq!(of("function f() { return is_string(unserialize('')) ? 1 : 1; }"), "1, unknown: unserialize(): the classes in the text decide which code runs");
}

#[test]
fn a_method_of_an_interface_of_php_is_named() {
    assert_eq!(
        of("function g(Countable $all) { return $all->count(); } function f() { return is_int(g(unserialize(''))) ? 1 : 1; }"),
        "1, unknown: Countable::count(): the class of the object decides, unknown: unserialize(): the classes in the text decide which code runs"
    );
}
