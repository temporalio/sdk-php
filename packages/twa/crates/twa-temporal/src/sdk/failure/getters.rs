use crate::sdk::effects::declared;
use crate::sdk::method::Method;

macro_rules! getter {
    ($name:literal, $result:literal) => {
        Method::value(concat!("Temporal\\Exception\\Failure\\", $name), |_| declared($result))
    };
}

pub const GETTERS: &[Method] = &[
    getter!("ActivityFailure::getActivityId", "string"),
    getter!("ActivityFailure::getActivityType", "string"),
    getter!("ActivityFailure::getIdentity", "string"),
    getter!("ActivityFailure::getRetryState", "int"),
    getter!("ActivityFailure::getScheduledEventId", "int"),
    getter!("ActivityFailure::getStartedEventId", "int"),
    getter!("ApplicationFailure::getApplicationErrorCategory", "Temporal\\Exception\\Failure\\ApplicationErrorCategory"),
    getter!("ApplicationFailure::getDetails", "Temporal\\DataConverter\\ValuesInterface"),
    getter!("ApplicationFailure::getNextRetryDelay", "?DateInterval"),
    getter!("ApplicationFailure::getType", "string"),
    getter!("ApplicationFailure::isNonRetryable", "bool"),
    getter!("CanceledFailure::getDetails", "Temporal\\DataConverter\\ValuesInterface"),
    getter!("ChildWorkflowFailure::getExecution", "Temporal\\Workflow\\WorkflowExecution"),
    getter!("ChildWorkflowFailure::getInitiatedEventId", "int"),
    getter!("ChildWorkflowFailure::getNamespace", "string"),
    getter!("ChildWorkflowFailure::getRetryState", "int"),
    getter!("ChildWorkflowFailure::getStartedEventId", "int"),
    getter!("ChildWorkflowFailure::getWorkflowType", "string"),
    getter!("NexusOperationFailure::getEndpoint", "string"),
    getter!("NexusOperationFailure::getOperation", "string"),
    getter!("NexusOperationFailure::getOperationToken", "string"),
    getter!("NexusOperationFailure::getScheduledEventId", "int"),
    getter!("NexusOperationFailure::getService", "string"),
    getter!("ServerFailure::isNonRetryable", "bool"),
    getter!("TemporalFailure::getOriginalMessage", "string"),
    getter!("TemporalFailure::getOriginalStackTrace", "?string"),
    getter!("TemporalFailure::hasOriginalStackTrace", "bool"),
    getter!("TimeoutFailure::getLastHeartbeatDetails", "Temporal\\DataConverter\\ValuesInterface"),
    getter!("TimeoutFailure::getTimeoutType", "int"),
];
