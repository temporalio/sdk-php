use crate::given::*;
use twa::model::Answer;
use twa::model::tree::{Action, ErrorKind, Workflow};

const CANCEL: [ErrorKind; 1] = [ErrorKind::Cancel];

#[test]
fn a_message_comes_together_with_the_start() {
    let with_body = |body| {
        let workflow = Workflow {
            handlers: vec![update(10, "change", call(11, 1))],
            ..workflow(&["timer", "save"], body)
        };
        answers(&workflow).running_handler
    };
    let handlers = || node(3, Action::WaitForHandlers);
    let expected = path(&[
        (2, "starts timer"),
        (10, "the update change comes"),
        (11, "starts save"),
        (3, "the workflow completes"),
        (11, "the update handler change still runs"),
    ]);
    assert_eq!(with_body(handlers()), Answer::None);
    let after_a_command = block([start(2, 0), handlers()]);
    assert_eq!(with_body(after_a_command), Answer::Certain(expected));
}

#[test]
fn a_result_comes_together_with_the_cancel() {
    let caught = vec![catch(&CANCEL, call(5, 2))];
    let body = block([call(2, 0), guarded(3, start(4, 1), caught, vec![])]);
    let expected = path(&[
        (2, "starts print"),
        (2, "the workflow is cancelled"),
        (2, "print completes"),
        (4, "cannot start timer: the scope is cancelled"),
        (5, "cannot start erase: the scope is cancelled"),
    ]);
    let operations = ["print", "timer", "erase"];
    let found = answers(&workflow(&operations, body)).cancelled_cleanup;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn a_cancel_comes_after_the_condition_is_true() {
    let caught = vec![catch(&CANCEL, call(5, 1))];
    let wait = until(2, &["isReady"]);
    let body = block([wait, guarded(3, start(4, 0), caught, vec![])]);
    let workflow = Workflow {
        handlers: vec![update(10, "change", vec![])],
        ..workflow(&["timer", "erase"], body)
    };
    assert_eq!(colours(&workflow), ["none", "none", "possible"]);
}

#[test]
fn a_scope_with_a_true_condition_runs_before_the_end() {
    let scope = |is_detached| {
        let body = block([until(3, &["isReady"]), start(4, 0)]);
        colours(&workflow(&["print"], fork(2, 0, is_detached, body)))
    };
    assert_eq!(scope(true), ["possible", "none", "none"]);
    assert_eq!(scope(false), ["possible", "none", "none"]);
}

#[test]
fn an_error_in_a_signal_comes_together_with_the_cancel() {
    let workflow = Workflow {
        handlers: vec![signal(10, "stop", node(11, THROW))],
        ..workflow(&["timer"], until_or_timer(2, &["isReady"], 0))
    };
    assert_eq!(colours(&workflow), ["none", "none", "none"]);
}
