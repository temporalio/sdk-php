use crate::result::of;

#[test]
fn a_parent_constructor_sets_the_property() {
    let source = "class P { public int $x; function __construct() { $this->x = 1; } } class A extends P { function __construct() { parent::__construct(); } } function f() { return isset((new A)->x); }";

    assert_eq!(of(source), "true");
}

#[test]
fn a_constructor_that_gives_the_object_away_sets_nothing_for_sure() {
    let source =
        "class A { public int $x; function __construct() { g($this); $this->x = 1; } } function g($a) { h($a); } function f() { return isset((new A)->x); }";

    assert_eq!(of(source), "false, true, unknown: the function h");
}

#[test]
fn a_project_that_removes_the_property_makes_it_absent() {
    let source = "class A { public int $x; function __construct() { $this->x = 1; } } function g($a) { unset($a->x); } function f() { $a = new A; g($a); return isset($a->x); }";

    assert_eq!(of(source), "false, true");
}

#[test]
fn an_object_from_outside_can_be_without_the_property() {
    let source =
        "class A { public int $x; function __construct() { $this->x = 1; } } function f() { $a = json_decode(''); return $a instanceof A ? isset($a->x) : 0; }";

    assert_eq!(of(source), "false, true, 0");
}
