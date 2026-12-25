use crate::result::of;

#[test]
fn a_function_that_writes_a_global_changes_the_variable_of_the_file() {
    assert_eq!(of("$x = 1; function g() { global $x; $x = 2; } g(); function f() { global $x; return $x === 1; }"), "false, true");
}

#[test]
fn a_variable_of_a_function_is_not_a_global() {
    assert_eq!(of("function g() { global $x; $x = 2; } function f() { $x = 1; g(); return $x; }"), "1");
}

#[test]
fn globals_by_name_reach_the_same_value() {
    assert_eq!(of("function g() { $GLOBALS['x'] = 2; } function f() { $GLOBALS['x'] = 1; g(); return $GLOBALS['x'] === 1; }"), "false, true");
}
