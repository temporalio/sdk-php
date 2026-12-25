use crate::project::project;
use crate::result::of_project;

const MANIFEST: (&str, &str) = ("composer.json", r#"{"autoload": {"files": ["src/f.php"]}}"#);

fn result(code: &str, other: &str) -> String {
    of_project(&project(&[MANIFEST, ("src/f.php", &format!("<?php function f() {{ {code} }}")), ("src/other.php", &format!("<?php {other}"))]))
}

#[test]
fn a_file_gives_its_result() {
    assert_eq!(result("return include __DIR__ . '/other.php';", "return ['a' => 1];"), "[1]");
}

#[test]
fn a_file_without_a_result_gives_one() {
    assert_eq!(result("return require 'src/other.php';", "class A {}"), "1");
}

#[test]
fn a_file_that_runs_one_time_can_give_true() {
    assert_eq!(result("return require_once __DIR__ . '/other.php';", "return 5;"), "true, 5");
}

#[test]
fn a_file_with_variables_is_unknown() {
    assert_eq!(result("include __DIR__ . '/other.php'; return 1;", "$x = 1;"), "1, unknown: the file src/other.php that has variables");
}

#[test]
fn a_file_that_is_absent_is_unknown() {
    let result = result("include __DIR__ . '/none.php'; return 1;", "");

    assert_eq!(result.split(" absent: ").next(), Some("1, unknown: the file"));
}

#[test]
fn a_text_with_code_is_unknown() {
    assert_eq!(result("eval('return 1;'); return 1;", ""), "1, unknown: code from a text");
}
