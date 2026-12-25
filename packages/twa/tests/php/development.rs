use crate::project::colour_of;
use twa::graph::Colour::{self, Green, PossiblyRed, Red};

const COMPOSER: &str = r#"{
    "autoload": {"psr-4": {"App\\": "src/"}},
    "autoload-dev": {"psr-4": {"Tests\\": ["tests/"]}}
}"#;
const INSTALLED: &str = r#"{
    "packages": [
        {
            "name": "clock/clock",
            "install-path": "../clock/clock",
            "autoload": {"psr-4": {"Clock\\": "src"}, "exclude-from-classmap": ["/src/Tests/"]}
        },
        {
            "name": "clock/mocks",
            "install-path": "../clock/mocks",
            "autoload": {"classmap": ["src/"]}
        }
    ],
    "dev-package-names": ["clock/mocks"]
}"#;
const CODE: &str = "<?php
interface Clock { public function now(); }
class SystemClock implements Clock { public function now() { return time(); } }
function run(Clock $clock) { return $clock->now(); }
";
const FIXED: &str = "<?php
class FixedClock implements Clock { public function now() { return 5; } }
function check(Clock $clock) { return $clock->now(); }
";

fn colour_beside(name: &str, file: &str) -> Option<Colour> {
    let files = [
        ("composer.json", COMPOSER),
        ("vendor/composer/installed.json", INSTALLED),
        ("src/app.php", CODE),
        (file, FIXED),
    ];
    colour_of(name, &files)
}

#[test]
fn a_production_class_is_a_target() {
    assert_eq!(colour_beside("run", "src/fixed.php"), Some(PossiblyRed));
}

#[test]
fn a_class_of_the_tests_is_not_a_target_of_production_code() {
    assert_eq!(colour_beside("run", "tests/fixed.php"), Some(Red));
}

#[test]
fn a_class_of_the_tests_is_a_target_of_the_tests() {
    assert_eq!(colour_beside("check", "tests/fixed.php"), Some(PossiblyRed));
}

#[test]
fn a_folder_with_a_longer_name_is_not_a_folder_of_the_tests() {
    assert_eq!(
        colour_beside("run", "tests-of/fixed.php"),
        Some(PossiblyRed)
    );
}

#[test]
fn a_class_of_a_package_is_a_target() {
    let file = "vendor/clock/clock/src/fixed.php";
    assert_eq!(colour_beside("run", file), Some(PossiblyRed));
}

#[test]
fn a_class_outside_the_autoload_of_its_package_is_not_a_target() {
    let file = "vendor/clock/clock/stubs/fixed.php";
    assert_eq!(colour_beside("run", file), Some(Red));
}

#[test]
fn a_class_that_the_package_excludes_is_not_a_target() {
    let file = "vendor/clock/clock/src/Tests/fixed.php";
    assert_eq!(colour_beside("run", file), Some(Red));
}

#[test]
fn a_class_of_a_development_package_is_not_a_target() {
    let file = "vendor/clock/mocks/src/fixed.php";
    assert_eq!(colour_beside("run", file), Some(Red));
}

#[test]
fn a_project_without_installed_packages_has_no_development_classes() {
    let files = [
        ("composer.json", COMPOSER),
        ("src/app.php", CODE),
        ("tests/fixed.php", FIXED),
    ];
    assert_eq!(colour_of("run", &files), Some(PossiblyRed));
}

#[test]
fn a_type_with_only_development_classes_keeps_them() {
    let code = "<?php
interface Clock { public function now(); }
function run(Clock $clock) { return $clock->now(); }
";
    let stamped = "<?php
class StampedClock implements Clock { public function now() { return time(); } }
";
    let files = [
        ("composer.json", COMPOSER),
        ("vendor/composer/installed.json", INSTALLED),
        ("src/app.php", code),
        ("tests/stamped.php", stamped),
    ];
    assert_eq!(colour_of("run", &files), Some(Red));
}

#[test]
fn a_production_class_with_only_a_development_descendant_is_exact() {
    let code = "<?php
class Base { public function run() { return $this->step(); } protected function step() { return 5; } }
class Job extends Base { protected function step() { return time(); } }
class Other extends Base {}
function run(Job $job) { return $job->run(); }
";
    let mock = "<?php
class MockJob extends Job { protected function step() { return 5; } }
function check(Job $job) { return $job->run(); }
";
    let files = [
        ("composer.json", COMPOSER),
        ("vendor/composer/installed.json", INSTALLED),
        ("src/app.php", code),
        ("tests/mock.php", mock),
    ];
    assert_eq!(colour_of("run", &files), Some(Red));
    assert_eq!(colour_of("check", &files), Some(PossiblyRed));
}

#[test]
fn a_new_development_object_calls_its_own_methods_through_production_code() {
    let code = "<?php
class Job {
    public function run() { return $this->step(); }
    public function all() { return self::run(); }
    protected function step() { return 5; }
}
function run(Job $job) { return $job->all(); }
";
    let stamped = "<?php
class StampedJob extends Job { protected function step() { return time(); } }
function check() { return (new StampedJob())->run(); }
function checkAll() { return (new StampedJob())->all(); }
";
    let files = [
        ("composer.json", COMPOSER),
        ("vendor/composer/installed.json", INSTALLED),
        ("src/app.php", code),
        ("tests/stamped.php", stamped),
    ];
    assert_eq!(colour_of("check", &files), Some(Red));
    assert_eq!(colour_of("checkAll", &files), Some(Red));
    assert_eq!(colour_of("run", &files), Some(Green));
}
