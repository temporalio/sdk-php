use crate::result::of;

#[test]
fn a_function_without_a_result_gives_null() {
    assert_eq!(of("function g() {} function f() { return g() ?? 5; }"), "5");
}

#[test]
fn a_method_of_two_classes_has_both_answers() {
    let source = "class A { function m() { return 1; } } class B { function m() { return 2; } } function g($x) { return $x ? new A : new B; } function f() { return g(json_decode(''))->m(); }";

    assert_eq!(of(source), "1, 2");
}

#[test]
fn an_unknown_call_changes_its_object() {
    let source = "class A { public $x = 1; function __call($n, $a) { h($this); } } function f() { $a = new A; $a->m(); return $a->x; }";

    assert_eq!(of(source), "null, false, true, int, float, text, array, object, closure, unknown: the function h, unknown: the method A::m");
}
