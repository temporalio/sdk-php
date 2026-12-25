use crate::project::{Project, project};
use crate::result::of_project;

const COMPOSER: &str = r#"{"autoload": {"files": ["src/all.php"]}}"#;
const OWN: &str = "<?php namespace N; function strlen($text) { return 'own'; }";

fn with(path: &str, own: &str) -> Project {
    project(&[
        ("composer.json", COMPOSER),
        ("src/all.php", "<?php namespace { function f() { return \\N\\g(); } } namespace N { function g() { return strlen('abc'); } }"),
        (path, own),
    ])
}

#[test]
fn a_function_of_a_file_that_nobody_loads_is_only_possible() {
    assert_eq!(
        of_project(&with("src/other.php", OWN)),
        "null, false, true, int, float, text, array, object, closure, unknown: the function N\\strlen of a file that the code can load later"
    );
}

#[test]
fn a_function_without_a_file_of_the_namespace_is_the_function_of_php() {
    assert_eq!(of_project(&with("src/other.txt", "")), "int");
}
