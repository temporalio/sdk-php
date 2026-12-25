use crate::result::of;

#[test]
fn a_function_of_a_known_library_needs_no_source() {
    assert_eq!(of("function f() { return Symfony\\Component\\Uid\\Ulid::generate(); }"), "text");
}

#[test]
fn an_object_of_a_known_library_needs_no_source() {
    assert_eq!(of("function f() { return (new Symfony\\Component\\Uid\\UuidV4)->toRfc4122(); }"), "text");
}

#[test]
fn a_function_of_another_absent_class_is_unknown() {
    assert_eq!(of("function f() { Acme\\One::go(); return 1; }"), "1, unknown: the class absent: Acme\\One");
}
