use crate::checker::{Model as Files, Size};
use std::path::Path;
use twa_model::model::{Limits, Model};
use twa_model::workflow::Workflow;
use twa_php::index::Index;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/php");

fn files(class: &str) -> Files {
    let index = Index::open(Path::new(PROJECT), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let workflow = Workflow::of(&index, &format!("Example\\{class}")).unwrap_or_else(|missing| panic!("{missing}")).unwrap();
    let limits = Limits { operations: 8, batch: 2, messages: 1 };

    Files::of(&format!("project-{class}"), &Model::of(&index, &workflow, limits).text)
}

#[test]
fn sum() {
    let files = files("Sum");

    assert_eq!(files.size(), Size { distinct: 2, generated: 4, depth: 2 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
}

#[test]
fn one_activity() {
    let files = files("OneActivity");

    assert_eq!(files.size(), Size { distinct: 4, generated: 8, depth: 3 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardStarts1"), "invariant");
}

#[test]
fn caught_failure() {
    let files = files("CaughtFailure");

    assert_eq!(files.size(), Size { distinct: 6, generated: 12, depth: 4 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardStarts1"), "invariant");
    assert_eq!(files.verdict("StandardStarts2"), "invariant");
}

#[test]
fn each_name() {
    let files = files("EachName");

    assert_eq!(files.size(), Size { distinct: 5, generated: 10, depth: 3 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardStarts1"), "invariant");
}

#[test]
fn approval() {
    let files = files("Approval");

    assert_eq!(files.size(), Size { distinct: 4, generated: 8, depth: 3 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
}

#[test]
fn with_child() {
    let files = files("WithChild");

    assert_eq!(files.size(), Size { distinct: 5, generated: 12, depth: 3 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardStarts1"), "invariant");
}

#[test]
fn cancelled_scope() {
    let files = files("CancelledScope");

    assert_eq!(files.size(), Size { distinct: 2, generated: 4, depth: 2 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardStarts1"), "ok");
}

#[test]
fn a_task_with_too_many_questions_is_cut() {
    let files = files("ManyQuestions");

    assert_eq!(files.verdict("BeforeTheBound"), "invariant");
}

#[test]
fn a_task_with_a_loop_on_unknown_data_is_cut() {
    let files = files("LoopOnUnknownData");

    assert_eq!(files.verdict("BeforeTheBound"), "invariant");
}

#[test]
fn a_loop_without_an_end_gets_to_the_bound() {
    let files = files("Forever");

    assert_eq!(files.verdict("BeforeTheBound"), "invariant");
}

#[test]
fn a_remainder_of_zero_is_a_php_error() {
    let files = files("Remainder");

    assert_eq!(files.verdict("NoErrorIsAssumed"), "invariant");
    assert_eq!(files.verdict("StandardNoPhpError"), "invariant");
}

#[test]
fn a_parameter_takes_each_other_argument() {
    let files = files("OtherArguments");

    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
}

#[test]
fn a_registered_handler_gets_each_message() {
    let files = files("RegisteredApproval");

    assert_eq!(files.size(), Size { distinct: 6, generated: 12, depth: 3 });
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
}

#[test]
fn a_dynamic_handler_gets_the_compared_name_and_another_one() {
    let files = files("NamedApproval");

    assert_eq!(files.size(), Size { distinct: 6, generated: 12, depth: 3 });
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
}

#[test]
fn a_getter_gives_the_type_of_a_failure() {
    let files = files("KindOfFailure");

    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
}

#[test]
fn a_model_tells_if_a_step_can_warn() {
    let index = Index::open(Path::new(PROJECT), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let can_warn = |class| {
        let workflow = Workflow::of(&index, class).unwrap_or_else(|missing| panic!("{missing}")).unwrap();

        Model::of(&index, &workflow, Limits { operations: 8, batch: 2, messages: 1 }).can_warn
    };

    assert!(!can_warn("Example\\Forever"));
    assert!(can_warn("Example\\AbsentProperty"));
}

#[test]
fn a_filter_of_unknown_data_is_one_step() {
    let files = files("FilteredNames");

    assert_eq!(files.size(), Size { distinct: 4, generated: 8, depth: 3 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
}

#[test]
fn a_call_on_one_of_two_stubs_has_two_activities() {
    let files = files("EachStub");

    assert_eq!(files.size(), Size { distinct: 6, generated: 12, depth: 4 });
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardStarts1"), "invariant");
    assert_eq!(files.verdict("StandardStarts2"), "invariant");
}

#[test]
fn an_unknown_call_that_only_unknown_code_can_reach_is_not_in_the_list() {
    let index = Index::open(Path::new(PROJECT), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let workflow = Workflow::of(&index, "Example\\GivenClosure").unwrap_or_else(|missing| panic!("{missing}")).unwrap();
    let unknown = Model::of(&index, &workflow, Limits { operations: 8, batch: 2, messages: 1 }).unknown;

    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].reason, "the function Example\\absent_outer");
}

#[test]
fn a_class_with_two_declarations_is_missing_only_when_it_is_a_workflow() {
    let index = Index::open(Path::new(PROJECT), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let missing = |class| Workflow::of(&index, class).err().map(|missing| missing.to_string());

    assert_eq!(missing("Example\\PlainTwice"), None);
    assert_eq!(missing("Example\\AttributeTwice").unwrap(), "repeated: Example\\AttributeTwice in src/TwoDeclarations.php:19, src/TwoDeclarations.php:26");
    assert_eq!(missing("Example\\InterfaceTwice").unwrap(), "repeated: Example\\InterfaceTwice in src/TwoDeclarations.php:21, src/TwoDeclarations.php:28");
}

#[test]
fn a_workflow_names_both_places_of_a_class_that_it_uses() {
    let index = Index::open(Path::new(PROJECT), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let workflow = Workflow::of(&index, "Example\\UsesTwoDeclarations").unwrap_or_else(|missing| panic!("{missing}")).unwrap();
    let unknown = Model::of(&index, &workflow, Limits { operations: 8, batch: 2, messages: 1 }).unknown;

    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].line, 14);
    assert_eq!(unknown[0].reason, "the class repeated: Example\\PlainTwice in src/TwoDeclarations.php:16, src/TwoDeclarations.php:23");
}

#[test]
fn a_property_that_no_class_declares_is_null() {
    let files = files("AbsentProperty");

    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "invariant");
}

#[test]
fn a_property_that_no_class_declares_keeps_its_value() {
    let files = files("LateProperty");

    assert_eq!(files.size(), Size { distinct: 3, generated: 6, depth: 3 });
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
}

#[test]
fn a_property_of_an_unknown_object_is_unknown() {
    let files = files("UnknownObject");

    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
}
