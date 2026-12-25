use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

pub struct ClientInWorkflow;

impl Rule for ClientInWorkflow {
    fn definition(&self) -> Definition {
        Definition {
            code: "client-in-workflow",
            reason: "client in a workflow",
            message: "A client calls the server through the network: each replay does it again, and it stops the worker while it waits. Use an activity, a child workflow or Workflow::newExternalWorkflowStub().",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.calls_of_clients().map(|(context, line, construct)| Found::in_code(*context, *line, construct.clone())).collect()
    }
}
