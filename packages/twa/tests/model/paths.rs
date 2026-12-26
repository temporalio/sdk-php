use crate::given::*;
use crate::projects::*;
use twa::model::Answer;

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
        (50, "the handler `accept` starts"),
        (12, "inspect fails"),
        (33, "throws"),
        (33, "fails"),
        (51, "the handler `accept` still runs"),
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
        (6, "completes"),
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
        (4, "completes"),
        (11, "nobody waits for clearLane"),
    ]);
    let found = answers(&lanes(false)).lost_operation;
    assert_eq!(found, Answer::Possible(expected));
}
