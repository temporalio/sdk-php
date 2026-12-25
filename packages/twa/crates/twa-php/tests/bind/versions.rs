use crate::project::project;
use crate::result::of_project;

const FIND: &str = "<?php function f() { try { return array_find([1, 2], fn($x) => $x === 2); } catch (Error $e) { return 'absent'; } }";
const OWN: &str = "<?php function array_find($array, $callback) { return 'own'; }";

fn of(constraint: &str, files: &[(&str, &str)]) -> String {
    let manifest = format!(r#"{{"require": {{"php": "{constraint}"}}, "autoload": {{"classmap": ["src"], "files": ["own.php"]}}}}"#);
    let files: Vec<_> = [("composer.json", manifest.as_str()), ("src/all.php", FIND)].into_iter().chain(files.iter().copied()).collect();

    of_project(&project(&files))
}

#[test]
fn a_function_of_all_versions_is_there() {
    assert_eq!(of("^8.4", &[]), "null, 1, 2");
}

#[test]
fn a_function_of_a_later_version_is_absent() {
    assert_eq!(of("~8.2.0", &[]), "'absent'");
}

#[test]
fn a_function_of_a_part_of_the_versions_can_be_absent() {
    assert_eq!(of("^8.2", &[]), "null, 1, 2, 'absent'");
}

#[test]
fn a_function_of_the_project_replaces_an_absent_function() {
    assert_eq!(of("~8.2.0", &[("own.php", OWN)]), "'own'");
    assert_eq!(of("^8.2", &[("own.php", OWN)]), "null, 1, 2");
}
