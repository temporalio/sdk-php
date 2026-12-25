use crate::result::of;

#[test]
fn a_static_property_keeps_its_value() {
    assert_eq!(of("class A { static int $x = 1; } function f() { A::$x = 5; return A::$x; }"), "5");
}

#[test]
fn a_static_property_has_the_content_of_its_type() {
    assert_eq!(of("class A { static int $x = 1; } function f() { return A::$x; }"), "int");
}

#[test]
fn a_child_shares_the_static_property_of_its_parent() {
    assert_eq!(of("class A { static int $x = 1; } class B extends A {} function f() { A::$x = 5; return B::$x; }"), "5");
}

#[test]
fn each_user_of_a_trait_has_its_own_static_property() {
    assert_eq!(of("trait T { static int $x = 1; } class A { use T; } class B { use T; } function f() { A::$x = 5; return B::$x; }"), "int");
}

#[test]
fn an_element_of_globals_is_a_global_variable() {
    assert_eq!(of("function f() { $GLOBALS['x'] = 5; global $x; return $x; }"), "5");
}

#[test]
fn an_object_starts_with_the_private_property_of_its_parent() {
    let parent = "class A { private int $x = 1; function get() { return $this->x; } }";

    assert_eq!(of(&format!("{parent} class B extends A {{}} function f() {{ return (new B)->get(); }}")), "1");
}

#[test]
fn a_float_that_is_too_large_is_no_known_key() {
    assert_eq!(of("function f() { $a = ['x', 5 => 'y']; return $a[1e121]; }"), "null, 'x', 'y'");
}
