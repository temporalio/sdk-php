use serde_json::Value;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

fn audited(fixture: &str, has_vendor: bool) -> Vec<Value> {
    let source = Path::new("tests/php/audit").join(fixture);
    let directory = twa::temp_directory("without-vendor").unwrap();
    fs::create_dir(directory.join("src")).unwrap();
    fs::copy(source.join("composer.json"), directory.join("composer.json")).unwrap();
    for file in fs::read_dir(source.join("src")).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), directory.join("src").join(file.file_name())).unwrap();
    }
    if has_vendor {
        symlink(Path::new("tests/php/vendor").canonicalize().unwrap(), directory.join("vendor")).unwrap();
    }
    let report = twa::audit(&directory, &directory.join("target"), 20, 1024).map(|(report, _)| report).unwrap();
    fs::remove_dir_all(&directory).unwrap();
    let mut classes = report["classes"].as_array().unwrap().clone();
    classes.iter_mut().for_each(|class| drop(class.as_object_mut().unwrap().remove("seconds")));

    classes
}

#[test]
fn classes_of_the_sdk_give_the_same_reports_without_vendor() {
    let reports = audited("sdk", false);

    for (without, with) in reports.iter().zip(audited("sdk", true)) {
        assert_eq!(*without, with);
    }
    assert_eq!(reports.iter().filter_map(|class| class["error"].as_str()).collect::<Vec<_>>(), [""; 0]);
}

fn start_of_notify(class: &str) -> (String, String) {
    let classes = audited("absent_parents", false);
    let class = classes.iter().find(|found| found["class"] == format!("Example\\Absent\\{class}")).unwrap();
    if let Some(error) = class["error"].as_str() {
        return ("refused".into(), error.into());
    }
    let outcome = class["outcomes"].as_array().unwrap().iter().find(|outcome| outcome["check"] == "StandardStarts_notify").unwrap();

    (outcome["verdict"].as_str().unwrap().into(), outcome["message"].as_str().unwrap_or_default().into())
}

const UNKNOWN_PROBLEM: &str = "The tool does not know if Example\\Absent\\Late is an instance of Acme\\Problem, because Acme\\LateProblem, a parent of Example\\Absent\\Late, has no source in the project. Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json.";

#[test]
fn catch_of_an_exception_with_an_absent_interface() {
    assert_eq!(start_of_notify("CaughtAsProblem"), ("refused".into(), UNKNOWN_PROBLEM.into()));
}

#[test]
fn instanceof_of_an_exception_with_an_absent_interface() {
    assert_eq!(start_of_notify("TestedProblem"), ("refused".into(), UNKNOWN_PROBLEM.into()));
}

#[test]
fn instanceof_with_the_name_of_an_absent_interface() {
    assert_eq!(start_of_notify("NamedProblem"), ("refused".into(), UNKNOWN_PROBLEM.into()));
}

#[test]
fn throw_of_a_class_with_an_absent_parent() {
    let expected = "The tool does not know if Example\\Absent\\Declined is an instance of Throwable, because Acme\\PayException, a parent of Example\\Absent\\Declined, has no source in the project. Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json.";

    assert_eq!(start_of_notify("ThrownDeclined"), ("refused".into(), expected.into()));
}

#[test]
fn instanceof_of_an_object_with_an_absent_interface() {
    let (verdict, _) = start_of_notify("PricedOrder");

    assert_eq!(verdict, "possible");
}

#[test]
fn exception_of_an_absent_class() {
    let expected = "No run starts notify, but the model assumes that the call of Gate::check() in CheckedByGate.php:22 raises no PHP error. An exception of this code can go to a catch that starts notify.";

    assert_eq!(start_of_notify("CheckedByGate"), ("undetermined".into(), expected.into()));
}

#[test]
fn known_parent_decides_the_catch() {
    let (verdict, _) = start_of_notify("CaughtAsRuntime");

    assert_eq!(verdict, "holds");
}

#[test]
fn failure_of_an_activity_is_no_absent_class() {
    let (verdict, _) = start_of_notify("FailedActivity");

    assert_eq!(verdict, "violated");
}

#[test]
fn method_with_a_body_in_an_absent_parent() {
    let expected = "The body of the method send() of the class Example\\Absent\\Courier has no source in the project in SentByCourier.php:20. Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json.";

    assert_eq!(start_of_notify("SentByCourier"), ("refused".into(), expected.into()));
}

#[test]
fn constructor_of_an_absent_parent() {
    let expected = "No run starts notify, but the model assumes that the call of new Courier() in BookedCourier.php:20 raises no PHP error. An exception of this code can go to a catch that starts notify.";

    assert_eq!(start_of_notify("BookedCourier"), ("undetermined".into(), expected.into()));
}

#[test]
fn workflow_with_an_absent_parent() {
    let expected = "The tool does not know the methods and the messages of the workflow Example\\Absent\\ApprovedInParent, because Acme\\ApprovedWorkflow, a parent of Example\\Absent\\ApprovedInParent, has no source in the project. Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json.";

    assert_eq!(start_of_notify("ApprovedInParent"), ("refused".into(), expected.into()));
}

#[test]
fn fork_of_the_sdk_in_the_lock_file() {
    let directory = twa::temp_directory("fork").unwrap();
    fs::create_dir(directory.join("src")).unwrap();
    fs::copy("tests/php/audit/sdk/composer.json", directory.join("composer.json")).unwrap();
    fs::copy("tests/php/audit/sdk/src/Refund.php", directory.join("src/Refund.php")).unwrap();
    let lock = r#"{"packages": [{"name": "temporal/sdk", "source": {"url": "https://example.com/fork.git"}}]}"#;
    fs::write(directory.join("composer.lock"), lock).unwrap();

    let error = twa::Model::convert(&twa::Project::open(&directory).unwrap(), "Example\\Sdk\\Refund", &twa::ModelOptions::default()).err();
    fs::remove_dir_all(&directory).unwrap();

    let expected = "The project has no Temporal PHP SDK in vendor, and composer.lock takes temporal/sdk from https://example.com/fork.git. The tool contains only the official temporal/sdk. Run composer install.";
    assert_eq!(error, Some(twa::Error::Project(expected.into())));
}

#[test]
fn throwable_catches_the_failure_of_an_activity() {
    let (verdict, _) = start_of_notify("CaughtAsThrowable");

    assert_eq!(verdict, "holds");
}
