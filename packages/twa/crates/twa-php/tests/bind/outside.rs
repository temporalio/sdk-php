use crate::project::project;
use crate::result::of_project;

const ONE: &str = "<?php namespace Acme; class One {
    static function get(int $count = 1 + 1): int { return $count; }
    public string $name;
    function __construct() { $this->name = 'one'; }
    static function set(&$place) { $place = 2; }
    static function outer() { return Two::get(); }
    static function change() { $own = 1; Two::set($own); return $own; }
    static function made() { return isset((new Two)->name); }
    static function late() { return Two::made(); }
}
class Two {
    public string $name;
    function __construct() { $this->name = 'two'; }
    static function get(): int { return 2; }
    static function set(&$place) { $place = 2; }
    static function made(): static { return new static; }
}
function inner() { return 1; }
function outer() { return inner(); }";

fn with(package: &str, body: &str) -> String {
    let installed = format!(r#"{{"packages": [{{"name": "{package}", "autoload": {{"files": ["src/One.php"]}}}}]}}"#);
    let own = format!("<?php function f() {{ {body} }}");
    let one = format!("vendor/{package}/src/One.php");
    let composer = r#"{"autoload": {"files": ["src/all.php"]}}"#;

    of_project(&project(&[("composer.json", composer), ("src/all.php", &own), ("vendor/composer/installed.json", &installed), (&one, ONE)]))
}

#[test]
fn the_body_of_a_library_that_project_code_calls_is_known() {
    assert_eq!(with("acme/library", "return Acme\\One::get();"), "2");
}

#[test]
fn a_reference_that_a_library_changes_is_known() {
    assert_eq!(with("acme/library", "$own = 1; Acme\\One::set($own); return $own;"), "1, 2");
}

#[test]
fn a_constructor_of_a_library_fills_a_property() {
    assert_eq!(with("acme/library", "return isset((new Acme\\One)->name);"), "true");
}

#[test]
fn the_body_of_a_library_that_a_library_calls_is_unknown() {
    assert_eq!(with("acme/library", "return Acme\\One::outer();"), "int, unknown: the body of Acme\\Two::get in the package acme/library");
}

#[test]
fn the_body_of_a_function_that_a_library_calls_is_unknown() {
    assert_eq!(
        with("acme/library", "return Acme\\outer();"),
        "null, false, true, int, float, text, array, object, closure, unknown: the body of Acme\\inner in the package acme/library"
    );
}

#[test]
fn a_library_that_a_library_calls_can_change_a_reference() {
    assert_eq!(
        with("acme/library", "return Acme\\One::change();"),
        "absent, null, false, true, int, float, text, array, object, closure, unknown: the body of Acme\\Two::set in the package acme/library"
    );
}

#[test]
fn a_constructor_that_a_library_calls_is_unknown() {
    assert_eq!(with("acme/library", "return Acme\\One::made();"), "true, unknown: the body of Acme\\Two::__construct in the package acme/library");
}

#[test]
fn the_type_of_a_body_that_is_unknown_has_the_class_of_the_call() {
    assert_eq!(
        with("acme/library", "return Acme\\One::late() instanceof Acme\\Two;"),
        "true, unknown: the body of Acme\\Two::made in the package acme/library"
    );
}

#[test]
fn the_body_of_a_package_that_the_library_reads_is_known() {
    assert_eq!(with("acme/read", "return Acme\\One::outer();"), "2");
}
