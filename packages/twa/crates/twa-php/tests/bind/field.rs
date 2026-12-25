use crate::result::of;

fn read(class: &str) -> String {
    of(&format!("final class A {{ {class} }} function f() {{ $a = json_decode(''); if ($a instanceof A) {{ return isset($a->x); }} return 0; }}"))
}

#[test]
fn a_property_without_a_value_can_be_absent() {
    assert_eq!(read("public int $x;"), "false, true, 0");
}

#[test]
fn a_property_with_a_default_is_there() {
    assert_eq!(read("public int $x = 1;"), "true, 0");
}

#[test]
fn a_promoted_property_of_an_object_from_outside_can_be_absent() {
    assert_eq!(read("function __construct(public int $x) {}"), "false, true, 0");
}

#[test]
fn a_property_that_the_constructor_sets_can_be_absent_in_an_object_from_outside() {
    assert_eq!(read("public int $x; function __construct() { $this->x = 1; }"), "false, true, 0");
}

#[test]
fn a_property_that_the_constructor_can_leave_can_be_absent() {
    assert_eq!(read("public int $x; function __construct($y) { if ($y) { $this->x = 1; } }"), "false, true, 0");
}

#[test]
fn a_property_of_a_class_with_a_getter_is_not_decided() {
    assert_eq!(
        of("class A { function __get($name) { return 1; } } function f() { return (new A)->x === null; }"),
        "false, true, unknown: the property x through A::__get"
    );
}
