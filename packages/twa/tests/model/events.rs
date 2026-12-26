use crate::given::*;
use twa::model::tree::{Action, ErrorKind, Handler, ScopeId, Workflow};
use twa::model::{Answer, Checker};

const GREEN: [&str; 3] = ["none", "none", "none"];
const CANCEL: [ErrorKind; 1] = [ErrorKind::Cancel];

#[test]
fn two_handlers_of_one_kind_run_at_the_same_time() {
    let with_messages = |messages| {
        let stop = signal(10, "stop", call(11, 0));
        Workflow {
            handlers: vec![Handler { messages, ..stop }],
            ..workflow(&["save"], endless(2, until(3, &["isReady"])))
        }
    };
    let expected = path(&[
        (10, "the signal stop comes"),
        (11, "starts save"),
        (10, "the signal stop comes"),
        (11, "starts save"),
        (11, "save fails"),
        (10, "the error of the signal handler stop ends the workflow"),
        (11, "the signal handler stop still runs"),
    ]);
    assert_eq!(colours(&with_messages(1)), GREEN);
    let found = answers(&with_messages(2)).running_handler;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn an_error_in_an_update_does_not_end_the_workflow() {
    let throws = || block([call(11, 0), node(12, THROW)]);
    let workflow = Workflow {
        handlers: vec![
            update(10, "change", throws()),
            update(20, "rename", call(21, 1)),
        ],
        ..workflow(&["save", "name"], endless(2, until(3, &["isReady"])))
    };
    assert_eq!(colours(&workflow), GREEN);
}

#[test]
fn an_open_timer_at_the_end_is_not_lost() {
    let body = block([start(2, 0), call(3, 1)]);
    assert_eq!(colours(&workflow(&["timer", "print"], body)), GREEN);
}

#[test]
fn an_operation_that_lost_a_race_is_not_lost() {
    let race = || block([start(2, 0), start(3, 1), wait(4, ANY, &[0, 1])]);
    let operations = ["print", "timer", "bind"];
    assert_eq!(colours(&workflow(&operations, race())), GREEN);
    let again = block([race(), start(5, 0)]);
    let expected = path(&[
        (2, "starts print"),
        (3, "starts timer"),
        (2, "print completes"),
        (5, "starts print"),
        (5, "the workflow completes"),
        (5, "nobody waits for print"),
    ]);
    let found = answers(&workflow(&operations, again)).lost_operation;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn the_code_cancels_a_scope_with_a_cleanup() {
    let with_scope = |is_detached| {
        let caught = vec![catch(&CANCEL, call(5, 1))];
        let body = block([
            fork(2, 0, is_detached, guarded(3, call(4, 0), caught, vec![])),
            node(6, Action::CancelScope(ScopeId(0))),
            call(7, 2),
        ]);
        answers(&workflow(&["print", "erase", "bind"], body)).cancelled_cleanup
    };
    let expected = path(&[
        (4, "starts print"),
        (6, "the code cancels the scope"),
        (7, "starts bind"),
        (5, "cannot start erase: the scope is cancelled"),
    ]);
    assert_eq!(with_scope(false), Answer::Certain(expected));
    assert_eq!(with_scope(true), Answer::None);
}

#[test]
fn a_cleanup_after_the_cancel_of_a_different_scope_runs() {
    let caught = vec![catch(&CANCEL, call(6, 1))];
    let wait = guarded(5, wait_for_scope(5, 0), caught, vec![]);
    let body = block([
        fork(2, 0, false, call(3, 0)),
        node(4, Action::CancelScope(ScopeId(0))),
        wait,
    ]);
    assert_eq!(colours(&workflow(&["print", "erase"], body)), GREEN);
}

#[test]
fn a_new_run_loses_the_open_activity() {
    let body = block([start(2, 0), node(3, Action::ContinueAsNew)]);
    let expected = path(&[
        (2, "starts print"),
        (3, "the workflow continues as new"),
        (2, "nobody waits for print"),
    ]);
    let found = answers(&workflow(&["print"], body)).lost_operation;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn an_unknown_wait_makes_a_lost_operation_uncertain() {
    let with_wait = |last| {
        let is_ready = write(3, &["isReady"]);
        let body = block([start(2, 0), is_ready, until(3, &["isReady"]), last]);
        colours(&workflow(&["print"], body))[0]
    };
    assert_eq!(with_wait(vec![]), "certain");
    assert_eq!(with_wait(node(4, Action::WaitForUnknown)), "possible");
}

#[test]
fn a_search_that_is_too_large_has_no_answer() {
    let body = block([start(2, 0), wait_for_scope(3, 0), call(4, 1), call(5, 1)]);
    let workflow = Workflow {
        handlers: vec![update(10, "change", call(11, 2))],
        ..workflow(&["print", "bind", "save"], body)
    };
    let with_limit = |largest| {
        let checker = Checker {
            program: env!("CARGO_BIN_EXE_twa").into(),
            largest,
        };
        checker.answers(&workflow).unwrap()
    };
    let small = with_limit(3);
    assert_eq!(small.lost_operation, Answer::TooLarge);
    assert_eq!(small.running_handler, Answer::TooLarge);
    assert_eq!(small.cancelled_cleanup, Answer::TooLarge);
    assert_eq!(with_limit(1000).cancelled_cleanup, Answer::None);
}
