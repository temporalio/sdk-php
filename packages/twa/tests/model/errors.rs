use crate::given::*;
use twa::model::tree::{Action, Block, Workflow};

fn with_two_errors(body: Block) -> Workflow {
    let mut workflow = workflow(&["print", "bind", "pack"], body);
    workflow.operations[1].error = SECOND;
    workflow
}

#[test]
fn a_catch_takes_only_the_errors_of_its_class() {
    let with_catch = |kind| {
        let caught = block([start(4, 2), node(4, Action::Return)]);
        let body = guarded(2, call(3, 1), vec![catch(&[kind], caught)], vec![]);
        colours(&with_two_errors(body))[0]
    };
    assert_eq!(with_catch(FAILURE), "none");
    assert_eq!(with_catch(OWN), "certain");
}

#[test]
fn an_error_of_all_operations_has_its_own_class() {
    let with_catch = |kind| {
        let race = block([start(3, 0), start(3, 1), wait(3, ANY, &[0, 1])]);
        let caught = block([start(4, 2), node(4, Action::Return)]);
        let body = guarded(2, race, vec![catch(&[kind], caught)], vec![]);
        colours(&with_two_errors(body))[0]
    };
    assert_eq!(with_catch(FAILURE), "none");
    assert_eq!(with_catch(OWN), "certain");
}
