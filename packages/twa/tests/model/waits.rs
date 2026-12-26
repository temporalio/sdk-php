use crate::given::*;
use twa::model::tree::{Handler, Mode, OperationKind, Workflow};

#[test]
fn a_failure_ends_a_race_at_once() {
    let caught = |mode| {
        let race = block([start(3, 0), start(3, 1), wait(3, mode, &[0, 1])]);
        let last = vec![catch(&[FAILURE], start(4, 2))];
        colours(&workflow(
            &["print", "timer", "bind"],
            guarded(2, race, last, vec![]),
        ))[0]
    };
    assert_eq!(caught(Mode::First), "certain");
    assert_eq!(caught(ANY), "none");
}

#[test]
fn a_message_can_fail_but_the_end_does_not_lose_it() {
    let with_message = |body| {
        let mut workflow = workflow(&["tell", "print"], body);
        workflow.operations[0].kind = OperationKind::Message;
        colours(&workflow)[0]
    };
    let caught = vec![catch(&[FAILURE], start(4, 1))];
    assert_eq!(with_message(start(2, 0)), "none");
    assert_eq!(
        with_message(guarded(2, call(3, 0), caught, vec![])),
        "certain"
    );
}

#[test]
fn an_abandoned_handler_can_run_at_the_end() {
    let with_handler = |is_abandoned| {
        let handler = signal(10, "stop", call(11, 0));
        let workflow = Workflow {
            handlers: vec![Handler {
                is_abandoned,
                ..handler
            }],
            ..workflow(&["save", "print"], call(2, 1))
        };
        colours(&workflow)
    };
    assert_eq!(with_handler(false), ["none", "certain", "none"]);
    assert_eq!(with_handler(true), ["none", "none", "none"]);
}
