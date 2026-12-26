use crate::given::*;
use crate::projects::*;
use twa::model::Answer;
use twa::model::tree::Action;

#[test]
fn a_client_cancels_before_the_cleanup() {
    let expected = path(&[
        (5, "starts copyPage"),
        (5, "the workflow is cancelled"),
        (6, "cannot start markBroken: the scope is cancelled"),
    ]);
    let found = answers(&copy_pages(false)).cancelled_cleanup;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn an_activity_fails_while_a_handler_runs() {
    let expected = path(&[
        (12, "starts inspect"),
        (50, "the update accept comes"),
        (12, "inspect fails"),
        (33, "the code throws an error"),
        (33, "the workflow fails with this error"),
        (51, "the update handler accept still runs"),
    ]);
    let found = answers(&review(false)).running_handler;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn nobody_waits_for_five_activities() {
    let expected = path(&[
        (2, "starts greet"),
        (3, "starts scan"),
        (4, "starts draft"),
        (5, "starts seal"),
        (6, "starts badge"),
        (6, "the workflow completes"),
        (2, "nobody waits for greet"),
        (3, "nobody waits for scan"),
        (4, "nobody waits for draft"),
        (5, "nobody waits for seal"),
        (6, "nobody waits for badge"),
    ]);
    let found = answers(&scan(false)).lost_operation;
    assert_eq!(found, Answer::Certain(expected));
}

#[test]
fn a_wait_for_the_wrong_list_loses_a_lane() {
    let expected = path(&[
        (5, "starts timer"),
        (5, "timer fires"),
        (6, "starts plan"),
        (6, "plan completes"),
        (11, "starts clearLane"),
        (4, "the workflow completes"),
        (11, "nobody waits for clearLane"),
    ]);
    let found = answers(&lanes(false)).lost_operation;
    assert_eq!(found, Answer::Possible(expected));
}

#[test]
fn the_steps_of_a_scope_come_before_the_end_of_the_workflow() {
    let body = block([fork(2, 0, true, start(3, 0)), node(4, Action::Return)]);
    let expected = path(&[
        (3, "starts print"),
        (4, "the workflow completes"),
        (3, "nobody waits for print"),
    ]);
    let found = answers(&workflow(&["print"], body)).lost_operation;
    assert_eq!(found, Answer::Certain(expected));
}
