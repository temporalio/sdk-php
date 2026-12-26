use crate::given::*;
use twa::model::Answer;
use twa::model::tree::{ErrorKind, Mode, Workflow};

#[test]
fn a_race_without_operations_can_fail() {
    let with_mode = |mode| {
        let caught = vec![catch(&[OWN], start(4, 0))];
        let body = guarded(2, wait(3, mode, &[]), caught, vec![]);
        colours(&workflow(&["print"], body))[0]
    };
    assert_eq!(with_mode(ANY), "possible");
    assert_eq!(with_mode(Mode::First), "none");
}

#[test]
fn the_end_of_a_race_without_operations_is_not_certain() {
    let with_mode = |mode| {
        let body = block([start(2, 0), wait(3, mode, &[])]);
        colours(&workflow(&["print"], body))[0]
    };
    assert_eq!(with_mode(Mode::All), "certain");
    assert_eq!(with_mode(ANY), "possible");
    assert_eq!(with_mode(Mode::First), "possible");
}

#[test]
fn the_cancel_of_a_race_is_not_the_cancel_of_an_operation() {
    let with_catch = |kinds: &[ErrorKind]| {
        let caught = vec![catch(kinds, fork(5, 0, true, start(6, 1)))];
        let race = block([start(3, 0), wait(4, ANY, &[0])]);
        let body = guarded(2, race, caught, vec![]);
        answers(&workflow(&["timer", "print"], body)).lost_operation
    };
    let expected = path(&[
        (3, "starts timer"),
        (4, "the workflow is cancelled"),
        (6, "starts print"),
        (5, "the workflow completes"),
        (6, "nobody waits for print"),
    ]);
    assert_eq!(with_catch(&[ErrorKind::Cancel]), Answer::None);
    assert_eq!(with_catch(&[OWN]), Answer::Certain(expected));
}

#[test]
fn a_cancelled_race_fails_the_workflow() {
    let with_mode = |mode| {
        let waits = endless(2, block([start(2, 0), wait(3, mode, &[0])]));
        let workflow = Workflow {
            handlers: vec![update(10, "change", call(11, 1))],
            ..workflow(&["timer", "save"], waits)
        };
        answers(&workflow).running_handler
    };
    let expected = path(&[
        (2, "starts timer"),
        (10, "the update change comes"),
        (11, "starts save"),
        (3, "the workflow is cancelled"),
        (3, "the workflow fails with this error"),
        (11, "the update handler change still runs"),
    ]);
    assert_eq!(with_mode(Mode::All), Answer::None);
    assert_eq!(with_mode(ANY), Answer::Certain(expected));
}
