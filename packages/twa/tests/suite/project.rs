use std::fs;
use twa::{Cases, Project};

#[test]
fn vendor_class_under_an_own_prefix_is_not_own() {
    let directory = twa::temp_directory("project").unwrap();
    let file = |path: &str, text: &str| {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    file("composer.json", r#"{"autoload": {"psr-4": {"Acme\\": "src"}}}"#);
    file("vendor/composer/installed.json", r#"{"packages": [{"install-path": "../acme/lib", "autoload": {"psr-4": {"Acme\\Lib\\": "src"}}}]}"#);
    file("src/Lib/Client.php", "<?php\n\nnamespace Acme\\Lib;\n\nfinal class Client\n{\n}\n");
    file("vendor/acme/lib/src/Client.php", "<?php\n\nnamespace Acme\\Lib;\n\nfinal class Client\n{\n}\n");

    let is_own = Project::open(&directory).unwrap().is_own("Acme\\Lib\\Client");
    fs::remove_dir_all(&directory).unwrap();

    assert!(!is_own);
}

fn mail_helper_project(name: &str, autoload: &str, helper: &str) -> Vec<(String, bool)> {
    let directory = twa::temp_directory(name).unwrap();
    let file = |path: &str, text: &str| {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    file("composer.json", &format!(r#"{{"autoload": {{"psr-4": {{"App\\": "src"}}, {autoload}}}}}"#));
    file("vendor/composer/installed.json", r#"{"packages": []}"#);
    file(
        helper,
        "<?php\n\nnamespace Helpers;\n\nuse Temporal\\Activity\\ActivityOptions;\nuse Temporal\\Workflow;\n\nfinal class Mails\n{\n    public static function start()\n    {\n        return Workflow::executeActivity('send', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');\n    }\n}\n",
    );
    file(
        "src/PendingWorkflow.php",
        "<?php\n\nnamespace App;\n\nuse Helpers\\Mails;\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class PendingWorkflow\n{\n    #[WorkflowMethod]\n    public function run()\n    {\n        $pending = Mails::start();\n\n        return 1;\n    }\n}\n",
    );
    let options = serde_json::from_value(serde_json::json!({ "standard": true })).unwrap();
    let cases = Cases::convert(&Project::open(&directory).unwrap(), "App\\PendingWorkflow", &options).unwrap();
    let outcomes = cases.check(&directory.join("model")).unwrap();
    fs::remove_dir_all(&directory).unwrap();

    outcomes.into_iter().filter(|outcome| outcome.check == "StandardNoOpenOperationAtTheEnd").map(|outcome| (outcome.check, outcome.passed)).collect()
}

#[test]
fn class_of_a_classmap_directory() {
    let outcomes = mail_helper_project("classmap", r#""classmap": ["lib"]"#, "lib/Mails.php");

    assert_eq!(outcomes, [("StandardNoOpenOperationAtTheEnd".to_string(), false)]);
}

#[test]
fn class_of_an_autoload_file() {
    let outcomes = mail_helper_project("files", r#""files": ["helpers/mails.php"]"#, "helpers/mails.php");

    assert_eq!(outcomes, [("StandardNoOpenOperationAtTheEnd".to_string(), false)]);
}

#[test]
fn classmap_with_a_link_loop_ends() {
    let directory = twa::temp_directory("classmap-loop").unwrap();
    let file = |path: &str, text: &str| {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    file("composer.json", r#"{"autoload": {"psr-4": {"App\\": "src"}, "classmap": ["lib"]}}"#);
    file("lib/Helper.php", "<?php\n\nnamespace Helpers;\n\nfinal class Helper\n{\n}\n");
    file(
        "src/Clean.php",
        "<?php\n\nnamespace App;\n\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class Clean\n{\n    #[WorkflowMethod]\n    public function run()\n    {\n        return 1;\n    }\n}\n",
    );
    std::os::unix::fs::symlink(".", directory.join("lib/a")).unwrap();
    std::os::unix::fs::symlink(".", directory.join("lib/b")).unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["lint", directory.to_str().unwrap(), "App\\Clean"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    child.kill().unwrap_or_default();
    let output = child.wait_with_output().unwrap();
    fs::remove_dir_all(&directory).unwrap();

    assert_eq!((output.status.code(), String::from_utf8(output.stdout).unwrap()), (Some(0), "[]\n".to_string()));
}

fn tool(arguments: &[&std::ffi::OsStr]) -> (Option<i32>, String) {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).args(arguments).output().unwrap();
    (output.status.code(), String::from_utf8(output.stderr).unwrap())
}

pub(crate) fn place(name: &str) -> std::path::PathBuf {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/places").join(name);
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn timer(project: &std::path::Path, output: &std::path::Path) -> (Option<i32>, String) {
    tool(&[project.as_os_str(), "App\\TimerWorkflow".as_ref(), output.as_os_str()])
}

#[test]
fn composer_json_that_is_not_json_is_named() {
    let directory = place("invalid-composer");
    fs::write(directory.join("composer.json"), "{x}").unwrap();

    assert_eq!(
        timer(&directory, &directory.join("model")),
        (Some(2), format!("The file {} is not valid JSON at line 1, column 2. Correct the JSON.\n", directory.join("composer.json").display()))
    );
}

#[test]
fn project_directory_that_does_not_exist_is_named() {
    let project = place("absent").join("project");

    assert_eq!(
        timer(&project, &place("absent").join("model")),
        (Some(2), format!("The project directory {} does not exist. Give the directory of a Composer project.\n", project.display()))
    );
}

#[test]
fn project_path_that_is_a_file_is_named() {
    let project = crate::support::project().join("composer.json");

    assert_eq!(
        timer(&project, &place("file-project").join("model")),
        (Some(2), format!("The project directory {} is a file. Give the directory of a Composer project.\n", project.display()))
    );
}

#[test]
fn output_path_that_is_a_file_is_named() {
    let output = place("file-output").join("model");
    fs::write(&output, "").unwrap();

    assert_eq!(
        timer(&crate::support::project(), &output),
        (
            Some(2),
            format!(
                "The tool cannot write into the output directory {}, because the path is a file. Give an output directory that the tool can write.\n",
                output.display()
            )
        )
    );
}

#[test]
fn read_only_output_directory_is_named() {
    use std::os::unix::fs::PermissionsExt;

    let output = place("read-only").join("model");
    fs::create_dir_all(&output).unwrap();
    fs::set_permissions(&output, fs::Permissions::from_mode(0o555)).unwrap();

    assert_eq!(
        timer(&crate::support::project(), &output),
        (
            Some(2),
            format!(
                "The tool cannot write into the output directory {}, because the tool has no permission to write there. Give an output directory that the tool can write.\n",
                output.display()
            )
        )
    );
}

#[test]
fn project_directory_as_the_output_is_refused() {
    let project = crate::support::project();

    assert_eq!(
        timer(&project, &project),
        (
            Some(2),
            format!(
                "The output directory {} is the project directory. Give a separate output directory, because the tool overwrites the files there that have the names of its model files.\n",
                project.display()
            )
        )
    );
}

#[test]
fn output_directory_inside_vendor_is_refused() {
    let output = crate::support::project().join("vendor/twa-model");

    assert_eq!(
        (timer(&crate::support::project(), &output), output.exists()),
        (
            (
                Some(2),
                format!(
                    "The output directory {} is inside the vendor directory of the project. Give a separate output directory, because the tool overwrites the files there that have the names of its model files.\n",
                    output.display()
                )
            ),
            false
        )
    );
}

#[test]
fn replay_is_not_a_command() {
    assert_eq!(
        tool(&["replay".as_ref(), crate::support::project().as_os_str(), place("replay").as_os_str()]),
        (Some(2), "The project directory replay does not exist. Give the directory of a Composer project.\n".into())
    );
}

#[test]
fn test_has_no_option_run() {
    assert_eq!(
        tool(&["test".as_ref(), "--run".as_ref(), crate::support::project().as_os_str(), "rules".as_ref(), place("test-run").as_os_str()]),
        (Some(2), "The command test has no option --run. Remove --run.\n".into())
    );
}

#[test]
fn audit_has_no_option_run() {
    assert_eq!(
        tool(&["audit".as_ref(), "--run".as_ref(), crate::support::project().as_os_str(), place("audit-run").as_os_str()]),
        (Some(2), "The command audit has no option --run. Remove --run.\n".into())
    );
}

#[test]
fn lint_has_no_option_text() {
    assert_eq!(
        tool(&["--text".as_ref(), "lint".as_ref(), crate::support::project().as_os_str(), "App\\TimerWorkflow".as_ref()]),
        (Some(2), "The command lint has no option --text. Remove --text.\n".into())
    );
}

fn convert(class: &str) -> (Option<i32>, String, String) {
    let output = place(std::thread::current().name().unwrap());
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg(crate::support::project()).arg(class).arg(&output).output().unwrap();
    (result.status.code(), String::from_utf8(result.stdout).unwrap(), String::from_utf8(result.stderr).unwrap())
}

fn timer_model() -> String {
    format!("{}\n", place(std::thread::current().name().unwrap()).join("TimerWorkflow.tla").display())
}

#[test]
fn class_with_a_leading_backslash_is_found() {
    assert_eq!(convert("\\App\\TimerWorkflow"), (Some(0), timer_model(), String::new()));
}

#[test]
fn class_in_another_case_is_found() {
    assert_eq!(convert("app\\timerworkflow"), (Some(0), timer_model(), String::new()));
}

#[test]
fn class_with_forward_slashes_is_refused() {
    assert_eq!(
        convert("App/TimerWorkflow"),
        (Some(2), String::new(), "The class name App/TimerWorkflow contains forward slashes. Write it with backslashes: App\\TimerWorkflow.\n".to_string())
    );
}

#[test]
fn absent_class_names_the_nearest_workflow_class() {
    assert_eq!(
        convert("App\\TimerWorkflo"),
        (Some(2), String::new(), "The class App\\TimerWorkflo does not exist. Change App\\TimerWorkflo to App\\TimerWorkflow.\n".to_string())
    );
}

#[test]
fn absent_class_lists_a_short_list_of_workflow_classes() {
    let output = place("absent-class-list");

    assert_eq!(
        tool(&[crate::support::project().join("audit").as_os_str(), "Example\\Nothing".as_ref(), output.as_os_str()]),
        (
            Some(2),
            "The class Example\\Nothing does not exist. Give the name of a workflow class. Workflow classes: Example\\Clean, Example\\Pending, Example\\Refused.\n"
                .to_string()
        )
    );
}

pub(crate) const SIMPLE: &str = "<?php\n\nnamespace Rev;\n\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class Simple\n{\n    #[WorkflowMethod]\n    public function run()\n    {\n        return 1;\n    }\n}\n";
const TWICE: &str = "The class Rev\\Simple is declared in src/Second.php and in src/Simple.php. Keep one declaration.\n";

fn declared_twice(name: &str, second: &str) -> std::path::PathBuf {
    let directory = place(name);
    let file = |path: &str, text: &str| {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    file("composer.json", r#"{"autoload": {"psr-4": {"Rev\\": "src"}}}"#);
    file("vendor/composer/installed.json", r#"{"packages": [{"install-path": "../acme/lib", "autoload": {"psr-4": {"Rev\\": "src"}}}]}"#);
    file("src/Simple.php", SIMPLE);
    file(second, &SIMPLE.replace("return 1;", "return time();"));
    directory
}

#[test]
fn class_declared_in_two_files_is_refused_in_check() {
    let project = declared_twice("twice-check", "src/Second.php");

    assert_eq!(tool(&["check".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref(), project.join("model").as_os_str()]), (Some(2), TWICE.into()));
}

#[test]
fn class_declared_in_two_files_is_refused_in_lint() {
    let project = declared_twice("twice-lint", "src/Second.php");

    assert_eq!(tool(&["lint".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref()]), (Some(2), TWICE.into()));
}

#[test]
fn class_declared_in_two_files_is_refused_in_project_lint() {
    let project = declared_twice("twice-project-lint", "src/Second.php");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg("lint").arg(&project).output().unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap()),
        (Some(2), "[]\n".to_string(), TWICE.to_string())
    );
}

#[test]
fn class_declared_in_two_files_is_refused_in_audit() {
    let project = declared_twice("twice-audit", "src/Second.php");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(&project).arg(project.join("model")).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        (output.status.code(), report["classes"][0]["error"].clone(), report["summary"]["refused"].clone()),
        (Some(2), serde_json::Value::from(TWICE.trim_end()), serde_json::Value::from(1))
    );
}

#[test]
fn second_declaration_in_vendor_does_not_count() {
    let own = declared_twice("twice-own", "src/Second.php");
    let vendor = declared_twice("twice-vendor", "vendor/acme/lib/src/Simple.php");
    let lint = |project: &std::path::Path| tool(&["lint".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref()]);

    assert_eq!([lint(&own), lint(&vendor)], [(Some(2), TWICE.to_string()), (Some(0), String::new())]);
}

#[test]
fn composer_json_nested_deeper_than_the_json_limit_is_named() {
    let directory = place("nested-composer");
    fs::write(directory.join("composer.json"), format!(r#"{{"autoload": {}{}}}"#, "[".repeat(127), "]".repeat(127))).unwrap();

    assert_eq!(
        timer(&directory, &directory.join("model")),
        (
            Some(2),
            format!(
                "The file {} nests JSON values deeper than 127 levels at line 1, column 140. Use at most 127 levels.\n",
                directory.join("composer.json").display()
            )
        )
    );
}

#[test]
fn empty_source_file_of_the_class_is_named() {
    let project = place("empty-source");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join("composer.json"), r#"{"autoload": {"psr-4": {"Rev\\": "src"}}}"#).unwrap();
    fs::write(project.join("src/Simple.php"), "").unwrap();

    assert_eq!(
        tool(&["check".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref(), project.join("model").as_os_str()]),
        (Some(2), "The file src/Simple.php is empty. Declare the class Rev\\Simple in it.\n".into())
    );
}

#[test]
fn project_lint_names_an_unreadable_file() {
    use std::os::unix::fs::PermissionsExt;

    let project = place("unreadable-lint");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join("composer.json"), r#"{"autoload": {"psr-4": {"Rev\\": "src"}}}"#).unwrap();
    let file = project.join("src/Simple.php");
    fs::write(&file, SIMPLE).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    let result = tool(&["lint".as_ref(), project.as_os_str()]);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();

    assert_eq!(
        result,
        (Some(2), format!("The tool cannot read the file {}: Permission denied (os error 13). Give the path of a file that exists.\n", file.display()))
    );
}

fn vendor_refusal(output: &std::path::Path) -> String {
    format!(
        "The output directory {} is inside the vendor directory of the project. Give a separate output directory, because the tool overwrites the files there that have the names of its model files.\n",
        output.display()
    )
}

#[test]
fn output_directory_inside_a_vendor_directory_that_does_not_exist_is_refused() {
    let project = place("vendor-absent");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join("composer.json"), r#"{"autoload": {"psr-4": {"Rev\\": "src"}}}"#).unwrap();
    fs::write(project.join("src/Simple.php"), SIMPLE).unwrap();
    let output = project.join("vendor/model");

    assert_eq!(
        (tool(&["check".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref(), output.as_os_str()]), project.join("vendor").exists()),
        ((Some(2), vendor_refusal(&output)), false)
    );
}

#[test]
fn output_directory_that_leads_into_vendor_through_a_parent_step_is_refused() {
    let project = crate::support::project();
    let output = project.join("twa-absent/../vendor/twa-model");

    assert_eq!(
        (timer(&project, &output), project.join("twa-absent").exists(), project.join("vendor/twa-model").exists()),
        ((Some(2), vendor_refusal(&output)), false, false)
    );
}

#[test]
fn project_without_the_sdk_needs_composer_install() {
    let directory = twa::temp_directory("without-sdk").unwrap();
    fs::create_dir_all(directory.join("src")).unwrap();
    fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#).unwrap();
    fs::write(
        directory.join("src/LoneWorkflow.php"),
        "<?php\n\nnamespace App;\n\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class LoneWorkflow\n{\n    #[WorkflowMethod]\n    public function run()\n    {\n        return new \\Temporal\\Workflow\\Saga();\n    }\n}\n",
    )
    .unwrap();

    let error = twa::Model::convert(&Project::open(&directory).unwrap(), "App\\LoneWorkflow", &twa::ModelOptions::default()).err();
    fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        error,
        Some(twa::Error::Unsupported {
            reason: "The project has no Temporal PHP SDK, so the class Temporal\\Workflow\\Saga does not exist".into(),
            file: "LoneWorkflow.php".into(),
            line: 14,
            action: "Run composer install in the project directory, so that vendor contains the package temporal/sdk.".into()
        })
    );
}

const MISPLACED: &str =
    "Composer cannot load the class Rev\\Simple from src/Other.php. Move the class to src/Simple.php, or add src/Other.php to autoload in composer.json.\n";

fn misplaced(name: &str, autoload: &str) -> std::path::PathBuf {
    let directory = place(name);
    fs::create_dir_all(directory.join("src")).unwrap();
    fs::write(directory.join("composer.json"), format!(r#"{{"autoload": {{"psr-4": {{"Rev\\": "src"}}{autoload}}}}}"#)).unwrap();
    fs::write(directory.join("src/Other.php"), SIMPLE).unwrap();
    fs::write(directory.join("src/Good.php"), SIMPLE.replace("class Simple", "class Good").replace("return 1;", "return time();")).unwrap();
    directory
}

#[test]
fn misplaced_class_is_refused_in_check() {
    let project = misplaced("misplaced-check", "");

    assert_eq!(tool(&["check".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref(), project.join("model").as_os_str()]), (Some(2), MISPLACED.into()));
}

#[test]
fn misplaced_class_is_refused_in_lint() {
    let project = misplaced("misplaced-lint", "");

    assert_eq!(tool(&["lint".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref()]), (Some(2), MISPLACED.into()));
}

#[test]
fn misplaced_class_is_refused_in_audit_and_the_other_class_is_checked() {
    let project = misplaced("misplaced-audit", "");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(&project).arg(project.join("model")).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        (output.status.code(), report["classes"][1]["error"].clone(), report["summary"]["checked"].clone(), report["summary"]["refused"].clone()),
        (Some(1), serde_json::Value::from(MISPLACED.trim_end()), serde_json::Value::from(1), serde_json::Value::from(1))
    );
}

#[test]
fn misplaced_class_is_refused_in_project_lint_and_the_other_class_is_linted() {
    let project = misplaced("misplaced-project-lint", "");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg("lint").arg(&project).output().unwrap();
    let findings = serde_json::json!([{
        "class": "Rev\\Good", "construct": "time()", "reason": "wall clock", "file": "src/Good.php",
        "line": 14, "column": 16, "start": 212, "end": 216, "chain": ["Rev\\Good::run"]
    }]);

    assert_eq!(
        (output.status.code(), serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap()),
        (Some(2), findings, MISPLACED.to_string())
    );
}

#[test]
fn misplaced_class_is_accepted_when_classmap_lists_its_file() {
    let check = |project: &std::path::Path| tool(&["check".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref(), project.join("model").as_os_str()]);

    assert_eq!(
        [check(&misplaced("misplaced-psr4", "")), check(&misplaced("misplaced-classmap", r#", "classmap": ["src/Other.php"]"#))],
        [(Some(2), MISPLACED.to_string()), (Some(0), String::new())]
    );
}

#[test]
fn classmap_class_is_found_by_check_lint_and_audit() {
    let run = |arguments: &[&std::ffi::OsStr]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).args(arguments).output().unwrap();
        let mut stdout: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
        if let Some(summary) = stdout.get_mut("summary").and_then(serde_json::Value::as_object_mut) {
            summary.remove("seconds");
            stdout = serde_json::Value::Object(summary.clone());
        }
        (output.status.code(), stdout, String::from_utf8(output.stderr).unwrap())
    };
    let commands = |project: std::path::PathBuf| {
        [
            run(&["check".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref(), project.join("model").as_os_str()]),
            run(&["lint".as_ref(), project.as_os_str(), "Rev\\Simple".as_ref()]),
            run(&["lint".as_ref(), project.as_os_str()]),
            run(&["audit".as_ref(), project.as_os_str(), project.join("audited").as_os_str()]),
        ]
    };
    let finding = serde_json::json!([{
        "class": "Rev\\Good", "construct": "time()", "reason": "wall clock", "file": "src/Good.php",
        "line": 14, "column": 16, "start": 212, "end": 216, "chain": ["Rev\\Good::run"]
    }]);
    let holds = |check: &str| {
        serde_json::json!({
            "class": "Rev\\Simple", "rule": check, "check": check, "passed": true, "verdict": "holds", "message": null, "trace": []
        })
    };
    let outcomes =
        ["StandardCanFinish", "StandardFinishes", "StandardNoOpenOperationAtTheEnd", "StandardNoPhpError", "StandardHandlersFinishAtTheEnd"].map(holds);
    let summary = serde_json::json!({"classes": 2, "checked": 2, "refused": 0, "findings": 1, "violated": 0, "undetermined": 0});
    let expected = [
        (Some(0), serde_json::json!(outcomes), String::new()),
        (Some(0), serde_json::json!([]), String::new()),
        (Some(1), finding, String::new()),
        (Some(1), summary, String::new()),
    ];

    assert_eq!(
        [commands(misplaced("classmap-file", r#", "classmap": ["src/Other.php"]"#)), commands(misplaced("classmap-directory", r#", "classmap": ["src"]"#))],
        [expected.clone(), expected]
    );
}

#[test]
fn helper_class_declared_in_two_files_is_no_workflow() {
    let project = place("twice-helper");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join("composer.json"), r#"{"autoload": {"psr-4": {"Rev\\": "src"}}}"#).unwrap();
    fs::write(project.join("src/Simple.php"), format!("{SIMPLE}\nfinal class Helper\n{{\n}}\n")).unwrap();
    fs::write(project.join("src/Helper.php"), "<?php\n\nnamespace Rev;\n\nfinal class Helper\n{\n    public const USER = Simple::class;\n}\n").unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg("lint").arg(&project).output().unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap()),
        (Some(0), "[]\n".to_string(), String::new())
    );
}

pub(crate) fn audited_classes(name: &str, autoload: &str, files: &[(&str, String)]) -> serde_json::Value {
    let project = place(name);
    fs::write(project.join("composer.json"), format!(r#"{{"autoload": {autoload}}}"#)).unwrap();
    for (path, text) in files {
        fs::create_dir_all(project.join(path).parent().unwrap()).unwrap();
        fs::write(project.join(path), text).unwrap();
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(&project).arg(project.join("audited")).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_default();

    report["classes"].as_array().into_iter().flatten().map(|class| serde_json::json!([class["class"], class["file"], class["error"]])).collect()
}

pub(crate) fn simple(class: &str) -> String {
    SIMPLE.replace("class Simple", &format!("class {class}"))
}

#[test]
fn audit_finds_the_workflows_of_classmap_and_files() {
    let classes = audited_classes(
        "audit-listed",
        r#"{"classmap": ["lib"], "files": ["boot.php"]}"#,
        &[("lib/deep/feature.php", simple("Mapped")), ("boot.php", simple("Booted"))],
    );

    assert_eq!(classes, serde_json::json!([["Rev\\Booted", "boot.php", null], ["Rev\\Mapped", "lib/deep/feature.php", null]]));
}

#[test]
fn audit_of_a_classmap_with_the_project_directory_skips_vendor() {
    let classes = audited_classes("audit-root", r#"{"classmap": ["."]}"#, &[("feature.php", simple("Own")), ("vendor/acme/Foreign.php", simple("Foreign"))]);

    assert_eq!(classes, serde_json::json!([["Rev\\Own", "feature.php", null]]));
}

#[test]
fn audit_names_each_classmap_file_that_it_cannot_parse() {
    let broken = SIMPLE.replace("return 1;", "return 1");
    let classes = audited_classes("audit-broken", r#"{"classmap": ["lib"]}"#, &[("lib/first.php", broken.clone()), ("lib/second.php", broken)]);

    let error = |file: &str| format!("Expected one of `Semicolon`, `CloseTag`, found `RightBrace` in {file}:15. Correct the syntax of the file.");
    assert_eq!(classes, serde_json::json!([["lib/first.php", "lib/first.php", error("first.php")], ["lib/second.php", "lib/second.php", error("second.php")]]));
}

fn audited_project(files: &[(&str, &str)]) -> Vec<(String, String, Option<String>)> {
    let directory = twa::temp_directory("unlisted").unwrap();
    for (path, text) in files {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let report = twa::audit(&directory, &directory.join("target"), 20, 1024).map(|(report, _)| report).unwrap();
    fs::remove_dir_all(&directory).unwrap();
    let text = |value: &serde_json::Value| value.as_str().map(String::from);

    let classes = report["classes"].as_array().unwrap();
    classes.iter().map(|class| (text(&class["class"]).unwrap(), text(&class["file"]).unwrap(), text(&class["error"]))).collect()
}

const PARCEL_CONTRACT: &str = "<?php\n\nnamespace Shipping;\n\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\ninterface ParcelContract\n{\n    #[WorkflowMethod]\n    public function run();\n}\n";
const PARCEL_WORKFLOW: &str = "<?php\n\nnamespace Shipping;\n\nfinal class ParcelWorkflow implements ParcelContract\n{\n    public function run()\n    {\n        return Label::text();\n    }\n}\n";
const LABEL: &str =
    "<?php\n\nnamespace Shipping;\n\nfinal class Label\n{\n    public static function text(): string\n    {\n        return 'fragile';\n    }\n}\n";

#[test]
fn workflow_that_composer_does_not_load() {
    let classes = audited_project(&[
        ("composer.json", r#"{"autoload": {"files": ["helpers.php"]}}"#),
        ("helpers.php", "<?php\n\nfunction now_text(): string\n{\n    return 'now';\n}\n"),
        ("code/shipping/contract.php", PARCEL_CONTRACT),
        ("code/shipping/workflow.php", PARCEL_WORKFLOW),
        ("code/shipping/label.php", LABEL),
        ("vendor/other/code/Copy.php", &PARCEL_WORKFLOW.replace("ParcelWorkflow", "VendorWorkflow")),
    ]);

    assert_eq!(classes, [("Shipping\\ParcelWorkflow".to_string(), "code/shipping/workflow.php".to_string(), None)]);
}

#[test]
fn workflow_outside_the_autoload_of_a_project_with_a_loaded_workflow() {
    let classes = audited_project(&[
        ("composer.json", r#"{"autoload": {"psr-4": {"Shipping\\": "src"}}}"#),
        ("src/ParcelContract.php", PARCEL_CONTRACT),
        ("src/ParcelWorkflow.php", PARCEL_WORKFLOW),
        ("src/Label.php", LABEL),
        ("drafts/DraftWorkflow.php", &PARCEL_WORKFLOW.replace("ParcelWorkflow", "DraftWorkflow")),
    ]);

    assert_eq!(classes, [("Shipping\\ParcelWorkflow".to_string(), "src/ParcelWorkflow.php".to_string(), None)]);
}

#[test]
fn workflow_of_an_interface_from_a_package() {
    let classes = audited_project(&[
        ("composer.json", r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#),
        ("vendor/composer/installed.json", r#"{"packages": [{"install-path": "../acme/contracts", "autoload": {"psr-4": {"Shipping\\": "src"}}}]}"#),
        ("vendor/acme/contracts/src/ParcelContract.php", PARCEL_CONTRACT),
        (
            "src/Parcel.php",
            "<?php\n\nnamespace App;\n\nuse Shipping\\ParcelContract;\nuse Temporal\\Workflow;\n\nfinal class Parcel implements ParcelContract\n{\n    public function run()\n    {\n        yield Workflow::timer(5);\n    }\n}\n",
        ),
        (
            "src/Clock.php",
            "<?php\n\nnamespace App;\n\nuse Temporal\\Workflow;\n\nfinal class Clock implements \\Stringable\n{\n    public function __toString(): string\n    {\n        return Workflow::now()->format('c');\n    }\n}\n",
        ),
    ]);

    assert_eq!(classes, [("App\\Parcel".to_string(), "src/Parcel.php".to_string(), None)]);
}

#[test]
fn sdk_whose_activity_call_waits_for_the_result() {
    let proxy = "<?php\n\nnamespace Temporal\\Internal\\Workflow;\n\nfinal class ActivityProxy\n{\n    public function __call(string $method, array $args = []): mixed\n    {\n    }\n}\n";
    let classes = audited_project(&[
        ("composer.json", r#"{"autoload": {"psr-4": {"Shipping\\": "src"}}}"#),
        ("vendor/composer/installed.json", r#"{"packages": [{"install-path": "../temporal/sdk", "autoload": {"psr-4": {"Temporal\\": "src"}}}]}"#),
        ("vendor/temporal/sdk/src/Internal/Workflow/ActivityProxy.php", proxy),
        ("src/ParcelContract.php", PARCEL_CONTRACT),
        ("src/ParcelWorkflow.php", PARCEL_WORKFLOW),
        ("src/Label.php", LABEL),
    ]);
    let reason = "The temporal/sdk of the project gives the result of an activity call and not a promise. The tool has the rules of the official temporal/sdk, where the call gives a promise. Install the official temporal/sdk.";

    assert_eq!(classes, [("Shipping\\ParcelWorkflow".to_string(), "src/ParcelWorkflow.php".to_string(), Some(reason.to_string()))]);
}

fn refusal_of(contract: &str, workflow: &str) -> Option<String> {
    let classes = audited_project(&[
        ("composer.json", r#"{"autoload": {"psr-4": {"Shipping\\": "src"}}}"#),
        ("src/ParcelContract.php", contract),
        ("src/ParcelWorkflow.php", workflow),
        ("src/Label.php", LABEL),
    ]);

    classes.into_iter().find(|(class, ..)| class == "Shipping\\ParcelWorkflow").and_then(|(_, _, error)| error)
}

const HEAD: &str =
    "<?php\n\nnamespace Shipping;\n\nuse Temporal\\Workflow;\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n";

#[test]
fn generator_method_with_the_return_type_void() {
    let contract = format!("{HEAD}#[WorkflowInterface]\ninterface ParcelContract\n{{\n    #[WorkflowMethod]\n    public function run();\n}}\n");
    let workflow = format!(
        "{HEAD}final class ParcelWorkflow implements ParcelContract\n{{\n    public function run(): void\n    {{\n        yield Workflow::timer(1);\n    }}\n}}\n"
    );
    let reason = "PHP cannot load the class Shipping\\ParcelWorkflow, because the method run() contains yield and has the return type void in ParcelWorkflow.php:11. Declare the return type \\Generator.";

    assert_eq!(refusal_of(&contract, &workflow), Some(reason.to_string()));
}

#[test]
fn parameter_type_that_the_file_does_not_import() {
    let contract = format!(
        "{HEAD}use Ramsey\\Uuid\\UuidInterface;\n\n#[WorkflowInterface]\ninterface ParcelContract\n{{\n    #[WorkflowMethod]\n    public function run(UuidInterface $id);\n}}\n"
    );
    let workflow = format!(
        "{HEAD}final class ParcelWorkflow implements ParcelContract\n{{\n    public function run(UuidInterface $id)\n    {{\n        yield Workflow::timer(1);\n    }}\n}}\n"
    );
    let reason = "PHP cannot load the class Shipping\\ParcelWorkflow, because the parameter $id of run() has the type Shipping\\UuidInterface and Shipping\\ParcelContract declares the type Ramsey\\Uuid\\UuidInterface in ParcelWorkflow.php:11. Declare the same parameter type, or import the class with use.";

    assert_eq!(refusal_of(&contract, &workflow), Some(reason.to_string()));
}
