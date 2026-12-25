use crate::checker::{Model as Files, Size};
use std::path::Path;
use twa_model::model::{Limits, Model};
use twa_model::workflow::Workflow;
use twa_php::index::Index;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/samples");

fn files(class: &str, limits: Limits) -> Files {
    let index = Index::open(Path::new(PROJECT), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let workflow = Workflow::of(&index, &format!("Temporal\\Samples\\{class}")).unwrap_or_else(|missing| panic!("{missing}")).unwrap();
    let Limits { operations, batch, messages } = limits;
    let name = format!("{}-{operations}-{batch}-{messages}", class.replace('\\', "-"));

    Files::of(&name, &Model::of(&index, &workflow, limits).text)
}

#[test]
fn cancellation_scope() {
    let files = files("CancellationScope\\GreetingWorkflow", Limits { operations: 8, batch: 1, messages: 1 });

    assert_eq!(files.size(), Size { distinct: 15_161, generated: 46_669, depth: 8 });
    assert_eq!(files.verdict("BeforeTheBound"), "ok");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "invariant");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardStarts1"), "invariant");
}

#[test]
#[ignore = "477,505 states"]
fn nexus_cancellation() {
    let files = files("NexusCancellation\\Caller\\HelloCallerWorkflowImpl", Limits { operations: 8, batch: 1, messages: 1 });

    assert_eq!(files.size(), Size { distinct: 477_505, generated: 1_596_667, depth: 12 });
    assert_eq!(files.verdict("NoErrorIsAssumed"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "invariant");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
}

#[test]
fn message_handler() {
    let files = files("SafeMessageHandlers\\MessageHandlerWorkflow", Limits { operations: 2, batch: 1, messages: 1 });

    assert_eq!(files.size(), Size { distinct: 81, generated: 1240, depth: 5 });
    assert_eq!(files.verdict("BeforeTheBound"), "invariant");
    assert_eq!(files.verdict("NoErrorIsAssumed"), "invariant");
    assert_eq!(files.verdict("StandardCanFinish"), "invariant");
    assert_eq!(files.verdict("StandardFinishes"), "ok");
    assert_eq!(files.verdict("StandardNoOpenOperationAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardNoPhpError"), "ok");
    assert_eq!(files.verdict("StandardHandlersFinishAtTheEnd"), "ok");
    assert_eq!(files.verdict("StandardStarts1"), "ok");
    assert_eq!(files.verdict("StandardStarts2"), "invariant");
    assert_eq!(files.verdict("StandardStarts3"), "ok");
}
