use std::fs;
use std::path::{Path, PathBuf};
use twa_model::lint::lint;
use twa_model::project::open;
use twa_model::workflow::Workflow;

const FLOW: &str = "<?php namespace App; use Psr\\Log\\LoggerInterface; use React\\Promise\\Deferred; use Temporal\\Workflow; use Temporal\\Workflow\\{WorkflowInterface, WorkflowMethod};
#[WorkflowInterface] class Flow { #[WorkflowMethod] function run(LoggerInterface $log) {
$log->info('a');
$own = new Deferred;
$own->resolve(1);
Workflow::executeActivity('pay');
yield $own->promise();
return time(); } }";
const PROXY: &str = "<?php namespace Temporal\\Internal\\Workflow; class ActivityProxy { function __call(string $method, array $arguments = []): RESULT {} }";

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("project-{name}"));
    for (path, text) in files.iter().chain(&[("composer.json", r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#), ("src/Flow.php", FLOW)]) {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    folder
}

fn lock(url: &str) -> String {
    format!(r#"{{"packages": [{{"name": "temporal/sdk", "source": {{"url": "{url}"}}}}]}}"#)
}

fn with_proxy(name: &str, result: &str) -> Option<String> {
    let installed = r#"{"packages": [{"name": "temporal/sdk", "install-path": "../temporal/sdk", "autoload": {"psr-4": {"Temporal\\": "src"}}}]}"#;
    let sign = "<?php namespace Temporal\\Workflow; class WorkflowInterface {}";
    let files = [
        ("vendor/composer/installed.json", installed),
        ("vendor/temporal/sdk/src/Workflow/WorkflowInterface.php", sign),
        ("vendor/temporal/sdk/src/Internal/Workflow/ActivityProxy.php", &PROXY.replace("RESULT", result)),
    ];

    open(&folder(name, &files)).err()
}

#[test]
fn a_project_without_packages_uses_the_own_ones() {
    let index = open(&folder("own", &[])).unwrap();
    let workflow = Workflow::of(&index, "App\\Flow").unwrap().unwrap();
    let findings = lint(&index, &workflow).findings;

    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].construct, "Temporal\\Workflow::executeActivity()");
    assert_eq!(findings[0].unknown, None);
    assert_eq!(findings[1].construct, "time()");
    assert_eq!(findings[1].unknown, None);
}

#[test]
fn the_lock_can_name_the_official_sdk() {
    let folder = folder("official", &[("composer.lock", &lock("https://github.com/temporalio/sdk-php.git"))]);

    assert_eq!(open(&folder).err(), None);
}

#[test]
fn the_lock_cannot_name_another_sdk() {
    let folder = folder("locked", &[("composer.lock", &lock("https://example.com/sdk.git"))]);

    assert_eq!(
        open(&folder).err().unwrap(),
        "The project has no Temporal PHP SDK in vendor, and composer.lock takes temporal/sdk from https://example.com/sdk.git. The tool contains only the official temporal/sdk. Run composer install."
    );
}

#[test]
fn an_installed_sdk_that_gives_a_promise_is_accepted() {
    assert_eq!(with_proxy("promise", "\\React\\Promise\\PromiseInterface"), None);
}

#[test]
fn an_installed_sdk_that_gives_a_result_is_refused() {
    assert_eq!(
        with_proxy("result", "mixed").unwrap(),
        "The temporal/sdk of the project gives the result of an activity call and not a promise. The tool has the rules of the official temporal/sdk, where the call gives a promise. Install the official temporal/sdk."
    );
}
