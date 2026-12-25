use crate::project::{php, project};
use twa_php::language::Setting;

#[test]
fn a_class_that_no_autoload_names_is_known() {
    let project = project(&[("composer.json", "{}"), ("bin/worker.php", "<?php class Loose {}")]);

    assert_eq!(project.path("Loose"), "bin/worker.php");
}

#[test]
fn a_class_beside_another_class_is_known() {
    let text = "<?php namespace App; class One {} class Beside {}";
    let project = project(&[("composer.json", r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#), ("src/One.php", text)]);

    assert_eq!(project.path("App\\Beside"), "src/One.php");
}

#[test]
fn a_class_of_a_package_beside_another_class_does_not_wait_for_it() {
    let package = r#"{"packages": [{"name": "acme/one", "autoload": {"psr-4": {"Acme\\": ""}}}]}"#;
    let project = project(&[
        ("composer.json", "{}"),
        ("vendor/composer/installed.json", package),
        ("vendor/acme/one/Deep/One.php", "<?php namespace Acme\\Deep; class One {} class Beside {}"),
    ]);

    assert_eq!(project.path("Acme\\Deep\\Beside"), "vendor/acme/one/Deep/One.php");
}

#[test]
fn an_anonymous_class_is_known_after_its_file() {
    let project = php("class One { function run() { return new class {}; } }");
    let unit = project.unit_with("One");
    let name = unit.classes.iter().find(|class| class.is_anonymous).unwrap().name.clone();

    assert_eq!(project.path(&name), "src/all.php");
}

#[test]
fn a_nested_project_is_not_read() {
    let project = project(&[("composer.json", "{}"), ("other/composer.json", "{}"), ("other/one.php", "<?php class One {}")]);

    assert_eq!(project.missing("One"), "absent: One");
}

#[test]
fn a_folder_of_tests_that_no_autoload_names_is_not_read() {
    let project = project(&[("composer.json", "{}"), ("Tests/one.php", "<?php class One {}")]);

    assert_eq!(project.missing("One"), "absent: One");
}

#[test]
fn two_files_with_one_class_are_not_decided() {
    let project = project(&[("composer.json", "{}"), ("a.php", "<?php class One {}"), ("b.php", "<?php\nclass One {}")]);

    assert_eq!(project.missing("One"), "repeated: One in a.php:1, b.php:2");
}

#[test]
fn the_project_has_a_list_of_its_classes() {
    let package = r#"{"packages": [{"name": "acme/one", "autoload": {"psr-4": {"Acme\\": ""}}}]}"#;
    let project = project(&[
        ("composer.json", r#"{"autoload": {"psr-4": {"App\\": ""}}}"#),
        ("One.php", "<?php namespace App; class One {}"),
        ("run.php", "<?php class Run {}"),
        ("vendor/composer/installed.json", package),
        ("vendor/acme/one/Two.php", "<?php namespace Acme; class Two {}"),
    ]);

    assert_eq!(project.project_classes(), ["App\\One", "Run"]);
}

#[test]
fn a_file_with_two_declarations_counts_once() {
    let project = project(&[("composer.json", "{}"), ("a.php", "<?php if (PHP_OS) { class One {} }\nelse { class One {} }")]);

    assert_eq!(project.missing("One"), "repeated: One in a.php:1, a.php:2");
}

#[test]
fn a_class_in_a_closure_is_known() {
    let project = project(&[("composer.json", "{}"), ("a.php", "<?php $load = function () { class One {} };")]);

    assert_eq!(project.path("One"), "a.php");
}

#[test]
fn a_class_in_a_function_is_known() {
    let project = project(&[("composer.json", "{}"), ("a.php", "<?php function load() { class One {} }")]);

    assert_eq!(project.path("One"), "a.php");
}

#[test]
fn a_class_of_an_extension_is_known_after_the_classes_of_the_project() {
    assert_eq!(&*php("").unit_with("PDO").path, "php://PDO");
    assert_eq!(&*php("class PDO {}").unit_with("PDO").path, "src/all.php");
}

#[test]
fn a_method_of_a_different_file_writes_a_static_property() {
    let own = ("one.php", "<?php class One { static $rate = 1; }");
    let project = project(&[("composer.json", "{}"), own, ("two.php", "<?php class Two { function run() { One::$rate = 2; } }")]);

    assert!(project.has_writer(&project.class("One").unwrap(), "rate"));
}

#[test]
fn a_method_removes_a_field() {
    let project = php("class One { public int $rate = 1; function run() { unset($this->rate); } }");

    assert!(project.is_removed("rate"));
}

#[test]
fn a_method_writes_a_setting() {
    let project = php("class One { function run() { ini_set('precision', 5); } }");

    assert!(project.is_written(Setting::FloatText));
    assert!(!project.is_written(Setting::Patterns));
}
