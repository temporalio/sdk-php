use crate::temporal::infected::{Row, row};

const OF_THE_CLIENT: Row = row("*").except(
    "DeploymentClient GetActivityHandle GetNexusOperationHandle GetWorkflow \
     GetWorkflowUpdateHandle NewNexusClient NewWithStartWorkflowOperation OperatorService \
     ScheduleClient WorkerDeploymentClient WorkflowService",
);
const OF_A_HANDLE: Row = row("*").except("GetFirstExecutionRunID GetID GetRunID");

pub const ROWS: &[(&str, Row)] = &[
    (
        "go.temporal.io/sdk/client",
        row("Dial DialContext NewClient NewClientFromExisting* NewNamespaceClient"),
    ),
    ("go.temporal.io/sdk/client.Client", OF_THE_CLIENT),
    ("go.temporal.io/sdk/client.NamespaceClient", row("*")),
    ("go.temporal.io/sdk/internal.Client", OF_THE_CLIENT),
    ("go.temporal.io/sdk/internal.NamespaceClient", row("*")),
    (
        "go.temporal.io/sdk/internal.ClientActivityHandle",
        OF_A_HANDLE,
    ),
    ("go.temporal.io/sdk/internal.ClientNexusClient", row("*")),
    (
        "go.temporal.io/sdk/internal.ClientNexusOperationHandle",
        OF_A_HANDLE,
    ),
    ("go.temporal.io/sdk/internal.DeploymentClient", row("*")),
    (
        "go.temporal.io/sdk/internal.DeploymentListIterator",
        row("*"),
    ),
    ("go.temporal.io/sdk/internal.HistoryEventIterator", row("*")),
    (
        "go.temporal.io/sdk/internal.ScheduleClient",
        row("*").except("GetHandle"),
    ),
    ("go.temporal.io/sdk/internal.ScheduleHandle", OF_A_HANDLE),
    ("go.temporal.io/sdk/internal.ScheduleListIterator", row("*")),
    (
        "go.temporal.io/sdk/internal.WithStartWorkflowOperation",
        row("*"),
    ),
    (
        "go.temporal.io/sdk/internal.WorkerDeploymentClient",
        row("*").except("GetHandle"),
    ),
    (
        "go.temporal.io/sdk/internal.WorkerDeploymentHandle",
        row("*"),
    ),
    (
        "go.temporal.io/sdk/internal.WorkerDeploymentListIterator",
        row("*"),
    ),
    ("go.temporal.io/sdk/internal.WorkflowRun", OF_A_HANDLE),
    (
        "go.temporal.io/sdk/internal.WorkflowUpdateHandle",
        row("*").except("RunID UpdateID WorkflowID"),
    ),
];
