use super::{findings, found, found_in};

#[test]
fn replay_request() {
    let workflow = "ReplayRequest";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Workflow::isReplaying()", "replay", [17, 14, 273, 296]),
            found(workflow, "Temporal\\Workflow::timer()", "dropped promise", [18, 13, 312, 330])
        ]
    );
}

#[test]
fn replay_property() {
    let workflow = "ReplayProperty";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [19, 13, 302, 325])]);
}

#[test]
fn replay_return() {
    let workflow = "ReplayReturn";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 13, 271, 294])]);
}

#[test]
fn replay_local() {
    let workflow = "ReplayLocal";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 19, 316, 339])]);
}

#[test]
fn replay_helper() {
    let workflow = "ReplayHelper";
    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "Workflow::isReplaying()", "replay", [24, 16, 397, 420], &["App\\Lint\\ReplayHelper::replaying"]),
            found_in(workflow, "Temporal\\Workflow::executeActivity()", "dropped promise", [29, 9, 477, 514], &["App\\Lint\\ReplayHelper::send"])
        ]
    );
}

#[test]
fn replay_log() {
    let workflow = "ReplayLog";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn replay_sdk_log() {
    let workflow = "ReplaySdkLog";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn replay_error_log() {
    let workflow = "ReplayErrorLog";
    assert_eq!(findings(workflow), vec![found(workflow, "error_log()", "output", [18, 13, 313, 322])]);
}

#[test]
fn replay_ternary() {
    let workflow = "ReplayTernary";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 16, 275, 298])]);
}

#[test]
fn replay_match() {
    let workflow = "ReplayMatch";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 23, 280, 303])]);
}

#[test]
fn replay_and() {
    let workflow = "ReplayAnd";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 9, 264, 287])]);
}

#[test]
fn replay_or() {
    let workflow = "ReplayOr";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 9, 263, 286])]);
}

#[test]
fn replay_throw() {
    let workflow = "ReplayThrow";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 13, 270, 293])]);
}

#[test]
fn replay_stub() {
    let workflow = "ReplayStub";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Workflow::isReplaying()", "replay", [25, 13, 462, 485]),
            found(workflow, "Temporal\\Workflow::executeActivity()", "dropped promise", [26, 13, 501, 524])
        ]
    );
}

#[test]
fn replay_nexus_stub() {
    let workflow = "ReplayNexusStub";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Workflow::isReplaying()", "replay", [25, 13, 489, 512]),
            found(workflow, "Temporal\\Workflow\\NexusServiceStubInterface::execute()", "dropped promise", [26, 13, 528, 559]),
        ]
    );
}

#[test]
fn replay_nexus_operation() {
    let workflow = "ReplayNexusOperation";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Workflow::isReplaying()", "replay", [17, 13, 279, 302]),
            found(workflow, "Temporal\\Workflow::executeNexusOperation()", "dropped promise", [18, 13, 318, 357]),
        ]
    );
}

#[test]
fn replay_match_arm() {
    let workflow = "ReplayMatchArm";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [18, 13, 303, 326])]);
}

#[test]
fn replay_argument() {
    let workflow = "ReplayArgument";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 55, 315, 338])]);
}

#[test]
fn replay_argument_variable() {
    let workflow = "ReplayArgumentVariable";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 20, 288, 311])]);
}

#[test]
fn replay_argument_helper() {
    let workflow = "ReplayArgumentHelper";
    assert_eq!(
        findings(workflow),
        vec![found_in(workflow, "Workflow::isReplaying()", "replay", [22, 16, 387, 410], &["App\\Lint\\ReplayArgumentHelper::replays"])]
    );
}

#[test]
fn replay_stored_value() {
    let workflow = "ReplayStoredValue";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [19, 26, 325, 348])]);
}

#[test]
fn replay_result() {
    let workflow = "ReplayResult";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 16, 274, 297])]);
}

#[test]
fn replay_loop() {
    let workflow = "ReplayLoop";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 17, 273, 296])]);
}

#[test]
fn replay_switch() {
    let workflow = "ReplaySwitch";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 17, 275, 298])]);
}

#[test]
fn replay_callback() {
    let workflow = "ReplayCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "Workflow::isReplaying()", "replay", [17, 53, 313, 336])]);
}

#[test]
fn replay_log_context() {
    assert_eq!(findings("ReplayLogContext"), vec![]);
}
