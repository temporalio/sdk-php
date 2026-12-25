use super::{Place, findings, found};

#[test]
fn data_that_the_code_reads_before_a_lock() {
    let workflow = "StaleLockWorkflow";
    let reason = "stale lock";
    let method = |name: &str| format!("App\\Lint\\StaleLockWorkflow::{name}");
    let stale = |construct: &str, place: [u32; 4], name: &str| Place { chain: vec![method(name)], ..found(workflow, construct, reason, place) };

    assert_eq!(
        findings(workflow),
        vec![
            stale("$removed before the lock", [41, 9, 810, 818], "change"),
            stale("$left before the lock", [53, 9, 1166, 1171], "take"),
            stale("condition before the lock", [63, 9, 1391, 1411], "end"),
        ]
    );
}

#[test]
fn data_that_the_locked_code_reads_again() {
    assert_eq!(findings("FreshLockWorkflow"), vec![]);
}

#[test]
fn object_that_the_locked_code_asks_again() {
    assert_eq!(findings("BasketWorkflow"), vec![]);
}

#[test]
fn value_that_no_message_changes_before_a_lock() {
    assert_eq!(findings("TicketWorkflow"), vec![]);
}

#[test]
fn condition_before_and_after_a_lock() {
    assert_eq!(findings("DeskWorkflow"), vec![]);
}
