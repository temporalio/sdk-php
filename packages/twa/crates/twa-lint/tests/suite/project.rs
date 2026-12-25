use crate::kit::{folder, mapped, unlisted, workflow};
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use twa_lint::{ProjectReport, lint_class, lint_project};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/php");
const TIME: &str = "time()";

fn report(directory: &Path) -> ProjectReport {
    lint_project(directory).unwrap_or_else(|error| panic!("{error}"))
}

fn classes(report: &ProjectReport) -> Vec<&str> {
    report.classes.iter().map(|own| &*own.class).collect()
}

fn found(report: &ProjectReport) -> Vec<String> {
    let shown = |classes: BTreeSet<&str>| classes.into_iter().collect::<Vec<_>>().join(", ");

    report
        .findings()
        .into_iter()
        .map(|(classes, own)| format!("{} {}:{} {}", shown(classes), own.finding.file, own.finding.line, own.finding.construct))
        .collect()
}

fn not_checked(report: &ProjectReport) -> Vec<String> {
    report.not_checked.iter().map(|own| format!("{}:{}: {own}", own.file, own.line)).collect()
}

fn not_checked_class(directory: &Path, class: &str) -> Vec<String> {
    not_checked(&lint_class(directory, class).unwrap_or_else(|error| panic!("{error}")))
}

fn wrong(class: &str) -> String {
    lint_class(&Path::new(FIXTURES).join("audit"), class).err().unwrap()
}

#[test]
fn a_finding_of_two_classes_is_in_the_report_of_each_class() {
    let report = report(&Path::new(FIXTURES).join("project-lint"));
    let clocks: Vec<_> = report.classes.iter().map(|own| own.findings.iter().filter(|placed| placed.finding.code == "clock").count()).collect();

    assert_eq!(classes(&report), ["Example\\FirstWorkflow", "Example\\SecondWorkflow"]);
    assert_eq!(clocks, [1, 1]);
}

#[test]
fn a_finding_of_two_classes_is_one_finding_of_the_project() {
    let report = report(&Path::new(FIXTURES).join("project-lint"));

    assert_eq!(
        found(&report),
        [
            "Example\\FirstWorkflow, Example\\SecondWorkflow src/Clock.php:11 time()",
            "Example\\FirstWorkflow src/FirstWorkflow.php:16 random_int()",
            "Example\\FirstWorkflow src/FirstWorkflow.php:16 rand()",
            "Example\\SecondWorkflow src/SecondWorkflow.php:16 random_int()",
            "Example\\SecondWorkflow src/SecondWorkflow.php:16 rand()",
        ]
    );
}

#[test]
fn a_class_with_no_workflow_method_is_named() {
    let report = report(&Path::new(FIXTURES).join("project-lint"));

    assert_eq!(
        not_checked(&report),
        ["src/EmptyWorkflow.php:10: The class Example\\EmptyWorkflow is not checked: it has the workflow attribute and no workflow method."]
    );
}

#[test]
fn a_project_has_the_classes_of_its_autoload() {
    let report = report(&Path::new(FIXTURES).join("audit"));

    assert_eq!(classes(&report), ["Example\\Pending"]);
    assert_eq!(found(&report), ["Example\\Pending src/Pending.php:24 Temporal\\Workflow::executeActivity()"]);
    assert_eq!(not_checked(&report), [""; 0]);
}

#[test]
fn a_classmap_with_a_link_loop_ends() {
    let directory = folder(
        "link-loop",
        &[
            ("composer.json", r#"{"autoload": {"psr-4": {"Rev\\": "src"}, "classmap": ["lib"]}}"#),
            ("lib/Helper.php", "<?php namespace Helpers; final class Helper {}"),
            ("src/Simple.php", &workflow("Simple", "1")),
        ],
    );
    for link in ["lib/a", "lib/b"] {
        let link = directory.join(link);
        fs::remove_file(&link).unwrap_or_default();
        symlink(".", link).unwrap();
    }

    assert_eq!(classes(&report(&directory)), ["Rev\\Simple"]);
}

#[test]
fn the_tool_reads_the_declaration_that_composer_loads() {
    let package = r#"{"packages": [{"install-path": "../acme/lib", "autoload": {"psr-4": {"Rev\\": "src"}}}]}"#;
    for (name, second) in [("own", "src/Second.php"), ("package", "vendor/acme/lib/src/Simple.php")] {
        let files = [("vendor/composer/installed.json", package), ("src/Simple.php", &*workflow("Simple", "1")), (second, &*workflow("Simple", TIME))];
        let report = lint_class(&mapped(&format!("twice-{name}"), &files), "Rev\\Simple").unwrap_or_else(|error| panic!("{error}"));

        assert_eq!(found(&report), [""; 0]);
        assert_eq!(not_checked(&report), [""; 0]);
    }
}

#[test]
fn a_file_that_the_tool_cannot_open_is_named() {
    let directory = mapped("unreadable", &[]);
    let file = directory.join("src/Simple.php");
    if !file.exists() {
        fs::create_dir_all(directory.join("src")).unwrap();
        fs::write(&file, workflow("Simple", "1")).unwrap();
    }
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();

    assert_eq!(not_checked(&report(&directory)), ["src/Simple.php:1: The tool cannot read the file: Permission denied (os error 13)."]);
}

#[test]
fn a_class_in_a_file_with_another_name_is_checked() {
    let directory = mapped("misplaced", &[("src/Other.php", &workflow("Simple", "1")), ("src/Good.php", &workflow("Good", TIME))]);
    let report = report(&directory);

    assert_eq!(classes(&report), ["Rev\\Good", "Rev\\Simple"]);
    assert_eq!(found(&report), ["Rev\\Good src/Good.php:14 time()"]);
    assert_eq!(not_checked(&report), [""; 0]);
}

#[test]
fn a_class_of_a_classmap_is_checked() {
    for (name, classmap) in [("file", "src/Other.php"), ("folder", "src")] {
        let manifest = format!(r#"{{"autoload": {{"psr-4": {{"Rev\\": "src"}}, "classmap": ["{classmap}"]}}}}"#);
        let files = [("composer.json", &*manifest), ("src/Other.php", &workflow("Simple", "1")), ("src/Good.php", &workflow("Good", TIME))];
        let report = report(&folder(&format!("classmap-{name}"), &files));

        assert_eq!(classes(&report), ["Rev\\Good", "Rev\\Simple"]);
        assert_eq!(found(&report), ["Rev\\Good src/Good.php:14 time()"]);
    }
}

#[test]
fn a_helper_with_two_declarations_is_no_workflow() {
    let simple = format!("{}\nfinal class Helper {{}}\n", workflow("Simple", "1"));
    let helper = "<?php namespace Rev; final class Helper { public const USER = Simple::class; }";
    let report = report(&mapped("twice-helper", &[("src/Simple.php", &simple), ("src/Helper.php", helper)]));

    assert_eq!(classes(&report), ["Rev\\Simple"]);
    assert_eq!(not_checked(&report), [""; 0]);
}

#[test]
fn a_class_outside_the_autoload_is_checked() {
    let helper = "<?php namespace Rev; final class Helper { static function wait() { return time(); } }";
    let directory = unlisted("helper", &[("Simple.php", &workflow("Simple", "Helper::wait()")), ("Helper.php", helper)]);
    let report = lint_class(&directory, "Rev\\Simple").unwrap_or_else(|error| panic!("{error}"));

    assert_eq!(found(&report), ["Rev\\Simple Helper.php:1 time()"]);
}

#[test]
fn the_tool_goes_on_after_a_class_in_two_files() {
    let simple = workflow("Simple", "1");
    let report = report(&unlisted("twice", &[("a/Simple.php", &simple), ("b/Simple.php", &simple), ("a/Other.php", &workflow("Other", TIME))]));

    assert_eq!(found(&report), ["Rev\\Other a/Other.php:14 time()"]);
    assert_eq!(not_checked(&report), ["a/Simple.php:9: The class Rev\\Simple is not checked: Rev\\Simple is declared in a/Simple.php and in b/Simple.php."]);
}

#[test]
fn a_class_that_is_its_own_parent_is_named() {
    let itself = workflow("Itself", "1").replace("class Itself", "class Itself extends Itself");

    assert_eq!(
        not_checked_class(&mapped("itself", &[("src/Itself.php", &itself)]), "Rev\\Itself"),
        ["src/Itself.php:9: The class Rev\\Itself is not checked: Rev\\Itself is a parent of itself."]
    );
}

#[test]
fn parents_whose_names_differ_in_case_are_a_cycle() {
    let child = workflow("Child", "1").replace("class Child", "class Child extends A");
    let files = [
        ("src/Child.php", &*child),
        ("src/A.php", "<?php namespace Rev; abstract class A extends b {}"),
        ("src/B.php", "<?php namespace Rev; abstract class B extends a {}"),
    ];

    assert_eq!(
        not_checked_class(&mapped("case-cycle", &files), "Rev\\Child"),
        ["src/Child.php:9: The class Rev\\Child is not checked: Rev\\a is a parent of itself."]
    );
}

#[test]
fn a_cycle_of_package_classes_is_named() {
    let child = workflow("Child", "$this->helper()").replace("class Child", "class Child extends \\Acme\\First");
    let files = [
        ("vendor/composer/installed.json", r#"{"packages": [{"install-path": "../acme", "autoload": {"psr-4": {"Acme\\": "src"}}}]}"#),
        ("vendor/acme/src/First.php", "<?php namespace Acme; class First extends Second {}"),
        ("vendor/acme/src/Second.php", "<?php namespace Acme; class Second extends First {}"),
        ("src/Child.php", &child),
    ];

    assert_eq!(
        not_checked_class(&mapped("package-cycle", &files), "Rev\\Child"),
        ["src/Child.php:9: The class Rev\\Child is not checked: Acme\\First is a parent of itself."]
    );
}

#[test]
fn a_source_that_the_parser_refuses_is_named() {
    let nested = format!("{}1{}", "(".repeat(600), ")".repeat(600));
    let files =
        [("src/Broken.php", &*workflow("Broken", "1 +")), ("src/Nested.php", &workflow("Nested", &nested)), ("src/Simple.php", &workflow("Simple", "1"))];
    let report = report(&mapped("refused", &files));

    assert_eq!(classes(&report), ["Rev\\Simple"]);
    assert_eq!(
        not_checked(&report),
        [
            "src/Broken.php:14: The class Rev\\Broken is not checked: the parser does not accept the source: Unexpected token `Semicolon`.",
            "src/Nested.php:14: The class Rev\\Nested is not checked: the parser does not accept the source: Maximum recursion depth exceeded."
        ]
    );
}

#[test]
fn a_class_name_can_have_a_leading_backslash_and_another_case() {
    for name in ["\\Example\\Pending", "example\\pending"] {
        let report = lint_class(&Path::new(FIXTURES).join("audit"), name).unwrap_or_else(|error| panic!("{error}"));

        assert_eq!(classes(&report), ["Example\\Pending"]);
    }
}

#[test]
fn a_class_name_with_forward_slashes_is_refused() {
    assert_eq!(wrong("Example/Pending"), "The class name Example/Pending contains forward slashes. Write it with backslashes: Example\\Pending.");
}

#[test]
fn an_absent_class_has_the_nearest_name() {
    assert_eq!(
        wrong("Example\\Pendin"),
        "The class Example\\Pendin does not exist. Change Example\\Pendin to Example\\Pending. Workflow classes: Example\\Pending."
    );
}

#[test]
fn an_absent_class_has_the_list_of_the_workflow_classes() {
    assert_eq!(wrong("Example\\Nothing"), "The class Example\\Nothing does not exist. Give the name of a workflow class. Workflow classes: Example\\Pending.");
}

#[test]
fn a_class_that_is_no_workflow_is_refused() {
    let directory = mapped("no-workflow", &[("src/Helper.php", "<?php namespace Rev; final class Helper {}")]);

    assert_eq!(
        lint_class(&directory, "Rev\\Helper").err().unwrap(),
        "The class Rev\\Helper is not a workflow. Give a class that PHP can create and that has the attribute #[WorkflowInterface]."
    );
}
