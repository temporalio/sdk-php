use crate::project::{Project, folder, project};
use twa_php::index::Index;
use twa_php::index::source::Origin;

const APP: &str = "<?php namespace App; class One {}";

fn installed(package: &str) -> String {
    format!(r#"{{"packages": [{package}]}}"#)
}

fn acme(autoload: &str, path: &str, text: &str) -> Project {
    let package = installed(&format!(r#"{{"name": "acme/one", "autoload": {autoload}}}"#));

    project(&[("composer.json", "{}"), ("vendor/composer/installed.json", &package), (&format!("vendor/acme/one/{path}"), text)])
}

#[test]
fn a_class_is_in_the_folder_of_its_prefix() {
    let project = project(&[("composer.json", r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#), ("src/One.php", APP)]);

    assert_eq!(project.path("App\\One"), "src/One.php");
}

#[test]
fn a_prefix_has_several_folders() {
    let project = acme(r#"{"psr-4": {"Acme\\": ["src", "lib"]}}"#, "lib/One.php", "<?php namespace Acme; class One {}");

    assert_eq!(project.path("Acme\\One"), "vendor/acme/one/lib/One.php");
}

#[test]
fn the_longest_prefix_is_first() {
    let manifest = r#"{"autoload": {"psr-4": {"App\\": "src", "App\\Deep\\": "deep"}}}"#;
    let text = "<?php namespace App\\Deep; class One {}";
    let project = project(&[("composer.json", manifest), ("src/Deep/One.php", text), ("deep/One.php", text)]);

    assert_eq!(project.path("App\\Deep\\One"), "deep/One.php");
}

#[test]
fn the_development_section_of_the_project_counts() {
    let project = project(&[("composer.json", r#"{"autoload-dev": {"psr-4": {"App\\": "tests"}}}"#), ("tests/One.php", APP)]);

    assert_eq!(project.path("App\\One"), "tests/One.php");
}

#[test]
fn an_underscore_is_a_folder_in_psr_0() {
    let project = acme(r#"{"psr-0": {"Old_": "lib"}}"#, "lib/Old/Style/One.php", "<?php class Old_Style_One {}");

    assert_eq!(project.path("Old_Style_One"), "vendor/acme/one/lib/Old/Style/One.php");
}

#[test]
fn a_package_is_at_its_install_path() {
    let package = installed(r#"{"name": "acme/one", "install-path": "../acme/one", "autoload": {"psr-4": {"Acme\\": "src"}}}"#);
    let text = "<?php namespace Acme; class One {}";
    let project = project(&[("composer.json", "{}"), ("vendor/composer/installed.json", &package), ("vendor/acme/one/src/One.php", text)]);

    assert_eq!(project.path("Acme\\One"), "vendor/acme/one/src/One.php");
}

#[test]
fn the_first_format_of_the_installed_packages_has_no_path() {
    let packages = r#"[{"name": "acme/one", "autoload": {"psr-4": {"Acme\\": "src"}}}]"#;
    let text = "<?php namespace Acme; class One {}";
    let project = project(&[("composer.json", "{}"), ("vendor/composer/installed.json", packages), ("vendor/acme/one/src/One.php", text)]);

    assert_eq!(project.path("Acme\\One"), "vendor/acme/one/src/One.php");
}

#[test]
fn the_manifest_names_the_folder_of_the_packages() {
    let package = installed(r#"{"name": "acme/one", "autoload": {"psr-4": {"Acme\\": ""}}}"#);
    let text = "<?php namespace Acme; class One {}";
    let project =
        project(&[("composer.json", r#"{"config": {"vendor-dir": "lib"}}"#), ("lib/composer/installed.json", &package), ("lib/acme/one/One.php", text)]);

    assert_ne!(project.unit_with("Acme\\One").origin, Origin::Project);
}

#[test]
fn a_class_of_a_package_has_the_package_as_its_origin() {
    let package = r#"{"name": "acme/one", "require": {"php": "^8.2"}, "install-path": "../acme/one", "autoload": {"psr-4": {"Acme\\": ""}}}"#;
    let text = "<?php namespace Acme; class One {}";
    let project = project(&[("composer.json", "{}"), ("vendor/composer/installed.json", &installed(package)), ("vendor/acme/one/One.php", text)]);
    let unit = project.unit_with("Acme\\One");
    let Origin::Package(package) = &unit.origin else { panic!("{:?}", unit.origin) };

    assert_eq!(&*package.name, "acme/one");
    assert_eq!(package.requires, ["php".into()]);
}

#[test]
fn a_class_of_the_project_has_the_project_as_its_origin() {
    let project = project(&[("composer.json", r#"{"autoload": {"psr-4": {"App\\": ""}}}"#), ("One.php", APP)]);

    assert_eq!(project.unit_with("App\\One").origin, Origin::Project);
}

#[test]
fn a_wrong_manifest_is_a_reason() {
    let folder = folder(&[("composer.json", "{")]);
    let reason = Index::open(&folder, vec![]).err().map(|wrong| wrong.reason);
    std::fs::remove_dir_all(&folder).unwrap();

    assert_eq!(reason, Some("EOF while parsing an object at line 1 column 1".into()));
}

#[test]
fn a_name_has_no_case() {
    let project = project(&[("composer.json", r#"{"autoload": {"classmap": ["One.php"]}}"#), ("One.php", APP)]);

    assert_eq!(&**project.found("\\app\\ONE").name(), "App\\One");
}

#[test]
fn a_class_reads_only_its_own_files() {
    let manifest = r#"{"autoload": {"psr-4": {"App\\": ""}}}"#;
    let child = "<?php namespace App; class Child extends One {}";
    let project = project(&[("composer.json", manifest), ("One.php", APP), ("Child.php", child), ("Other.php", "<?php namespace App; class Other {}")]);
    project.found("App\\Child");
    let mut paths: Vec<_> = project.units().iter().map(|unit| unit.path.to_string()).collect();
    paths.sort();

    assert_eq!(paths, ["Child.php", "One.php"]);
}

#[test]
fn a_listed_file_of_a_package_gives_its_classes() {
    let project = acme(r#"{"files": ["start.php"]}"#, "start.php", "<?php class One {}");

    assert_eq!(project.path("One"), "vendor/acme/one/start.php");
}

#[test]
fn a_name_in_psr_0_keeps_the_underscores_of_its_namespace() {
    let project = acme(r#"{"psr-0": {"Acme_New": "lib"}}"#, "lib/Acme_New/Deep/One.php", "<?php namespace Acme_New; class Deep_One {}");

    assert_eq!(project.path("Acme_New\\Deep_One"), "vendor/acme/one/lib/Acme_New/Deep/One.php");
}
