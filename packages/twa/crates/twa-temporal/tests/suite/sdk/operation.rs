use super::operation;
use twa_temporal::sdk::{Kind, Operation};

fn named(kind: Kind, name: &str) -> Operation {
    Operation { kind, names: vec![name.into()] }
}

#[test]
fn activity() {
    assert_eq!(operation("operation-activity", "yield Workflow::executeActivity('greet');"), named(Kind::Activity, "greet"));
}

#[test]
fn local_activity_of_a_stub() {
    let body = "yield Workflow::newActivityStub(LocalGreeter::class, LocalActivityOptions::new())->greet('Ann');";

    assert_eq!(operation("operation-local", body), named(Kind::LocalActivity, "greet"));
}

#[test]
fn child_workflow() {
    assert_eq!(operation("operation-child", "yield Workflow::executeChildWorkflow('Ceremony');"), named(Kind::ChildWorkflow, "Ceremony"));
}

#[test]
fn nexus_operation() {
    let options = "NexusOperationOptions::new()->withEndpoint('desk')->withService('words')";
    let body = format!("yield Workflow::executeNexusOperation('to-latin', 'Ann', {options});");

    assert_eq!(operation("operation-nexus", &body), named(Kind::Nexus, "to-latin"));
}
