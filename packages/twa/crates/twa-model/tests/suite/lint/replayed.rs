use super::lint;

#[test]
fn a_command_that_depends_on_the_replay_is_found() {
    let members = "#[WorkflowMethod] function run() {\nif (Workflow::isReplaying()) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("replay-command", members), ["3: replay Workflow::isReplaying()"]);
}

#[test]
fn a_result_that_depends_on_the_replay_is_found() {
    assert_eq!(lint("replay-result", "#[WorkflowMethod] function run() {\nreturn Workflow::isReplaying(); } }"), ["3: replay Workflow::isReplaying()"]);
}

#[test]
fn a_log_that_depends_on_the_replay_is_permitted() {
    let members = "#[WorkflowMethod] function run() { if (!Workflow::isReplaying()) { Workflow::getLogger()->info('first'); } return 1; } }";

    assert_eq!(lint("replay-log", members), [""; 0]);
}
