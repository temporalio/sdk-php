use crate::result::of;

#[test]
fn a_value_of_an_enum_names_its_class() {
    assert_eq!(of("enum C { case A; public static function read() { return 3; } } function f() { $case = C::A; return $case::read(); }"), "3");
}

#[test]
fn a_text_names_the_class_of_a_static_method() {
    assert_eq!(of("class A { public static function read() { return 3; } } function f() { $class = 'A'; return $class::read(); }"), "3");
}
