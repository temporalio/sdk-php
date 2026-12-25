use crate::sdk::effects::declared;
use crate::sdk::method::{Form, Method};

macro_rules! getter {
    ($name:literal, $result:literal, $value:expr) => {
        Method::new(concat!("Temporal\\Exception\\Failure\\", $name), |_| declared($result), Form::Value($value))
    };
}

macro_rules! detail {
    ($name:literal, $result:literal, $field:literal) => {
        Method { detail: Some($field), ..getter!($name, $result, |given| format!(concat!("Detail({}, \"", $field, "\")"), given.operand(0))) }
    };
}

pub const GETTERS: &[Method] = &[
    detail!("ActivityFailure::getActivityId", "string", "activityId"),
    detail!("ActivityFailure::getActivityType", "string", "activityType"),
    getter!("ActivityFailure::getIdentity", "string", |_| "Opaque".into()),
    getter!("ActivityFailure::getRetryState", "int", |_| "Opaque".into()),
    getter!("ActivityFailure::getScheduledEventId", "int", |_| "Opaque".into()),
    getter!("ActivityFailure::getStartedEventId", "int", |_| "Opaque".into()),
    getter!("ApplicationFailure::getApplicationErrorCategory", "Temporal\\Exception\\Failure\\ApplicationErrorCategory", |_| "Opaque".into()),
    getter!("ApplicationFailure::getDetails", "Temporal\\DataConverter\\ValuesInterface", |_| "Opaque".into()),
    getter!("ApplicationFailure::getNextRetryDelay", "?DateInterval", |_| "Opaque".into()),
    detail!("ApplicationFailure::getType", "string", "type"),
    detail!("ApplicationFailure::isNonRetryable", "bool", "nonRetryable"),
    getter!("CanceledFailure::getDetails", "Temporal\\DataConverter\\ValuesInterface", |_| "Opaque".into()),
    getter!("ChildWorkflowFailure::getExecution", "Temporal\\Workflow\\WorkflowExecution", |_| "Opaque".into()),
    getter!("ChildWorkflowFailure::getInitiatedEventId", "int", |_| "Opaque".into()),
    getter!("ChildWorkflowFailure::getNamespace", "string", |_| "Opaque".into()),
    getter!("ChildWorkflowFailure::getRetryState", "int", |_| "Opaque".into()),
    getter!("ChildWorkflowFailure::getStartedEventId", "int", |_| "Opaque".into()),
    detail!("ChildWorkflowFailure::getWorkflowType", "string", "workflowType"),
    detail!("NexusOperationFailure::getEndpoint", "string", "endpoint"),
    detail!("NexusOperationFailure::getOperation", "string", "operation"),
    detail!("NexusOperationFailure::getOperationToken", "string", "operationToken"),
    getter!("NexusOperationFailure::getScheduledEventId", "int", |_| "Opaque".into()),
    detail!("NexusOperationFailure::getService", "string", "service"),
    detail!("ServerFailure::isNonRetryable", "bool", "nonRetryable"),
    Method {
        detail: Some("originalMessage"),
        ..getter!("TemporalFailure::getOriginalMessage", "string", |given| format!("OriginalMessage({})", given.operand(0)))
    },
    getter!("TemporalFailure::getOriginalStackTrace", "?string", |_| "Opaque".into()),
    getter!("TemporalFailure::hasOriginalStackTrace", "bool", |_| "Opaque".into()),
    getter!("TimeoutFailure::getLastHeartbeatDetails", "Temporal\\DataConverter\\ValuesInterface", |_| "Opaque".into()),
    detail!("TimeoutFailure::getTimeoutType", "int", "timeoutType"),
];
