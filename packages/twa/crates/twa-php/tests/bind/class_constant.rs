use crate::result::of;

#[test]
fn static_is_the_called_class() {
    assert_eq!(
        of("class A { const X = 1; static function x() { return static::X; } } class B extends A { const X = 2; } function f() { return [A::x(), B::x()]; }"),
        "[1, 2]"
    );
}

#[test]
fn a_text_names_the_class() {
    assert_eq!(of("class A { const X = 1; } function f() { $a = 'A'; return $a::X; }"), "1");
}

#[test]
fn an_object_gives_its_class() {
    assert_eq!(of("class A { const X = 1; } function f() { $a = new A; return [$a::X, $a::class]; }"), "[1, 'A']");
}

#[test]
fn an_object_of_an_open_class_has_a_constant_only_if_each_class_agrees() {
    assert_eq!(of("class A { const X = 1; } class B extends A { const X = 1; } class C { static A $a; } function f() { $a = C::$a; return $a::X; }"), "1");
}

#[test]
fn a_constant_with_a_name_that_is_not_known_is_unknown() {
    assert_eq!(
        of("class A { const X = 1; } function f() { $x = time() > 1 ? 'X' : 'Y'; return A::{$x} === 1; }"),
        "false, true, unknown: a constant with a name that is not known"
    );
}
