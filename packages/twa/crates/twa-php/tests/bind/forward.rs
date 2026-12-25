use crate::result::of;

#[test]
fn a_call_of_the_parent_gets_the_object() {
    assert_eq!(
        of(
            "class P { public $x = 1; function m() { return $this->x; } } class A extends P { function m() { return parent::m(); } } function f() { return (new A)->m(); }"
        ),
        "1"
    );
}

#[test]
fn a_call_of_the_parent_in_a_trait_gets_the_object() {
    assert_eq!(
        of(
            "class P { public $x = 1; function m() { return $this->x; } } trait T { function m() { return parent::m(); } } class A extends P { use T; } function f() { return (new A)->m(); }"
        ),
        "1"
    );
}
