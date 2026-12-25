use crate::result::of;

#[test]
fn a_known_list_gives_each_argument() {
    assert_eq!(of("function g(...$list) { return max(...$list); } function f() { return g(1, 5); }"), "1, 5");
}

#[test]
fn a_list_that_is_not_known_gives_no_arguments() {
    let any = "null, false, true, int, float, text, array, object, closure, unknown: the arguments of max";

    assert_eq!(of("function f() { return max(...$_GET); }"), any);
}

#[test]
fn a_spread_keeps_the_order_of_the_items() {
    assert_eq!(of("function g($x) { return $x; } function f() { return g(...[1 => 5, 0 => 6]); }"), "5, 6");
}

#[test]
fn a_spread_gives_values_of_the_type_of_the_parameter() {
    assert_eq!(of("function g(int $x) { return $x; } function f() { return g(...['5']); }"), "int");
}

#[test]
fn a_spread_of_an_open_array_for_a_parameter_with_a_type_is_unknown() {
    let source = "function g(int $x) { return $x; } function f() { return g(...$_GET); }";

    assert_eq!(of(source), "null, false, true, int, float, text, array, object, closure, unknown: a spread for a parameter with a type");
}

#[test]
fn an_item_without_a_name_after_a_name_can_raise() {
    assert_eq!(of("function g($x, $y = 0) { return 1; } function f() { try { return g(...['y' => 1, 4]); } catch (Error $e) { return 2; } }"), "1, 2");
}

#[test]
fn a_spread_can_raise() {
    assert_eq!(of("function g($x) { return 1; } function f() { try { return g(...$_GET); } catch (Error $e) { return 2; } }"), "1, 2");
}
