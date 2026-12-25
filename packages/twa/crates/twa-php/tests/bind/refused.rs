use crate::result::of;

#[test]
fn a_second_write_of_a_readonly_property_is_unknown() {
    let source =
        "class A { function __construct(public readonly int $x) {} function g() { $this->x = 2; } } function f() { $a = new A(1); $a->g(); return $a->x; }";

    assert_eq!(of(source), "int, unknown: a change of the readonly property A::x");
}

#[test]
fn an_object_with_a_destructor_is_unknown() {
    assert_eq!(of("class A { function __destruct() {} } function f() { return new A; }"), "new A, unknown: the time of the call of A::__destruct");
}

#[test]
fn a_class_without_its_parent_is_unknown() {
    let source = "class A extends B {} function f() { return new A; }";

    assert_eq!(of(source), "null, false, true, int, float, text, array, object, closure, unknown: the class absent: B");
}

#[test]
fn an_enum_with_two_equal_values_is_unknown() {
    let source = "enum E: string { case A = 'a'; case B = 'a'; } function f() { return E::A; }";

    assert_eq!(of(source), "null, false, true, int, float, text, array, object, closure, unknown: an enum with cases that PHP can refuse");
}

#[test]
fn this_in_a_static_method_is_unknown() {
    let source = "class A { static function g() { return $this; } } function f() { return A::g(); }";

    assert_eq!(of(source), "null, false, true, int, float, text, array, object, closure, unknown: $this without an object");
}

#[test]
fn a_second_call_of_a_constructor_is_unknown() {
    let source = "class A { function __construct(public int $x) {} } function f() { $a = new A(1); $a->__construct(2); return $a->x; }";

    assert_eq!(of(source), "int, unknown: a constructor of an object that is there already");
}

#[test]
fn a_name_of_an_argument_that_does_not_fit_is_unknown() {
    let source = "function g($x) { return $x; } function f() { return g(y: 1); }";

    assert_eq!(of(source), "null, false, true, int, float, text, array, object, closure, unknown: a name for an argument that does not fit");
}

#[test]
fn a_reference_to_a_value_of_a_different_type_is_unknown() {
    let source = "function g(int &$x) { return $x; } function f() { $a = 'a'; return g($a); }";

    assert_eq!(of(source), "null, false, true, int, float, text, array, object, closure, unknown: a reference to a value of a different type");
}
