use crate::project::{SIMPLE, audited_classes, place, simple};
use serde_json::json;
use std::fs;
use twa::Project;

const HELPER: &str = "<?php\n\nnamespace Rev;\n\nfinal class Helper\n{\n    public static function wait()\n    {\n        return 1;\n    }\n}\n";
const BROKEN: &str = "<?php\n\nnamespace Rev;\n\nfinal class Helper\n{\n    <?= $title ?>\n";

fn with_helper() -> String {
    SIMPLE.replace("return 1;", "return Helper::wait();")
}

#[test]
fn audit_checks_a_class_outside_the_autoload() {
    let classes = audited_classes(
        "unlisted",
        r#"{"files": ["helpers.php"]}"#,
        &[("helpers.php", "<?php\n".into()), ("src/Deep/Simple.php", with_helper()), ("src/Helper.php", HELPER.into())],
    );

    assert_eq!(classes, json!([["Rev\\Simple", "src/Deep/Simple.php", null]]));
}

#[test]
fn lint_reads_a_class_outside_the_autoload() {
    let project = place("unlisted-lint");
    fs::write(project.join("composer.json"), "{}").unwrap();
    fs::write(project.join("Simple.php"), with_helper()).unwrap();
    fs::write(project.join("Helper.php"), HELPER.replace("return 1;", "return time();")).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg("lint").arg(&project).arg("Rev\\Simple").output().unwrap();
    let findings: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(findings[0]["construct"], "time()");
    assert_eq!(findings[0]["file"], "Helper.php");
}

#[test]
fn class_of_the_autoload_wins_over_a_copy() {
    let classes = audited_classes(
        "unlisted-copy",
        r#"{"psr-4": {"Rev\\": "src"}}"#,
        &[("src/Simple.php", SIMPLE.into()), ("copy/Simple.php", SIMPLE.replace("return 1;", "return similar_text('a', 'b', $x);"))],
    );

    assert_eq!(classes, json!([["Rev\\Simple", "src/Simple.php", null]]));
}

#[test]
fn class_of_an_autoload_prefix_is_not_taken_from_another_folder() {
    let files = [("src/Simple.php", with_helper()), ("old/Helper.php", HELPER.into()), ("old/Draft.php", simple("Draft"))];
    let classes = audited_classes("unlisted-prefix", r#"{"psr-4": {"Rev\\": "src"}}"#, &files);
    let mapped = Project::open(&place("unlisted-prefix")).unwrap();

    assert_eq!(classes.as_array().unwrap().len(), 1);
    assert_eq!(classes[0][0], "Rev\\Simple");
    assert!(!mapped.exists("Rev\\Helper").unwrap());
}

#[test]
fn classes_with_one_short_name_in_two_namespaces_are_two_classes() {
    let classes = audited_classes("unlisted-namespaces", "{}", &[("a/Simple.php", SIMPLE.into()), ("b/Simple.php", SIMPLE.replace("namespace Rev;\n\n", ""))]);

    assert_eq!(classes, json!([["Rev\\Simple", "a/Simple.php", null], ["Simple", "b/Simple.php", null]]));
}

#[test]
fn class_in_two_files_outside_the_autoload_is_refused_alone() {
    let classes =
        audited_classes("unlisted-twice", "{}", &[("a/Simple.php", SIMPLE.into()), ("b/Simple.php", SIMPLE.into()), ("a/Other.php", simple("Other"))]);
    let twice = "The class Rev\\Simple is declared in a/Simple.php and in b/Simple.php. Keep one declaration.";

    assert_eq!(classes[0], json!(["Rev\\Other", "a/Other.php", null]));
    assert_eq!(classes[1][2], twice);
}

#[test]
fn project_lint_goes_on_after_a_class_in_two_files_outside_the_autoload() {
    let project = place("unlisted-twice-lint");
    fs::write(project.join("composer.json"), "{}").unwrap();
    for (path, text) in
        [("a/Simple.php", SIMPLE.into()), ("b/Simple.php", SIMPLE.into()), ("a/Other.php", simple("Other").replace("return 1;", "return time();"))]
    {
        fs::create_dir_all(project.join(path).parent().unwrap()).unwrap();
        fs::write(project.join(path), text).unwrap();
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg("lint").arg(&project).output().unwrap();
    let findings: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_default();

    assert_eq!(findings[0]["class"], "Rev\\Other");
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "a/Simple.php:9: The class Rev\\Simple is not checked: Rev\\Simple is declared in a/Simple.php and in b/Simple.php.\n"
    );
}

#[test]
fn helper_in_two_files_outside_the_autoload_refuses_its_workflow() {
    let classes =
        audited_classes("unlisted-helpers", "{}", &[("a/Simple.php", with_helper()), ("a/Helper.php", HELPER.into()), ("b/Helper.php", HELPER.into())]);

    assert_eq!(classes[0][2], "The class Rev\\Helper is declared in a/Helper.php and in b/Helper.php. Keep one declaration.");
}

#[test]
fn folder_with_its_own_composer_json_is_another_project() {
    let classes = audited_classes(
        "unlisted-nested",
        "{}",
        &[("src/Simple.php", SIMPLE.into()), ("apps/shop/composer.json", "{}".into()), ("apps/shop/src/Shop.php", simple("Shop"))],
    );

    assert_eq!(classes, json!([["Rev\\Simple", "src/Simple.php", null]]));
}

#[test]
fn audit_reports_a_test_folder_only_when_the_autoload_names_it() {
    let classes = audited_classes(
        "unlisted-tests",
        r#"{"psr-4": {"Rev\\Unit\\": "tests/Unit"}}"#,
        &[
            ("src/Simple.php", SIMPLE.into()),
            ("tests/Fixture.php", simple("Fixture")),
            ("tests/Unit/Mapped.php", simple("Mapped").replace("namespace Rev;", "namespace Rev\\Unit;")),
        ],
    );

    assert_eq!(classes, json!([["Rev\\Simple", "src/Simple.php", null], ["Rev\\Unit\\Mapped", "tests/Unit/Mapped.php", null]]));
}

#[test]
fn file_that_the_tool_cannot_parse_does_not_change_the_audit() {
    let classes = audited_classes("unlisted-broken", "{}", &[("src/Simple.php", SIMPLE.into()), ("views/Helper.php", BROKEN.into())]);

    assert_eq!(classes, json!([["Rev\\Simple", "src/Simple.php", null]]));
}

#[test]
fn file_that_the_tool_cannot_parse_is_no_second_declaration_of_a_class_in_another_namespace() {
    let broken = BROKEN.replace("namespace Rev;", "namespace Other;");
    let classes =
        audited_classes("unlisted-foreign", "{}", &[("src/Simple.php", with_helper()), ("src/Helper.php", HELPER.into()), ("views/Helper.php", broken)]);

    assert_eq!(classes, json!([["Rev\\Simple", "src/Simple.php", null]]));
}

#[test]
fn file_that_the_tool_cannot_parse_refuses_the_workflow_that_needs_it() {
    let classes = audited_classes("unlisted-needed", "{}", &[("src/Simple.php", with_helper()), ("src/Helper.php", BROKEN.into())]);

    assert_eq!(classes[0][2], "Expected one of `Variable`, found `LessThan` in Helper.php:7. Correct the syntax of the file.");
}

#[test]
fn file_with_two_classes_and_another_name_is_found() {
    let helper = HELPER.replace("<?php\n\nnamespace Rev;\n\n", "");
    let classes = audited_classes("unlisted-name", "{}", &[("src/workflows.php", simple("Other")), ("src/code.php", format!("{}\n{helper}", with_helper()))]);

    assert_eq!(classes, json!([["Rev\\Other", "src/workflows.php", null], ["Rev\\Simple", "src/code.php", null]]));
}

#[test]
fn audit_checks_a_class_outside_the_autoload_beside_a_class_of_the_autoload() {
    let mapped = simple("Mapped").replace("namespace Rev;", "namespace App;");
    let classes = audited_classes("unlisted-mixed", r#"{"psr-4": {"App\\": "app"}}"#, &[("app/Mapped.php", mapped), ("src/Simple.php", SIMPLE.into())]);

    assert_eq!(classes, json!([["App\\Mapped", "app/Mapped.php", null], ["Rev\\Simple", "src/Simple.php", null]]));
}

#[test]
fn stub_of_a_package_class_is_not_the_class() {
    let project = place("unlisted-stub");
    fs::create_dir_all(project.join("stubs")).unwrap();
    fs::write(project.join("composer.json"), "{}").unwrap();
    fs::write(project.join("stubs/Helper.php"), HELPER).unwrap();

    assert!(!Project::open(&project).unwrap().exists("Rev\\Helper").unwrap());
}
