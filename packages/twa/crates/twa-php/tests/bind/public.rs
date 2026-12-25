use crate::result::of;

#[test]
fn unknown_code_can_call_the_public_methods_of_an_object() {
    let class = "class P { public function a() { return first(); } } class A extends P { public function b() { return second(); } private function c() { return third(); } }";

    assert_eq!(
        of(&format!("{class} function f() {{ outside(new A); return 1; }}")),
        "1, unknown: the function first, unknown: the function outside, unknown: the function second"
    );
    assert_eq!(of(&format!("{class} function f() {{ new A; return 1; }}")), "1");
}
