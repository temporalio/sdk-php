use super::link::Stub;
use crate::graph::Reason;
use crate::model::tree::ScopeKind;

const WORKFLOW: &str = "Temporal\\Workflow";
const PROMISE: &str = "Temporal\\Promise";
const SAGA: &str = "Temporal\\Workflow\\Saga";
const MUTEX: &str = "Temporal\\Workflow\\Mutex";
const NEXUS_HANDLE: &str = "Temporal\\Workflow\\NexusOperationHandle";
const PART_OF_ALL: Reason = "Promise::some waits for a part of its promises";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    Timer,
    Await,
    AwaitWithTimeout,
    Async(ScopeKind),
    RunLocked,
    All,
    Any,
    Race,
    ExecuteActivity,
    ExecuteChildWorkflow,
    ExecuteNexusOperation,
    NewStub(Stub),
    ContinueAsNew,
    HandlersFinished,
    Register,
    NewSaga,
    NewMutex,
    NotKnown(Reason),
}

const OF_THE_WORKFLOW: &[(&str, Meaning)] = &[
    ("timer", Meaning::Timer),
    ("await", Meaning::Await),
    ("awaitWithTimeout", Meaning::AwaitWithTimeout),
    ("async", Meaning::Async(ScopeKind::Attached)),
    ("asyncDetached", Meaning::Async(ScopeKind::Detached)),
    ("runLocked", Meaning::RunLocked),
    ("executeActivity", Meaning::ExecuteActivity),
    ("executeChildWorkflow", Meaning::ExecuteChildWorkflow),
    ("executeNexusOperation", Meaning::ExecuteNexusOperation),
    (
        "newActivityStub newUntypedActivityStub",
        Meaning::NewStub(Stub::Activity),
    ),
    (
        "newChildWorkflowStub newUntypedChildWorkflowStub",
        Meaning::NewStub(Stub::ChildWorkflow),
    ),
    (
        "newExternalWorkflowStub newUntypedExternalWorkflowStub",
        Meaning::NewStub(Stub::ExternalWorkflow),
    ),
    (
        "newContinueAsNewStub",
        Meaning::NewStub(Stub::ContinueAsNew),
    ),
    (
        "newNexusServiceStub newUntypedNexusServiceStub",
        Meaning::NewStub(Stub::Nexus),
    ),
    ("continueAsNew", Meaning::ContinueAsNew),
    ("allHandlersFinished", Meaning::HandlersFinished),
    (
        "registerSignal registerDynamicSignal registerUpdate registerDynamicUpdate",
        Meaning::Register,
    ),
];

const OF_PROMISES: &[(&str, Meaning)] = &[
    ("all map reduce", Meaning::All),
    ("any", Meaning::Any),
    ("race", Meaning::Race),
    ("some", Meaning::NotKnown(PART_OF_ALL)),
];

pub const NO_STEP: &str = "getCurrentContext now isReplaying getInfo getUpdateContext getInput \
     getLastCompletionResult registerQuery registerDynamicQuery getVersion sideEffect \
     getCurrentDetails setCurrentDetails getStackTrace upsertMemo upsertSearchAttributes \
     upsertTypedSearchAttributes uuid uuid4 uuid7 getLogger getInstance";

pub fn meaning(name: &str) -> Option<Meaning> {
    let (class, method) = name.split_once("::")?;
    let rows = match (class, method) {
        (WORKFLOW, _) => OF_THE_WORKFLOW,
        (PROMISE, _) => OF_PROMISES,
        (SAGA, "__construct") => return Some(Meaning::NewSaga),
        (MUTEX, "__construct") => return Some(Meaning::NewMutex),
        (NEXUS_HANDLE, "getResult") => return Some(Meaning::ExecuteNexusOperation),
        _ => return None,
    };
    let mut rows = rows.iter();
    let row = rows.find(|(names, _)| names.split_whitespace().any(|name| name == method));
    row.map(|(_, meaning)| *meaning)
}
