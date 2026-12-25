use crate::result::of;

#[test]
fn a_call_with_an_unknown_name_can_run_a_private_method() {
    let class = "class A { public function run($name) { return $this->$name(); } private function own() { return first(); } }";

    assert_eq!(
        of(&format!("{class} function f() {{ (new A)->run(outside()); return 1; }}")),
        "1, unknown: a method with a name that is not known, unknown: the function first, unknown: the function outside"
    );
}

#[test]
fn a_pair_with_an_unknown_name_can_run_a_private_method() {
    let class = "class A { public function run($name) { return [$this, $name](); } private function own() { return first(); } }";

    assert_eq!(
        of(&format!("{class} function f() {{ (new A)->run(outside()); return 1; }}")),
        "1, unknown: a callable value that is not known, unknown: the function first, unknown: the function outside"
    );
}

#[test]
fn a_static_call_with_an_unknown_name_can_run_a_static_method() {
    let class = "class A { static function own() { return first(); } }";

    assert_eq!(
        of(&format!("{class} function f() {{ A::{{outside()}}(); return 1; }}")),
        "1, unknown: a method with a name that is not known, unknown: the function first, unknown: the function outside"
    );
}

#[test]
fn a_call_on_self_with_an_unknown_name_can_run_a_private_method() {
    let class = "class A { static function run($name) { return self::$name(); } private static function own() { return first(); } }";

    assert_eq!(
        of(&format!("{class} function f() {{ A::run(outside()); return 1; }}")),
        "1, unknown: a method with a name that is not known, unknown: the function first, unknown: the function outside"
    );
}
