use crate::result::of;

const ANY: &str = "absent, null, false, true, int, float, text, array, object, closure";

#[test]
fn an_unknown_function_can_change_a_variable_that_it_gets() {
    assert_eq!(of("function f() { $a = 1; $m = json_decode(''); $m($a); return $a; }"), format!("{ANY}, unknown: a callable value that is not known"));
}

#[test]
fn an_unknown_function_can_keep_a_reference_to_a_variable() {
    let source = "function f() { $a = 1; $m = json_decode(''); $m($a); $a = 2; g($m); return $a; } function g($m) { $m(); }";

    assert_eq!(of(source), format!("{ANY}, unknown: a callable value that is not known"));
}

#[test]
fn a_function_that_takes_a_value_leaves_the_variable() {
    let source = "interface A { function m($x); } function f() { $a = 1; $m = json_decode(''); if ($m instanceof A) { $m->m($a); } return $a; }";

    assert_eq!(of(source), "1, unknown: the method A::m without a body");
}

#[test]
fn call_user_func_gives_a_value() {
    assert_eq!(of("function f() { $a = 1; $m = json_decode(''); call_user_func($m, $a); return $a; }"), "1, unknown: a callable value that is not known");
}

#[test]
fn a_variable_with_an_unknown_name_can_be_each_variable() {
    let source = "function f() { $a = 1; $m = json_decode(''); $b = 3; $$m =& $b; $a = 2; $b = 4; return $a; }";

    assert_eq!(of(source), format!("{ANY}, unknown: a variable with a name that is not known"));
}

#[test]
fn a_destructor_leaves_a_variable() {
    let source = "class A { function __destruct() {} } function f() { $a = 1; $x = new A; return $a; }";

    assert_eq!(of(source), "1, unknown: the time of the call of A::__destruct");
}

#[test]
fn an_object_as_a_name_runs_its_code() {
    let source =
        "class A { public $n = 1; function __toString() { $this->n = 2; return 'n'; } } function f() { $a = new A; (new A)->{$a} ?? 0; return $a->n === 1; }";

    assert_eq!(of(source), "false, true, unknown: a property with a name that is not known");
}
