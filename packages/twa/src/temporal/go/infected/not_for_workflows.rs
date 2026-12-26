use crate::temporal::infected::{Row, row};

pub const ROWS: &[(&str, Row)] = &[
    ("go.temporal.io/sdk/activity", row("*").except("IsActivity")),
    ("go.temporal.io/sdk/worker", row("*")),
    ("go.temporal.io/sdk/worker.Worker", row("*")),
    ("go.temporal.io/sdk/worker.WorkflowReplayer", row("*")),
];
