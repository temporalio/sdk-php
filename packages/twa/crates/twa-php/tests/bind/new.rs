use crate::result::of;

#[test]
fn a_name_for_a_class_without_a_constructor_is_unknown() {
    assert_eq!(
        of("class A {} function f() { return new A(x: 1); }"),
        "null, false, true, int, float, text, array, object, closure, unknown: a name for an argument of A"
    );
}

#[test]
fn a_property_without_a_type_starts_as_null() {
    assert_eq!(of("class A { public $x; public int $y; } function f() { return (new A)->x; }"), "null");
}
