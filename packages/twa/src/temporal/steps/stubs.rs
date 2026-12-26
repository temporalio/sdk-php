use super::link::Stub;
use crate::php::Families;
use crate::temporal::attributes::{ACTIVITY, WORKFLOW, WORKFLOW_METHOD};

const OF_THE_SDK: &[(&str, Stub)] = &[
    (
        "Temporal\\Internal\\Workflow\\ActivityProxy \
         Temporal\\Internal\\Workflow\\ActivityStub Temporal\\Workflow\\ActivityStubInterface",
        Stub::Activity,
    ),
    (
        "Temporal\\Internal\\Workflow\\ChildWorkflowProxy \
         Temporal\\Internal\\Workflow\\ChildWorkflowStub \
         Temporal\\Workflow\\ChildWorkflowStubInterface",
        Stub::ChildWorkflow,
    ),
    (
        "Temporal\\Internal\\Workflow\\ExternalWorkflowProxy \
         Temporal\\Internal\\Workflow\\ExternalWorkflowStub \
         Temporal\\Workflow\\ExternalWorkflowStubInterface",
        Stub::ExternalWorkflow,
    ),
    (
        "Temporal\\Internal\\Workflow\\ContinueAsNewProxy",
        Stub::ContinueAsNew,
    ),
    (
        "Temporal\\Internal\\Workflow\\NexusServiceProxy \
         Temporal\\Internal\\Workflow\\NexusOperationStub \
         Temporal\\Workflow\\NexusServiceStubInterface",
        Stub::Nexus,
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallOfAStub {
    Activity,
    ChildWorkflow,
    StartOfAChild,
    ResultOfAChild,
    ExecutionOfAChild,
    Message,
    NexusOperation,
    StartOfNexus,
    ContinueAsNew,
    Nothing,
}

pub fn stub_of_type(class: &str, families: &Families) -> Option<Stub> {
    let mut classes = class.split('|');
    classes.find_map(|class| {
        let mut rows = OF_THE_SDK.iter();
        let row = rows.find(|(names, _)| names.split_whitespace().any(|name| name == class));
        let of_the_sdk = row.map(|(_, stub)| *stub);
        of_the_sdk.or_else(|| families.has(class, ACTIVITY).then_some(Stub::Activity))
    })
}

pub fn is_a_workflow(class: &str, families: &Families) -> bool {
    class.split('|').any(|class| families.has(class, WORKFLOW))
}

pub fn call_of(stub: Stub, class: &str, method: &str, families: &Families) -> CallOfAStub {
    if method.starts_with("getOptions") || method == "getChildWorkflowType" {
        return CallOfAStub::Nothing;
    }
    match (stub, method) {
        (Stub::Activity, _) => CallOfAStub::Activity,
        (Stub::ExternalWorkflow, "getExecution") => CallOfAStub::Nothing,
        (Stub::ExternalWorkflow, _) => CallOfAStub::Message,
        (Stub::ContinueAsNew, _) => CallOfAStub::ContinueAsNew,
        (Stub::Nexus, "start") => CallOfAStub::StartOfNexus,
        (Stub::Nexus, _) => CallOfAStub::NexusOperation,
        (Stub::ChildWorkflow, _) if is_a_workflow(class, families) => {
            let start = families.attribute_of(class, method, WORKFLOW_METHOD[0]);
            if start.is_some() {
                CallOfAStub::ChildWorkflow
            } else {
                CallOfAStub::Message
            }
        }
        (Stub::ChildWorkflow, "execute") => CallOfAStub::ChildWorkflow,
        (Stub::ChildWorkflow, "start") => CallOfAStub::StartOfAChild,
        (Stub::ChildWorkflow, "getExecution") => CallOfAStub::ExecutionOfAChild,
        (Stub::ChildWorkflow, "getResult") => CallOfAStub::ResultOfAChild,
        (Stub::ChildWorkflow, method) if families.is_ever(method, WORKFLOW_METHOD[0]) => {
            CallOfAStub::ChildWorkflow
        }
        (Stub::ChildWorkflow, _) => CallOfAStub::Message,
    }
}
