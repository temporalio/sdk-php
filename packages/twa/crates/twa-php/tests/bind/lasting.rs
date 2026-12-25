use crate::result::of;

#[test]
fn a_static_variable_of_a_function_keeps_its_value() {
    let source = "function g($x) { static $n = 0; if ($x) { $n = $x; } return $n; } function f() { g(5); return g(0) === 6; }";

    assert_eq!(of(source), "false, true");
}

#[test]
fn two_closures_of_one_place_have_their_own_static_variables() {
    let maker = "function g() { return function ($x) { static $n = 0; if ($x) { $n = $x; } return $n; }; }";

    assert_eq!(
        of(&format!("{maker} function f() {{ $a = g(); $b = g(); $a(5); return $b(0) === 5; }}")),
        "false, true, unknown: a static variable of a closure"
    );
}
