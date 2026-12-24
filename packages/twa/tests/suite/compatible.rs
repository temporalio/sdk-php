use crate::support::project;
use serde_json::{Value, json};
use std::process::Command;

fn check(old: &str, new: &str, options: Option<Value>) -> (i32, Value) {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(std::thread::current().name().unwrap().replace("::", "/"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_twa"));
    command.arg("compatible").arg(project()).arg(format!("App\\Compatible\\{old}")).arg(format!("App\\Compatible\\{new}")).arg(&directory);
    if let Some(world) = options {
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("options.json");
        std::fs::write(&path, world.to_string()).unwrap();
        command.arg(path);
    }
    let output = command.output().unwrap();
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    (output.status.code().unwrap(), serde_json::from_slice(&output.stdout).unwrap())
}

#[test]
fn reorder() {
    assert_eq!(
        check("Sequential", "Reordered", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Sequential.php:18"]}], "later": [{"command": "ExecuteActivity beta", "at": ["workflows/Compatible/Reordered.php:18"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn append() {
    assert_eq!(
        check("Single", "Sequential", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Single.php:18"]}], "later": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Sequential.php:18"]}]},
                    {"batch": [{"event": "reply", "id": 1, "ok": true, "value": [1]}], "earlier": [], "later": [{"command": "ExecuteActivity beta", "at": ["workflows/Compatible/Sequential.php:19"]}]}
                ],
                "message": "The new version sends other commands in the workflow task 2. The difference is in the task that closes the old run. No run that is open differs. The Go replayer rejects the closed history."
            })
        )
    );
}

#[test]
fn argument() {
    assert_eq!(check("Single", "Argument", None), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn private_method() {
    assert_eq!(check("Single", "Helper", None), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn new_signal() {
    assert_eq!(check("Single", "Branch", None), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn signal_handler_that_the_workflow_registers() {
    assert_eq!(check("Branch", "RegisteredBranch", Some(json!({ "signals": { "enable": [[]] } }))), (0, json!({"compatible": true, "states": 6})));
}

#[test]
fn signal_handler_with_the_abandon_policy() {
    assert_eq!(check("Branch", "AbandonedBranch", Some(json!({ "signals": { "enable": [[]] } }))), (0, json!({"compatible": true, "states": 6})));
}

#[test]
fn parallel() {
    assert_eq!(
        check("Sequential", "Parallel", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Sequential.php:18"]}], "later": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Parallel.php:20"]}, {"command": "ExecuteActivity beta", "at": ["workflows/Compatible/Parallel.php:21"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn remove_the_second_activity() {
    let world = json!({"results": {"alpha": [7], "beta": [2]}});
    assert_eq!(
        check("Sequential", "Single", Some(world)),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Sequential.php:18"]}], "later": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Single.php:18"]}]},
                    {"batch": [{"event": "reply", "id": 1, "ok": true, "value": [7]}], "earlier": [{"command": "ExecuteActivity beta", "at": ["workflows/Compatible/Sequential.php:19"]}], "later": []}
                ],
                "message": "The new version sends other commands in the workflow task 2."
            })
        )
    );
}

#[test]
fn patch_reorders_activities() {
    assert_eq!(check("Sequential", "Patched", None), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn patch_drops_default_version() {
    assert_eq!(
        check("Sequential", "Retired", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Sequential.php:18"]}], "later": []}],
                "message": "The new version does not support the version -1 of the change swap."
            })
        )
    );
}

#[test]
fn patch_replays_recorded_version() {
    assert_eq!(check("Patched", "Upgraded", None), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn patch_exceeds_maximum_version() {
    assert_eq!(
        check("Upgraded", "Patched", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Upgraded.php:20", "workflows/Compatible/Upgraded.php:23"]}], "later": []}],
                "message": "The new version does not support the version 2 of the change swap."
            })
        )
    );
}

fn against(reference: &str, prefix: &str, old: &str, new: &str, options: Option<Value>) -> (i32, Value, String) {
    use std::fs;

    let root = twa::temp_directory("compatible").unwrap();
    let directory = root.join(prefix);
    fs::create_dir_all(directory.join("src")).unwrap();
    fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"App\\Compatible\\": "src"}}}"#).unwrap();
    let write = |name: &str| {
        let source = fs::read_to_string(project().join(format!("workflows/Compatible/{name}.php"))).unwrap();
        fs::write(directory.join("src/Example.php"), source.replace(&format!("class {name}"), "class Example")).unwrap();
    };
    let git = |args: &[&str]| {
        let output = Command::new("git").current_dir(&root).args(args).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    };
    if !old.is_empty() {
        write(old);
    }
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["-c", "user.name=test", "-c", "user.email=test@example.com", "commit", "-qm", "Add the workflow"]);
    std::os::unix::fs::symlink(project().join("vendor"), directory.join("vendor")).unwrap();
    write(new);
    let temp = root.join("tmp");
    fs::create_dir(&temp).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_twa"));
    command.current_dir(&root).env("TMPDIR", &temp).args(["compatible", "--against", reference, prefix, "App\\Compatible\\Example", "output"]);
    if let Some(world) = options {
        fs::write(root.join("options.json"), world.to_string()).unwrap();
        command.arg("options.json");
    }
    let output = command.output().unwrap();
    let remaining = fs::read_dir(temp.join("twa-children")).map_or(0, Iterator::count);
    fs::remove_dir_all(root).unwrap();
    assert_eq!(remaining, 0);
    let report = if output.stdout.is_empty() { Value::Null } else { serde_json::from_slice(&output.stdout).unwrap() };
    (output.status.code().unwrap(), report, String::from_utf8(output.stderr).unwrap())
}

#[test]
fn against_reorder() {
    assert_eq!(
        against("HEAD", "packages/my app", "Sequential", "Reordered", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity alpha", "at": ["src/Example.php:18"]}], "later": [{"command": "ExecuteActivity beta", "at": ["src/Example.php:18"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            }),
            String::new()
        )
    );
}

#[test]
fn against_argument() {
    assert_eq!(against("HEAD", ".", "Single", "Argument", None), (0, json!({"compatible": true, "states": 3}), String::new()));
}

#[test]
fn against_unknown_ref() {
    assert_eq!(against("missing", ".", "Single", "Argument", None), (2, Value::Null, "The git ref missing does not exist.\n".into()));
}

#[test]
fn against_missing_class() {
    assert_eq!(against("HEAD", "app", "", "Single", None), (2, Value::Null, "The class App\\Compatible\\Example does not exist at HEAD.\n".into()));
}

#[test]
fn against_outside_repository() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .current_dir(std::env::temp_dir())
        .args(["compatible", "--against", "HEAD", ".", "App\\Example", "output"])
        .output()
        .unwrap();
    assert_eq!((output.status.code(), output.stdout, output.stderr), (Some(2), vec![], b"The directory . is not in a git repository.\n".to_vec()));
}

#[test]
fn against_uses_current_vendor() {
    assert_eq!(against("HEAD", "app", "Patched", "Reordered", None), (0, json!({"compatible": true, "states": 4}), String::new()));
}

#[test]
fn against_options() {
    let world = json!({"failures": {"alpha": ["closed"]}});
    assert_eq!(against("HEAD", ".", "Single", "Argument", Some(world)), (0, json!({"compatible": true, "states": 4}), String::new()));
}

#[test]
fn activity_prefix() {
    assert_eq!(check("OriginalNames", "NewPrefix", Some(json!({"arguments": [false]}))), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn activity_suffix() {
    assert_eq!(
        check("OriginalNames", "NewSuffix", Some(json!({"arguments": [false]}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity Old.Greeting.greet", "at": ["workflows/Compatible/OriginalNames.php:22"]}], "later": [{"command": "ExecuteActivity New.Hello.greet", "at": ["workflows/Compatible/NewSuffix.php:22"]}]},
                    {"batch": [{"event": "reply", "id": 1, "ok": true, "value": [1]}], "earlier": [{"command": "ExecuteActivity Mail.send", "at": ["workflows/Compatible/OriginalNames.php:23"]}], "later": [{"command": "ExecuteActivity Mail.notify", "at": ["workflows/Compatible/NewSuffix.php:23"]}]}
                ],
                "message": "The new version sends other commands in the workflow task 2."
            })
        )
    );
}

#[test]
fn child_prefix() {
    assert_eq!(check("OriginalNames", "NewPrefix", Some(json!({"arguments": [true]}))), (0, json!({"compatible": true, "states": 6})));
}

#[test]
fn child_suffix() {
    assert_eq!(
        check("OriginalNames", "NewSuffix", Some(json!({"arguments": [true]}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteChildWorkflow Old.Greeting.greet", "at": ["workflows/Compatible/OriginalNames.php:19"]}, {"command": "GetChildWorkflowExecution"}], "later": [{"command": "ExecuteChildWorkflow New.Hello.greet", "at": ["workflows/Compatible/NewSuffix.php:19"]}, {"command": "GetChildWorkflowExecution"}]},
                    {"batch": [{"event": "reply", "id": 2, "ok": true, "value": {"2": null}}, {"event": "reply", "id": 1, "ok": true, "value": [1]}], "earlier": [{"command": "ExecuteChildWorkflow Mail.send", "at": ["workflows/Compatible/OriginalNames.php:20"]}, {"command": "GetChildWorkflowExecution"}], "later": [{"command": "ExecuteChildWorkflow Mail.notify", "at": ["workflows/Compatible/NewSuffix.php:20"]}, {"command": "GetChildWorkflowExecution"}]}
                ],
                "message": "The new version sends other commands in the workflow task 2."
            })
        )
    );
}

#[test]
fn rename_parameter() {
    assert_eq!(check("Original", "Renamed", None), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn change_input_comparison() {
    assert_eq!(
        check("Original", "Adjusted", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity a", "at": ["workflows/Compatible/Original.php:17"]}], "later": [{"command": "ExecuteActivity b", "at": ["workflows/Compatible/Adjusted.php:19"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn cancel_before_dispatch() {
    assert_eq!(check("Sequential", "Ghost", None), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn endpoint_and_input_of_a_nexus_operation() {
    assert_eq!(check("OldNexus", "OtherEndpointNexus", None), (0, json!({"compatible": true, "states": 27})));
}

#[test]
fn service_of_a_nexus_operation() {
    assert_eq!(
        check("OldNexus", "OtherServiceNexus", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteNexusOperation Greeting greet", "at": ["workflows/Compatible/OldNexus.php:27"]}, {"command": "GetNexusOperationStarted"}, {"command": "NewTimer", "at": ["workflows/Compatible/OldNexus.php:28", "workflows/Compatible/OldNexus.php:30"]}], "later": [{"command": "ExecuteNexusOperation Farewell greet", "at": ["workflows/Compatible/OtherServiceNexus.php:27"]}, {"command": "GetNexusOperationStarted"}, {"command": "NewTimer", "at": ["workflows/Compatible/OtherServiceNexus.php:28", "workflows/Compatible/OtherServiceNexus.php:30"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn cancel_of_an_abandoned_nexus_operation() {
    assert_eq!(
        check("OldNexus", "AbandonedNexus", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteNexusOperation Greeting greet", "at": ["workflows/Compatible/OldNexus.php:27"]}, {"command": "GetNexusOperationStarted"}, {"command": "NewTimer", "at": ["workflows/Compatible/OldNexus.php:28", "workflows/Compatible/OldNexus.php:30"]}], "later": [{"command": "ExecuteNexusOperation Greeting greet", "at": ["workflows/Compatible/AbandonedNexus.php:27"]}, {"command": "GetNexusOperationStarted"}, {"command": "NewTimer", "at": ["workflows/Compatible/AbandonedNexus.php:28", "workflows/Compatible/AbandonedNexus.php:30"]}]},
                    {"batch": [{"event": "reply", "id": 3, "ok": true, "value": {"3": []}}], "earlier": [{"command": "Cancel nexus greet"}, {"command": "NewTimer", "at": ["workflows/Compatible/OldNexus.php:28", "workflows/Compatible/OldNexus.php:30"]}], "later": [{"command": "NewTimer", "at": ["workflows/Compatible/AbandonedNexus.php:28", "workflows/Compatible/AbandonedNexus.php:30"]}]}
                ],
                "message": "The new version sends other commands in the workflow task 2."
            })
        )
    );
}

#[test]
fn reverse_cancellations() {
    assert_eq!(
        check("StopTimer", "StopWork", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": [{"command": "NewTimer", "at": ["workflows/Compatible/StopTimer.php:17"]},{"command": "ExecuteActivity a", "at": ["workflows/Compatible/StopTimer.php:20"]},{"command": "ExecuteActivity b", "at": ["workflows/Compatible/StopTimer.php:22"]}], "later": [{"command": "NewTimer", "at": ["workflows/Compatible/StopWork.php:17"]},{"command": "ExecuteActivity a", "at": ["workflows/Compatible/StopWork.php:20"]},{"command": "ExecuteActivity b", "at": ["workflows/Compatible/StopWork.php:22"]}]},
                    {"batch": [{"event": "reply","id":3,"ok":true,"value":{"3":1}}], "earlier": [{"command": "Cancel timer"},{"command": "Cancel activity a"}], "later": [{"command": "Cancel activity a"},{"command": "Cancel timer"}]}
                ],
                "message": "The new version sends other commands in the workflow task 2."
            })
        )
    );
}

#[test]
fn change_side_effect_comparison() {
    assert_eq!(
        check("OldSide", "NewSide", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "SideEffect", "at": ["workflows/Compatible/OldSide.php:16"]}, {"command": "ExecuteActivity a", "at": ["workflows/Compatible/OldSide.php:18"]}], "later": [{"command": "SideEffect", "at": ["workflows/Compatible/NewSide.php:16"]}, {"command": "ExecuteActivity b", "at": ["workflows/Compatible/NewSide.php:20"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn change_side_effect_callback() {
    assert_eq!(check("OldSide", "OnlySide", None), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn skip_recorded_callback() {
    assert_eq!(check("OldSide", "SkippedSide", None), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn lose_after_cancel_before_dispatch() {
    assert_eq!(check("Sequential", "Ghost", Some(json!({"lostAttempts": 1}))), (0, json!({"compatible": true, "states": 9})));
}

fn snapshot(old: &str, options: Option<Value>) -> std::path::PathBuf {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(std::thread::current().name().unwrap().replace("::", "/"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_twa"));
    command.current_dir(&directory).arg("snapshot").arg(project()).arg(format!("App\\Compatible\\{old}")).arg("old.json");
    if let Some(world) = options {
        std::fs::write(directory.join("world.json"), world.to_string()).unwrap();
        command.arg("world.json");
    }
    let output = command.output().unwrap();
    assert_eq!((output.status.code(), output.stderr), (Some(0), vec![]));
    directory
}

fn from_snapshot(directory: &std::path::Path, new: &str) -> (i32, Value, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .current_dir(directory)
        .args(["compatible", "--snapshot", "old.json"])
        .arg(project())
        .arg(format!("App\\Compatible\\{new}"))
        .arg("output")
        .output()
        .unwrap();
    let report = if output.stdout.is_empty() { Value::Null } else { serde_json::from_slice(&output.stdout).unwrap() };
    (output.status.code().unwrap(), report, String::from_utf8(output.stderr).unwrap())
}

#[test]
fn snapshot_same_class() {
    let directory = snapshot("Sequential", None);
    assert_eq!(from_snapshot(&directory, "Sequential"), (0, json!({"compatible": true, "states": 4}), String::new()));
}

#[test]
fn snapshot_reorder() {
    let directory = snapshot("Sequential", None);
    let (code, report) = check("Sequential", "Reordered", None);
    assert_eq!(from_snapshot(&directory, "Reordered"), (code, report, String::new()));
}

#[test]
fn snapshot_world() {
    let directory = snapshot("Single", Some(json!({"failures": {"alpha": ["closed"]}})));
    assert_eq!(from_snapshot(&directory, "Argument"), (0, json!({"compatible": true, "states": 17}), String::new()));
}

#[test]
fn failure_of_an_operation_with_an_unknown_result() {
    let world = json!({"failures": {"load": ["closed"]}});

    assert_eq!(check("UnknownResult", "UnknownResult", Some(world)), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn snapshot_failure_of_an_operation_with_an_unknown_result() {
    let directory = snapshot("UnknownResult", Some(json!({"failures": {"load": ["closed"]}})));

    assert_eq!(from_snapshot(&directory, "UnknownResult"), (0, json!({"compatible": true, "states": 17}), String::new()));
}

#[test]
fn snapshot_default_arguments() {
    let directory = snapshot("Original", None);
    assert_eq!(from_snapshot(&directory, "Renamed"), (0, json!({"compatible": true, "states": 4}), String::new()));
}

#[test]
fn snapshot_text() {
    let directory = snapshot("Sequential", None);
    std::fs::write(directory.join("old.json"), "text").unwrap();
    assert_eq!(from_snapshot(&directory, "Sequential"), (2, Value::Null, "The file old.json is not a snapshot of twa.\n".into()));
}

fn changed_snapshot(change: impl FnOnce(&mut Value)) -> std::path::PathBuf {
    let directory = snapshot("Sequential", None);
    let path = directory.join("old.json");
    let mut file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    change(&mut file);
    std::fs::write(path, file.to_string()).unwrap();
    directory
}

#[test]
fn snapshot_missing_format() {
    let directory = changed_snapshot(|file| {
        file.as_object_mut().unwrap().remove("format").unwrap();
    });
    assert_eq!(from_snapshot(&directory, "Sequential"), (2, Value::Null, "The file old.json is not a snapshot of twa.\n".into()));
}

#[test]
fn snapshot_changed_format() {
    let directory = changed_snapshot(|file| file["format"] = json!(2));
    assert_eq!(
        from_snapshot(&directory, "Sequential"),
        (2, Value::Null, "The snapshot old.json has the format 2, and this version reads the format 1.\n".into())
    );
}

#[test]
fn snapshot_changed_runtime() {
    let directory = changed_snapshot(|file| file["runtime"] = json!("0000000000000000"));
    assert_eq!(from_snapshot(&directory, "Sequential"), (2, Value::Null, "The snapshot old.json comes from another version of twa. Make it again.\n".into()));
}

#[test]
fn cancel_activity_order() {
    let start = |version: &str| {
        let file = format!("workflows/Compatible/{version}CancelOrder.php");
        let a = json!({"command": "ExecuteActivity a", "at": [format!("{file}:20"), format!("{file}:28")]});
        json!([a, a, {"command": "ExecuteActivity c", "at": [format!("{file}:31")]}])
    };
    assert_eq!(
        check("OldCancelOrder", "NewCancelOrder", Some(json!({"arguments": [false]}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": start("Old"), "later": start("New")},
                    {"batch": [{"event": "reply", "id": 3, "ok": true, "value": {"3": 1}}], "earlier": [{"command": "Cancel activity a #1"}, {"command": "Cancel activity a #2"}], "later": [{"command": "Cancel activity a #2"}, {"command": "Cancel activity a #1"}]}
                ],
                "message": "The new version sends other commands in the workflow task 2."
            })
        )
    );
}

#[test]
fn cancel_timer_order() {
    let start = |version: &str| {
        let file = format!("workflows/Compatible/{version}CancelOrder.php");
        let timer = json!({"command": "NewTimer", "at": [format!("{file}:18"), format!("{file}:26")]});
        json!([timer, timer, {"command": "ExecuteActivity c", "at": [format!("{file}:31")]}])
    };
    assert_eq!(
        check("OldCancelOrder", "NewCancelOrder", Some(json!({"arguments": [true]}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": start("Old"), "later": start("New")},
                    {"batch": [{"event": "reply", "id": 3, "ok": true, "value": {"3": 1}}], "earlier": [{"command": "Cancel timer #1"}, {"command": "Cancel timer #2"}], "later": [{"command": "Cancel timer #2"}, {"command": "Cancel timer #1"}]}
                ],
                "message": "The new version sends other commands in the workflow task 2."
            })
        )
    );
}

#[test]
fn signal_target() {
    let start = |version: &str| {
        let file = format!("workflows/Compatible/{version}ReadyTarget.php");
        let child = json!({"command": "ExecuteChildWorkflow Child", "at": [format!("{file}:17"), format!("{file}:19")]});
        json!([child, {"command": "GetChildWorkflowExecution"}, child, {"command": "GetChildWorkflowExecution"}])
    };
    let signal = |target: &str, version: &str| {
        let file = format!("workflows/Compatible/{version}ReadyTarget.php");
        json!([{"command": format!("SignalExternalWorkflow go #{target}"), "at": [format!("{file}:20"), format!("{file}:21"), format!("{file}:22")]}])
    };
    assert_eq!(
        check("OldReadyTarget", "NewReadyTarget", Some(json!({"results": {"Child": ["ok"]}}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": start("Old"), "later": start("New")},
                    {"batch": [{"event": "reply", "id": 2, "ok": true, "value": {"2": null}}], "earlier": signal("1", "Old"), "later": signal("1", "New")},
                    {"batch": [{"event": "reply", "id": 4, "ok": true, "value": {"4": null}}], "earlier": [], "later": []},
                    {"batch": [{"event": "reply", "id": 5, "ok": true, "value": {"5": null}}], "earlier": signal("3", "Old"), "later": signal("3", "New")},
                    {"batch": [{"event": "reply", "id": 6, "ok": true, "value": {"6": null}}], "earlier": signal("1", "Old"), "later": signal("3", "New")}
                ],
                "message": "The new version sends other commands in the workflow task 5."
            })
        )
    );
}

#[test]
fn recorded_side_effect_type() {
    assert_eq!(
        check("OldSide", "ChangedSideType", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "SideEffect", "at": ["workflows/Compatible/OldSide.php:16"]}, {"command": "ExecuteActivity a", "at": ["workflows/Compatible/OldSide.php:18"]}], "later": [{"command": "SideEffect", "at": ["workflows/Compatible/ChangedSideType.php:16"]}, {"command": "ExecuteActivity c", "at": ["workflows/Compatible/ChangedSideType.php:18", "workflows/Compatible/ChangedSideType.php:22"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn positive_timer_duration() {
    assert_eq!(check("PositiveTimer", "LongTimer", Some(json!({"arguments": [false]}))), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn timer_order_of_changed_durations() {
    let reply = |id: u64, value: Value| json!([{"event": "reply", "id": id, "ok": true, "value": value}]);
    let timers = |version: &str| {
        let file = format!("workflows/Compatible/{version}.php");
        let timer = json!({"command": "NewTimer", "at": [format!("{file}:19"), format!("{file}:23")]});
        json!([timer, timer])
    };
    assert_eq!(
        check("LongTimerFirst", "ShortTimerFirst", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start"}], "earlier": timers("LongTimerFirst"), "later": timers("ShortTimerFirst")},
                    {"batch": reply(1, json!([[]])), "earlier": [], "later": []},
                    {"batch": reply(2, json!({"2": []})), "earlier": [{"command": "ExecuteActivity a", "at": ["workflows/Compatible/LongTimerFirst.php:29"]}], "later": [{"command": "ExecuteActivity c", "at": ["workflows/Compatible/ShortTimerFirst.php:29"]}]}
                ],
                "message": "The new version sends other commands in the workflow task 3."
            })
        )
    );
}

#[test]
fn zero_timer() {
    assert_eq!(
        check("PositiveTimer", "ZeroTimer", Some(json!({"arguments": [false]}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "NewTimer", "at": ["workflows/Compatible/PositiveTimer.php:17", "workflows/Compatible/PositiveTimer.php:19"]}], "later": [{"command": "ExecuteActivity a", "at": ["workflows/Compatible/ZeroTimer.php:21"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn zero_timeout() {
    assert_eq!(
        check("PositiveTimer", "ZeroTimer", Some(json!({"arguments": [true]}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "NewTimer", "at": ["workflows/Compatible/PositiveTimer.php:17", "workflows/Compatible/PositiveTimer.php:19"]}], "later": [{"command": "ExecuteActivity a", "at": ["workflows/Compatible/ZeroTimer.php:21"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn exit_code_for_missing_snapshot_class() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("snapshot").arg(project()).args(["App\\Missing", "target/missing.json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}

fn activity_id_mismatch(earlier: Value, later: Value) -> (i32, Value) {
    (
        1,
        json!({
            "compatible": false,
            "tasks": [{"batch": [{"event": "start"}], "earlier": [earlier], "later": [later]}],
            "message": "The new version sends other commands in the workflow task 1."
        }),
    )
}

#[test]
fn changed_activity_id() {
    assert_eq!(
        check("East", "West", None),
        activity_id_mismatch(
            json!({"command": "ExecuteActivity alpha id east", "at": ["workflows/Compatible/East.php:18"]}),
            json!({"command": "ExecuteActivity alpha id west", "at": ["workflows/Compatible/West.php:18"]})
        )
    );
}

#[test]
fn added_activity_id() {
    assert_eq!(
        check("Single", "East", None),
        activity_id_mismatch(
            json!({"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Single.php:18"]}),
            json!({"command": "ExecuteActivity alpha id east", "at": ["workflows/Compatible/East.php:18"]})
        )
    );
}

#[test]
fn removed_activity_id() {
    assert_eq!(
        check("East", "Single", None),
        activity_id_mismatch(
            json!({"command": "ExecuteActivity alpha id east", "at": ["workflows/Compatible/East.php:18"]}),
            json!({"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Single.php:18"]})
        )
    );
}

#[test]
fn variable_activity_id() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("compatible")
        .arg(project())
        .args(["App\\Compatible\\Dynamic", "App\\Compatible\\Single", "target/compatible/variable_activity_id"])
        .output()
        .unwrap();
    assert_eq!(
        (output.status.code(), output.stdout, String::from_utf8(output.stderr).unwrap()),
        (
            Some(2),
            vec![],
            "Cannot convert App\\Compatible\\Dynamic. The activity ID is not constant in Dynamic.php:18. The tool cannot check this construct yet.\n"
                .to_string()
        )
    );
}

#[test]
fn stub_activity_id() {
    assert_eq!(
        check("Single", "WestStub", None),
        activity_id_mismatch(
            json!({"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Single.php:18"]}),
            json!({"command": "ExecuteActivity alpha id west", "at": ["workflows/Compatible/WestStub.php:20"]})
        )
    );
}

#[test]
fn added_zero_timer() {
    assert_eq!(check("NoTimer", "ZeroTimer", Some(json!({"arguments": [false]}))), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn removed_zero_timer() {
    assert_eq!(check("ZeroTimer", "NoTimer", Some(json!({"arguments": [false]}))), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn added_zero_timeout() {
    assert_eq!(check("NoTimer", "ZeroTimer", Some(json!({"arguments": [true]}))), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn zero_to_positive_timer() {
    assert_eq!(
        check("ZeroTimer", "PositiveTimer", Some(json!({"arguments": [false]}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity a", "at": ["workflows/Compatible/ZeroTimer.php:21"]}], "later": [{"command": "NewTimer", "at": ["workflows/Compatible/PositiveTimer.php:17", "workflows/Compatible/PositiveTimer.php:19"]}]}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn caught_negative_timer() {
    assert_eq!(check("NoTimer", "CaughtNegative", Some(json!({"arguments": [false]}))), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn variable_zero_timer() {
    assert_eq!(check("VariableTimer", "NoTimer", Some(json!({"arguments": [0]}))), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn uncaught_negative_timer() {
    assert_eq!(
        check("NoTimer", "VariableTimer", Some(json!({"arguments": [-1]}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start"}], "earlier": [{"command": "ExecuteActivity a", "at": ["workflows/Compatible/NoTimer.php:16"]}], "later": []}],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn moved_zero_timer() {
    assert_eq!(check("ZeroTimer", "TimerAfterActivity", Some(json!({"arguments": [false]}))), (0, json!({"compatible": true, "states": 3})));
}

fn child_id_mismatch(earlier: Value, later: Value) -> (i32, Value) {
    (
        1,
        json!({
            "compatible": false,
            "tasks": [{"batch": [{"event": "start"}], "earlier": [earlier, {"command": "GetChildWorkflowExecution"}], "later": [later, {"command": "GetChildWorkflowExecution"}]}],
            "message": "The new version sends other commands in the workflow task 1."
        }),
    )
}

#[test]
fn changed_child_id() {
    assert_eq!(
        check("ShopEast", "ShopWest", None),
        child_id_mismatch(
            json!({"command": "ExecuteChildWorkflow Shop id east", "at": ["workflows/Compatible/ShopEast.php:15"]}),
            json!({"command": "ExecuteChildWorkflow Shop id west", "at": ["workflows/Compatible/ShopWest.php:15"]})
        )
    );
}

#[test]
fn added_child_id() {
    assert_eq!(
        check("ShopGenerated", "ShopEast", None),
        child_id_mismatch(
            json!({"command": "ExecuteChildWorkflow Shop", "at": ["workflows/Compatible/ShopGenerated.php:15"]}),
            json!({"command": "ExecuteChildWorkflow Shop id east", "at": ["workflows/Compatible/ShopEast.php:15"]})
        )
    );
}

#[test]
fn removed_child_id() {
    assert_eq!(
        check("ShopEast", "ShopGenerated", None),
        child_id_mismatch(
            json!({"command": "ExecuteChildWorkflow Shop id east", "at": ["workflows/Compatible/ShopEast.php:15"]}),
            json!({"command": "ExecuteChildWorkflow Shop", "at": ["workflows/Compatible/ShopGenerated.php:15"]})
        )
    );
}

#[test]
fn variable_child_id() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("compatible")
        .arg(project())
        .args(["App\\Compatible\\ShopDynamic", "App\\Compatible\\ShopEast", "target/compatible/variable_child_id"])
        .output()
        .unwrap();
    assert_eq!(
        (output.status.code(), output.stdout, String::from_utf8(output.stderr).unwrap()),
        (Some(2), vec![], "Cannot convert App\\Compatible\\ShopDynamic. The child workflow ID is not constant in ShopDynamic.php:15. The tool cannot check this construct yet.\n".to_string())
    );
}

fn end_difference(old: &str, new: &str) -> (i32, Value) {
    (
        1,
        json!({
            "compatible": false,
            "tasks": [{"batch": [{"event": "start"}], "earlier": [], "later": []}],
            "message": format!("The old run ends with status {old} and the new run ends with status {new} in workflow task 1. The difference is in the task that closes the old run. No run that is open differs. The Go replayer rejects the closed history.")
        }),
    )
}

fn ship_after_the_end(new: &str) {
    let ship = json!({ "command": "ExecuteActivity ship", "at": ["workflows/Compatible/ShipsOnNote.php:27"] });
    let answer = json!({
        "compatible": false,
        "tasks": [
            { "batch": [{ "event": "start" }], "earlier": [], "later": [] },
            { "batch": [{ "event": "signal", "message": { "note": [] } }], "earlier": [ship], "later": [] }
        ],
        "message": "The new version sends other commands in the workflow task 2."
    });
    assert_eq!(check("ShipsOnNote", new, Some(json!({ "signals": { "note": [[]] } }))), (1, answer));
}

#[test]
fn command_after_the_new_run_completed() {
    ship_after_the_end("EndsBeforeNote");
}

#[test]
fn command_after_the_new_run_failed() {
    ship_after_the_end("FailsBeforeNote");
}

#[test]
fn command_after_the_new_run_continued_as_new() {
    ship_after_the_end("ContinuesBeforeNote");
}

#[test]
fn command_of_a_choice_after_the_new_run_completed() {
    let message = "The new version sends other commands in the workflow task 2. The run takes a branch on data that the model does not know: Workflow::now()->getTimestamp() > 5 is true in workflows/Compatible/MayShipOnNote.php:27. Give the option \"arguments\", \"results\", \"signals\" or \"updates\" that sets this data.";

    assert_eq!(
        check("MayShipOnNote", "MayEndBeforeNote", Some(json!({ "signals": { "note": [[]] } }))),
        (3, json!({ "verdict": "undetermined", "message": message }))
    );
}

#[test]
fn new_run_that_ends_before_an_old_run_without_commands() {
    assert_eq!(check("WaitsForNote", "EndsWithoutNote", Some(json!({ "signals": { "note": [[]] } }))), (0, json!({ "compatible": true, "states": 3 })));
}

#[test]
fn repair_after_a_php_error() {
    assert_eq!(check("StopsAfterAlpha", "RepairedAfterAlpha", None), (0, json!({ "compatible": true, "states": 3 })));
}

#[test]
fn repair_after_a_php_error_in_the_first_task() {
    assert_eq!(check("StopsAtOnce", "Sequential", None), (0, json!({ "compatible": true, "states": 2 })));
}

#[test]
fn repair_of_a_signal_handler_with_a_php_error() {
    assert_eq!(check("StopsOnNote", "ShipsOnNote", Some(json!({ "signals": { "note": [[]] } }))), (0, json!({ "compatible": true, "states": 3 })));
}

#[test]
fn repair_of_an_update_handler_with_a_php_error() {
    assert_eq!(check("StopsOnChange", "RepairedOnChange", Some(json!({ "updates": { "change": [[]] } }))), (0, json!({ "compatible": true, "states": 3 })));
}

#[test]
fn repair_after_a_php_error_in_a_snapshot() {
    let directory = snapshot("StopsAfterAlpha", None);

    assert_eq!(from_snapshot(&directory, "RepairedAfterAlpha"), (0, json!({ "compatible": true, "states": 3 }), String::new()));
}

#[test]
fn repair_after_a_possible_php_error() {
    assert_eq!(check("MayStopAfterAlpha", "RepairedAfterAlpha", None), (0, json!({ "compatible": true, "states": 5 })));
}

#[test]
fn other_command_before_the_task_with_the_php_error() {
    let (status, answer) = check("StopsAfterAlpha", "Reordered", None);

    assert_eq!(status, 1);
    assert_eq!(answer["message"], "The new version sends other commands in the workflow task 1.");
}

#[test]
fn new_php_error() {
    assert_eq!(
        check("RepairedAfterAlpha", "StopsAfterAlpha", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {
                        "batch": [{ "event": "start" }],
                        "earlier": [{ "command": "ExecuteActivity alpha", "at": ["workflows/Compatible/RepairedAfterAlpha.php:20"] }],
                        "later": [{ "command": "ExecuteActivity alpha", "at": ["workflows/Compatible/StopsAfterAlpha.php:20"] }]
                    },
                    {
                        "batch": [{ "event": "reply", "id": 1, "ok": true, "value": [1] }],
                        "earlier": [{ "command": "ExecuteActivity gamma", "at": ["workflows/Compatible/RepairedAfterAlpha.php:21"] }],
                        "later": [{ "command": "ExecuteActivity beta", "at": ["workflows/Compatible/StopsAfterAlpha.php:21"] }, { "command": "Panic" }]
                    }
                ],
                "message": "The new version stops with the PHP error DivisionByZeroError in the workflow task 2: Division by zero."
            })
        )
    );
}

#[test]
fn new_possible_php_error() {
    let (status, answer) = check("RepairedAfterAlpha", "MayStopAfterAlpha", None);

    assert_eq!(status, 3);
    assert_eq!(
        answer["message"],
        "The new version stops with the PHP error DivisionByZeroError in the workflow task 2: Division by zero. The run takes a branch on data that the model does not know: Workflow::now()->getTimestamp() > 5 is true in workflows/Compatible/MayStopAfterAlpha.php:21. Give the option \"arguments\", \"results\", \"signals\" or \"updates\" that sets this data."
    );
}

#[test]
fn completed_to_continued() {
    assert_eq!(check("EndResult", "EndContinue", None), end_difference("completed", "continued"));
}

#[test]
fn continued_to_completed() {
    assert_eq!(check("EndContinue", "EndResult", None), end_difference("continued", "completed"));
}

#[test]
fn completed_to_failed() {
    assert_eq!(check("EndResult", "EndFailure", None), end_difference("completed", "failed"));
}

#[test]
fn failed_to_completed() {
    assert_eq!(check("EndFailure", "EndResult", None), (0, json!({"compatible": true, "states": 2})));
}

#[test]
fn continuation_arguments() {
    assert_eq!(check("EndContinue", "EndOtherContinue", None), (0, json!({"compatible": true, "states": 2})));
}

#[test]
fn completion_result() {
    assert_eq!(check("EndResult", "EndOtherResult", None), (0, json!({"compatible": true, "states": 2})));
}

#[test]
fn mixed_close() {
    assert_eq!(
        check("OldMixedClose", "NewMixedClose", Some(json!({"arguments": {"close": [true], "open": [false]}}))),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [
                    {"batch": [{"event": "start", "arguments": "open"}], "earlier": [{"command": "ExecuteActivity load", "at": ["workflows/Compatible/OldMixedClose.php:21"]}], "later": [{"command": "ExecuteActivity load", "at": ["workflows/Compatible/NewMixedClose.php:22"]}]},
                    {"batch": [{"id": 1, "event": "reply", "ok": true, "value": [1]}], "earlier": [{"command": "NewTimer", "at": ["workflows/Compatible/OldMixedClose.php:22"]}], "later": [{"command": "ExecuteActivity post", "at": ["workflows/Compatible/NewMixedClose.php:19", "workflows/Compatible/NewMixedClose.php:23"]}]}
                ],
                "message": "The new version sends other commands in the workflow task 2."
            })
        )
    );
}

#[test]
fn open_search_reaches_bound() {
    let world = json!({"arguments": {"close": [true], "open": [false]}, "maxOperations": 0});
    assert_eq!(
        check("OldMixedClose", "NewMixedClose", Some(world)),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start", "arguments": "close"}], "earlier": [], "later": [{"command": "ExecuteActivity post", "at": ["workflows/Compatible/NewMixedClose.php:19", "workflows/Compatible/NewMixedClose.php:23"]}]}],
                "message": "The new version sends other commands in the workflow task 1. The difference is in the task that closes the old run. The search did not finish for open runs. The Go replayer rejects the closed history."
            })
        )
    );
}

#[test]
fn open_search_stays_below_bound() {
    let world = json!({"arguments": {"close": [true]}, "maxOperations": 1});
    assert_eq!(
        check("OldMixedClose", "NewMixedClose", Some(world)),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{"batch": [{"event": "start", "arguments": "close"}], "earlier": [], "later": [{"command": "ExecuteActivity post", "at": ["workflows/Compatible/NewMixedClose.php:19", "workflows/Compatible/NewMixedClose.php:23"]}]}],
                "message": "The new version sends other commands in the workflow task 1. The difference is in the task that closes the old run. No run that is open differs. The Go replayer rejects the closed history."
            })
        )
    );
}

#[test]
fn bound_stops_a_run_before_a_difference() {
    assert_eq!(
        check("Sequential", "Single", Some(json!({"maxOperations": 0}))),
        (3, json!({"verdict": "undetermined", "message": "The bound maxOperations = 0 stopped a run. Give a larger maxOperations."}))
    );
}

#[test]
fn memory_stops_the_comparison() {
    assert_eq!(
        check("Single", "Single", Some(json!({"memory": 2}))),
        (
            3,
            json!({"verdict": "undetermined", "message": "The check stopped at the memory limit of 2 MB before the model checker started. Give a memory limit of at least 256 MB."})
        )
    );
}

fn time_limit() -> Value {
    json!({"verdict": "undetermined", "message": "The check stopped at the time limit of 0 seconds. Give the option maxOperations or a smaller world."})
}

#[test]
fn time_limit_stops_the_comparison() {
    assert_eq!(check("Single", "Argument", Some(json!({"seconds": 0}))), (3, time_limit()));
}

#[test]
fn time_limit_of_a_snapshot_stops_the_comparison() {
    let directory = snapshot("Single", Some(json!({"seconds": 0})));

    assert_eq!(from_snapshot(&directory, "Argument"), (3, time_limit(), String::new()));
}

#[test]
fn time_limit_keeps_the_whole_model_in_a_snapshot() {
    let module = |options: Value| {
        let file = snapshot("Branch", Some(options)).join("old.json");
        serde_json::from_slice::<Value>(&std::fs::read(file).unwrap()).unwrap()["module"].clone()
    };

    assert_eq!(module(json!({"signals": {"enable": [[]]}, "seconds": 0})), module(json!({"signals": {"enable": [[]]}})));
}

#[test]
fn results_of_an_activity_with_a_new_prefix() {
    let world = json!({"results": {"New.Hello.greet": [5]}});

    assert_eq!(check("OldBranchName", "NewBranchName", Some(world)), (0, json!({"compatible": true, "states": 4})));
}

#[test]
fn cancelled_start_consumes_child_number() {
    assert_eq!(
        check("OldParent", "NewParent", Some(json!({"results":{"Kid":["kid"]}}))),
        (
            1,
            json!({
                "compatible": false,
                "message": "The new version sends other commands in the workflow task 2.",
                "tasks": [
                    {"batch":[{"event":"start"}],"earlier":[{"command": "NewTimer", "at": ["workflows/Compatible/OldParent.php:27"]}],"later":[{"command": "NewTimer", "at": ["workflows/Compatible/NewParent.php:31"]}]},
                    {"batch":[{"event":"reply","id":1,"ok":true,"value":[[]]}],
                    "earlier":[{"command": "ExecuteChildWorkflow Kid generated id #1", "at": ["workflows/Compatible/OldParent.php:28"]},{"command": "GetChildWorkflowExecution"}],
                    "later":[{"command": "ExecuteChildWorkflow Kid generated id #2", "at": ["workflows/Compatible/NewParent.php:22", "workflows/Compatible/NewParent.php:32"]},{"command": "GetChildWorkflowExecution"}]}
                ]
            })
        )
    );
}

#[test]
fn added_search_attribute_update() {
    assert_eq!(
        check("Single", "Upserted", None),
        (
            1,
            json!({
                "compatible": false,
                "tasks": [{
                    "batch": [{"event": "start"}],
                    "earlier": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Single.php:18"]}],
                    "later": [
                        {"command": "UpsertWorkflowSearchAttributes", "at": ["workflows/Compatible/Upserted.php:18"]},
                        {"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Upserted.php:19"]}
                    ]
                }],
                "message": "The new version sends other commands in the workflow task 1."
            })
        )
    );
}

#[test]
fn search_attribute_update_with_another_value() {
    assert_eq!(check("Upserted", "UpsertedValue", None), (0, json!({"compatible": true, "states": 3})));
}

#[test]
fn snapshot_names_the_file_and_the_count_of_commands() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(std::thread::current().name().unwrap().replace("::", "/"));
    std::fs::create_dir_all(&directory).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .current_dir(&directory)
        .arg("snapshot")
        .arg(project())
        .arg("App\\Compatible\\Sequential")
        .arg("old.json")
        .output()
        .unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (Some(0), "The tool wrote the snapshot of App\\Compatible\\Sequential with 3 commands to old.json.\n".to_string())
    );
}

#[test]
fn new_version_that_asks_for_the_kind_of_a_failure() {
    let world = json!({"failures": {"alpha": [{}]}});

    assert_eq!(check("QuietFailure", "AskingFailure", Some(world)).1["compatible"], false);
}

#[test]
fn new_version_that_asks_for_the_kind_of_a_failure_in_a_snapshot() {
    let directory = snapshot("QuietFailure", Some(json!({"failures": {"alpha": [{}]}})));

    assert_eq!(from_snapshot(&directory, "AskingFailure").1["compatible"], false);
}
