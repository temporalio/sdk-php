use crate::given::*;
use twa::model::Answer;
use twa::model::tree::{Action, ErrorKind, ScopeId};

const CANCEL: [ErrorKind; 1] = [ErrorKind::Cancel];

#[test]
fn a_cancelled_scope_runs_after_the_end_of_the_workflow() {
    let caught = vec![catch(&CANCEL, call(5, 1))];
    let body = block([
        fork(2, 0, false, guarded(3, call(4, 0), caught, vec![])),
        node(6, Action::CancelScope(ScopeId(0))),
    ]);
    let expected = path(&[
        (4, "starts print"),
        (6, "the code cancels the scope"),
        (6, "the workflow completes"),
        (5, "cannot start erase: the scope is cancelled"),
    ]);
    let found = answers(&workflow(&["print", "erase"], body));
    assert_eq!(found.lost_operation, Answer::None);
    assert_eq!(found.cancelled_cleanup, Answer::Certain(expected));
}
