use crate::given::*;
use twa::model::tree::{Block, Workflow};

fn answer(handler: Block) -> &'static str {
    let workflow = Workflow {
        handlers: vec![update(10, "accept", handler)],
        ..workflow(&["save", "tell"], call(2, 0))
    };
    colours(&workflow)[1]
}

#[test]
fn a_handler_whose_condition_can_be_true_at_once_is_not_certain() {
    let wait = || until(11, &["isReady"]);
    assert_eq!(answer(wait()), "possible");
    assert_eq!(answer(block([wait(), call(12, 1)])), "certain");
}

#[test]
fn a_scope_with_such_a_condition_is_not_certain_too() {
    let in_a_scope = |body| block([fork(11, 0, false, body), wait_for_scope(12, 0)]);
    let wait = || until(11, &["isReady"]);
    assert_eq!(answer(in_a_scope(wait())), "possible");
    assert_eq!(answer(in_a_scope(block([wait(), call(11, 1)]))), "certain");
}
