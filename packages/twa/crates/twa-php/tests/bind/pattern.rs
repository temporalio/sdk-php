use crate::result::of;

#[test]
fn each_pattern_calls_its_callback() {
    let source = "function f() { return preg_replace_callback_array(['/a/' => fn ($m) => first(), '/b/' => 'g'], 'ab'); } function g() { return second(); }";

    assert_eq!(of(source), "null, text, array, unknown: the function first, unknown: the function second");
}

#[test]
fn a_list_of_patterns_that_is_not_known_keeps_the_function() {
    assert_eq!(of("function f($all) { return preg_replace_callback_array($all, 'ab'); }"), "null, text, array");
}
