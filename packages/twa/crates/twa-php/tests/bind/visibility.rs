use crate::result::of;

const CLASS: &str = "class A { private const C = 1; private static int $s = 2; private function m() { return 3; } private static function t() { return 4; } function own() { return [self::C, self::$s, $this->m(), self::t()]; } }";

#[test]
fn a_class_reads_its_private_parts() {
    assert_eq!(of(&format!("{CLASS} function f() {{ return (new A)->own(); }}")), "[1, int, 3, 4]");
}

#[test]
fn a_private_method_is_not_visible_outside() {
    assert_eq!(
        of(&format!("{CLASS} function f() {{ return (new A)->m(); }}")),
        "null, false, true, int, float, text, array, object, closure, unknown: the method A::m that is not visible here"
    );
}

#[test]
fn a_private_static_method_is_not_visible_outside() {
    assert_eq!(
        of(&format!("{CLASS} function f() {{ return A::t(); }}")),
        "null, false, true, int, float, text, array, object, closure, unknown: the method A::t that is not visible here"
    );
}

#[test]
fn a_private_constant_is_not_visible_outside() {
    assert_eq!(
        of(&format!("{CLASS} function f() {{ return A::C; }}")),
        "null, false, true, int, float, text, array, object, closure, unknown: a constant that is not visible here"
    );
}

#[test]
fn a_private_static_property_is_not_visible_outside() {
    assert_eq!(
        of(&format!("{CLASS} function f() {{ return A::$s; }}")),
        "null, false, true, int, float, text, array, object, closure, unknown: a static property that is not visible here"
    );
}

#[test]
fn a_private_method_of_the_scope_is_first() {
    let classes =
        "class A { private function m() { return 1; } function own() { return $this->m(); } } class B extends A { public function m() { return 2; } }";

    assert_eq!(of(&format!("{classes} function f() {{ return (new B)->own(); }}")), "1");
}

#[test]
fn a_static_call_does_not_take_the_private_method_of_the_scope() {
    let classes = "class A { private static function m() { return 1; } static function own() { return static::m(); } } class B extends A { public static function m() { return 2; } }";

    assert_eq!(of(&format!("{classes} function f() {{ return B::own(); }}")), "2");
}

#[test]
fn a_parent_call_keeps_the_called_class() {
    let classes = "class A { static function create() { return static::NAME; } } class B extends A { const NAME = 'B'; static function create() { return parent::create(); } }";

    assert_eq!(of(&format!("{classes} function f() {{ return B::create(); }}")), "'B'");
}
