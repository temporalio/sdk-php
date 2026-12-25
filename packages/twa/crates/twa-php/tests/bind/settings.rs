use crate::project::project;
use crate::result::{of, of_project};

const SET: [&str; 2] = ["", "ini_set('precision', '3');"];

fn compared(value: &str, change: &str) -> String {
    of(&format!("function f() {{ $x = sqrt(2); $a = {value}; {change} return $a === {value}; }}"))
}

#[test]
fn a_float_has_the_same_text_when_the_program_does_not_change_the_precision() {
    assert_eq!(SET.map(|change| compared("(string) $x", change)), ["true", "false, true"]);
    assert_eq!(SET.map(|change| compared("$x . 'a'", change)), ["true", "false, true"]);
    assert_eq!(SET.map(|change| compared("strlen($x)", change)), ["true", "false, true"]);
}

#[test]
fn a_float_that_is_no_text_does_not_read_the_precision() {
    assert_eq!(compared("$x < 5", SET[1]), "true");
    assert_eq!(compared("is_nan($x)", SET[1]), "true");
}

#[test]
fn a_text_without_a_float_does_not_read_the_precision() {
    assert_eq!(compared("strlen(bin2hex('a'))", SET[1]), "true");
}

#[test]
fn a_comparison_of_a_float_with_a_text_reads_the_precision() {
    let source = |change: &str| format!("function f() {{ $x = sqrt(2); $a = $x < bin2hex('a'); {change} return $a === ($x < bin2hex('a')); }}");

    assert_eq!(SET.map(|change| of(&source(change))), ["true", "false, true"]);
}

#[test]
fn a_pattern_has_the_same_result_when_the_program_does_not_change_its_limits() {
    let changes = ["", "ini_set('pcre.backtrack_limit', '3');", "ini_set('precision', '3');", "\\Safe\\ini_set(PHP_BINARY, '3');"];

    assert_eq!(
        changes.map(|change| compared("preg_match('/a+b/', bin2hex('a'))", change)),
        ["true", "false, true", "true", "false, true, unknown: the function Safe\\ini_set"]
    );
}

#[test]
fn a_function_with_the_name_of_no_setting_that_a_row_reads_changes_nothing() {
    assert_eq!(compared("(string) $x", "ini_set('memory_limit', '1G');"), "true");
}

#[test]
fn a_different_file_of_the_project_can_change_the_precision() {
    let own = ("src/all.php", "<?php function f() { $x = sqrt(2); $a = (string) $x; return $a === (string) $x; }");
    let manifest = ("composer.json", r#"{"autoload": {"classmap": ["src"]}}"#);
    let other = ("src/other.php", "<?php class Other { function run() { \\ini_set('serialize_precision', 5); } }");

    assert_eq!(of_project(&project(&[manifest, own])), "true");
    assert_eq!(of_project(&project(&[manifest, own, other])), "false, true");
}

#[test]
fn a_calendar_can_raise_only_when_the_program_asks_for_exceptions() {
    let source = |change: &str| format!("function f() {{ {change} try {{ IntlCalendar::getNow(); return 1; }} catch (Exception $e) {{ return 2; }} }}");

    assert_eq!(of(&source("")), "1");
    assert_eq!(of(&source("ini_set('intl.use_exceptions', '1');")), "1, 2");
}
