use crate::result::of;

#[test]
fn a_method_that_takes_a_callable_keeps_the_callables_of_two_calls_apart() {
    let class = "class A { static function run(callable $own) { return fn () => $own(); } }";

    assert_eq!(of(&format!("{class} function f() {{ A::run(fn () => 1); return A::run(fn () => 2)(); }}")), "2");
}
