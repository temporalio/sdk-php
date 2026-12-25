use super::audit;
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const CHILD: &str = "TWA_TEST_OF_A_STALLED_CHECKER";
const STALLED: &str = "The check stopped at the wall time limit, because the model checker used almost no processor time. Stop other programs on this computer, then run the command again.";

fn audited(test: &str, stall: &str) -> Option<Value> {
    let directory = std::env::current_dir().unwrap().join("target/audit-stalled").join(test);
    if std::env::var_os(CHILD).is_some() {
        return Some(audit(Path::new("tests/php/audit/deep"), &directory.join("output"), 60, 1024).unwrap().0["classes"][0].take());
    }
    let _ = std::fs::remove_dir_all(&directory);
    let bin = directory.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let checker = bin.join("everystate");
    let first = directory.join("first");
    std::fs::write(&checker, format!("#!/bin/sh\nfirst() {{ mkdir '{}' 2>/dev/null; }}\n{stall}\nexec '{}' \"$@\"\n", first.display(), everystate.display()))
        .unwrap();
    std::fs::set_permissions(&checker, PermissionsExt::from_mode(0o755)).unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([&format!("audit::stalled::{test}"), "--exact", "--nocapture"])
        .env("PATH", format!("{}:{path}", bin.display()))
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));

    None
}

#[test]
fn slow_first_start_of_the_checker_does_not_change_the_world() {
    let Some(class) = audited("slow_first_start_of_the_checker_does_not_change_the_world", "if first; then exec sleep 60; fi") else { return };

    assert_eq!(class["batchSize"], 2);
    assert_eq!(class["maxOperations"], Value::Null);
    assert_eq!(class["outcomes"][1]["check"], "StandardFinishes");
    assert_eq!(class["outcomes"][1]["verdict"], "holds");
}

#[test]
fn slow_start_of_the_first_search_does_not_change_the_world() {
    let stall = "if [ \"$1\" = -json ] && first; then exec sleep 60; fi";
    let Some(class) = audited("slow_start_of_the_first_search_does_not_change_the_world", stall) else { return };

    assert_eq!(class["batchSize"], 2);
    assert_eq!(class["maxOperations"], Value::Null);
    assert_eq!(class["outcomes"][1]["check"], "StandardFinishes");
    assert_eq!(class["outcomes"][1]["verdict"], "holds");
}

#[test]
fn check_that_stalls_again_is_undetermined_in_the_same_world() {
    let stall = "if [ \"$5\" = StandardFinishes.cfg ] && grep -q 'BatchSize == 2' Deep.tla; then exec sleep 60; fi";
    let Some(class) = audited("check_that_stalls_again_is_undetermined_in_the_same_world", stall) else { return };

    assert_eq!(class["batchSize"], 2);
    assert_eq!(class["outcomes"][1]["check"], "StandardFinishes");
    assert_eq!(class["outcomes"][1]["verdict"], "undetermined");
    assert_eq!(class["outcomes"][1]["message"], STALLED);
}
