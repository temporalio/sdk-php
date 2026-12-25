use crate::project::project;

#[test]
fn a_listed_folder_gives_all_its_classes() {
    let project = project(&[("composer.json", r#"{"autoload": {"classmap": ["lib"]}}"#), ("lib/deep/many.inc", "<?php class One {} class Two {}")]);

    assert_eq!(project.path("Two"), "lib/deep/many.inc");
}

#[test]
fn a_listed_file_gives_a_conditional_class() {
    let text = "<?php namespace App; if (!class_exists(One::class)) { class One {} }";
    let project = project(&[("composer.json", r#"{"autoload": {"files": ["start.php"]}}"#), ("start.php", text)]);

    assert_eq!(project.path("App\\One"), "start.php");
}

#[test]
fn a_listed_file_gives_its_functions() {
    let manifest = r#"{"autoload": {"files": ["first.php", "start.php"]}}"#;
    let project = project(&[("composer.json", manifest), ("first.php", "<?php"), ("start.php", "<?php namespace App; function help() {}")]);
    let id = project.function("app\\HELP").unwrap();

    assert_eq!(&*project.routine(id).routine.name, "App\\help");
}

#[test]
fn the_first_listed_file_wins() {
    let files = [("composer.json", r#"{"autoload": {"classmap": ["b.php", "a.php"]}}"#), ("a.php", "<?php class One {}"), ("b.php", "<?php class One {}")];

    assert_eq!(project(&files).path("One"), "b.php");
}

#[test]
fn a_file_of_a_prefix_without_the_class_does_not_hide_a_listed_file() {
    let manifest = r#"{"autoload": {"psr-4": {"": "src"}, "classmap": ["lib"]}}"#;
    let project = project(&[("composer.json", manifest), ("src/One.php", "<?php class Other {}"), ("lib/one.php", "<?php class One {}")]);

    assert_eq!(project.path("One"), "lib/one.php");
}
