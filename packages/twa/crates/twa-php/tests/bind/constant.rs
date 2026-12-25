use crate::result::of;

#[test]
fn a_constant_of_php_has_its_value() {
    assert_eq!(of("function f() { return E_NOTICE; }"), "8");
}

#[test]
fn a_text_of_the_environment_has_only_its_type() {
    assert_eq!(of("function f() { return PHP_EOL; }"), "text");
}

#[test]
fn a_constant_of_the_project_has_its_value() {
    assert_eq!(of("const X = 1 + 2; function f() { return X; }"), "3");
}

#[test]
fn a_constant_of_define_has_its_value() {
    assert_eq!(of("if (!defined('X')) { define('X', ['a' => 1]); } function f() { return X['a']; }"), "1");
}

#[test]
fn a_constant_of_a_namespace_comes_before_the_global_one() {
    assert_eq!(of("namespace { const X = 1; const Y = 1; } namespace A { const X = 2; } namespace { function f() { return [\\A\\X, X]; } }"), "[2, 1]");
}

#[test]
fn a_constant_with_two_definitions_has_both_values() {
    assert_eq!(of("if (time() > 1) { define('X', 1); } else { define('X', 2); } function f() { return X; }"), "1, 2");
}

#[test]
fn a_constant_with_a_value_from_a_call_is_open() {
    assert_eq!(of("define('X', getenv('X')); function f() { return X; }"), "null, false, true, int, float, text, array, object, closure");
}

#[test]
fn a_constant_without_a_definition_is_unknown() {
    assert_eq!(of("function f() { return X === null; }"), "false, true, unknown: the constant X");
}

#[test]
fn a_constant_uses_a_different_constant() {
    assert_eq!(of("const X = 1; const Y = [X, E_NOTICE]; function f() { return Y[1] - Y[0]; }"), "7");
}
