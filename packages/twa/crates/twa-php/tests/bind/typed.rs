use crate::result::of;

#[test]
fn a_result_takes_the_type_of_its_function() {
    assert_eq!(of("function g(): float { return 1; } function f() { return g(); }"), "1.0");
}

#[test]
fn a_result_without_a_value_is_null() {
    assert_eq!(of("function g(): ?int { return $x; } function f() { return g(); }"), "null");
}

#[test]
fn a_result_of_a_wrong_type_gives_no_value() {
    assert_eq!(of("class A {} function g(): int { return new A; } function f() { return g(); }"), "");
}

#[test]
fn an_argument_takes_the_type_of_its_parameter() {
    assert_eq!(of("function g(float $x) { return $x; } function f() { return g(1); }"), "1.0");
}

#[test]
fn a_value_that_is_not_there_is_null_for_a_parameter() {
    assert_eq!(of("function g($x = 5) { return $x; } function f() { return g($y); }"), "null");
}

#[test]
fn a_value_for_a_reference_is_unknown() {
    assert_eq!(
        of("function g(&$x) { return 1; } function f() { return g(5); }"),
        "null, false, true, int, float, text, array, object, closure, unknown: a value for a parameter that takes a reference"
    );
}

#[test]
fn a_variable_that_is_not_there_is_the_same_as_null() {
    assert_eq!(of("function f() { return $x === null; }"), "true");
}

#[test]
fn a_variable_of_one_branch_can_be_null() {
    assert_eq!(of("function f() { if ($_GET) { $x = 1; } return [$x][0]; }"), "null, 1");
}

#[test]
fn a_property_with_a_type_keeps_only_an_object_of_the_type_after_unknown_code() {
    let source = "class A { public ?B $own = null; } class B {} class C {} function f() { $x = new A; unknown([$x, new C]); return $x->own; }";

    assert_eq!(of(source), "null, a B, unknown: the function unknown");
}

#[test]
fn a_property_with_a_type_keeps_only_an_object_of_the_type_when_unknown_code_has_a_reference() {
    let source = "class A { public ?B $own = null; } class B {} class C {} function f() { $x = new A; $c = new C; unknown([$x, &$c]); return $x->own; }";

    assert_eq!(of(source), "null, a B, unknown: the function unknown");
}

#[test]
fn a_text_for_a_function_or_a_number_can_become_a_number() {
    assert_eq!(of("function g(callable|int $x) { return $x; } function f() { return g('5'); }"), "int, text");
}
