use crate::result::of;

#[test]
fn the_constructor_of_a_parent_changes_only_the_given_fields() {
    let class = "class E extends Exception { public $own = 1; function text() { return $this->message; } function number() { return $this->code; } function __construct() { parent::__construct('a', 2); } }";

    assert_eq!(of(&format!("{class} function f() {{ return (new E)->text(); }}")), "'', 'a'");
    assert_eq!(of(&format!("{class} function f() {{ return (new E)->number(); }}")), "0, 2");
    assert_eq!(of(&format!("{class} function f() {{ return (new E)->own; }}")), "1");
}

#[test]
fn a_second_call_of_the_constructor_changes_the_message() {
    let class = "class E extends Exception { function text() { return $this->message; } function __construct() { parent::__construct('a'); } function again() { parent::__construct('b'); } }";

    assert_eq!(of(&format!("{class} function f() {{ $e = new E; $e->again(); return $e->text(); }}")), "'', 'a', 'b'");
}

#[test]
fn an_exception_starts_with_an_empty_message() {
    let class = "class E extends Exception { function __construct() {} function text() { return $this->message; } function number() { return $this->code; } }";

    assert_eq!(of(&format!("{class} function f() {{ return (new E)->text(); }}")), "''");
    assert_eq!(of(&format!("{class} function f() {{ return (new E)->number(); }}")), "0");
}
