use super::Kind;
use super::row::{Row, row};

const NAMESPACE: &str = "Temporal\\";

const OF_WORKFLOWS: Row = row(
    "start startWithSignal signalWithStart updateWithStart newWorkflowStub newUntypedWorkflowStub \
     newRunningWorkflowStub newUntypedRunningWorkflowStub listWorkflowExecutions \
     countWorkflowExecutions getWorkflowHistory",
);
const OF_SCHEDULES: Row = row("createSchedule listSchedules");
const OF_ACTIVITIES: Row = row("start listExecutions countExecutions");
const OF_A_SCHEDULE: Row =
    row("update describe listScheduleMatchingTimes backfill trigger pause unpause delete");
const OF_AN_ACTIVITY: Row = row("getResult describe cancel terminate");
const OF_AN_UPDATE: Row = row("getResult getEncodedValues");
const OF_A_RUN: Row = row("getResult describe");
const OF_A_STUB: Row = row("signal query update startUpdate cancel terminate getResult describe");
const OF_A_COMPLETION: Row = row("complete* report* recordHeartbeat*");
const OF_THE_SERVER: Row = row("*").except(
    "__construct __destruct createGrpcStub getContext withContext withAuthKey \
     withInterceptorPipeline withPayloadLimits withDefaultPayloadLimits withExternalStorage \
     withStorageTarget withApiVersion getConnection getInternalConnection setServerCapabilities",
);
const OF_PAGES: Row = row("getNextPage getIterator count getEvents getHistory");
const OF_A_CONFIG: Row = row("load*");
const OF_A_PROFILE: Row = row("toServiceClient");
const OF_THE_CONNECTION: Row = row("connect disconnect isConnected getClient getWorkflowService");

pub fn infection_of_the_client(function: &str) -> Option<(Kind, &'static Row)> {
    let (class, method) = function.strip_prefix(NAMESPACE)?.split_once("::")?;
    let row = match class {
        "Client\\WorkflowClient" => &OF_WORKFLOWS,
        "Client\\ScheduleClient" => &OF_SCHEDULES,
        "Client\\ActivityClient" => &OF_ACTIVITIES,
        "Client\\Schedule\\ScheduleHandle" => &OF_A_SCHEDULE,
        "Client\\Activity\\ActivityHandle" => &OF_AN_ACTIVITY,
        "Client\\Update\\UpdateHandle" => &OF_AN_UPDATE,
        "Internal\\Client\\WorkflowRun" => &OF_A_RUN,
        "Internal\\Client\\WorkflowStub" => &OF_A_STUB,
        "Internal\\Client\\ActivityCompletionClient" => &OF_A_COMPLETION,
        "Client\\Common\\Paginator" => &OF_PAGES,
        "Client\\Workflow\\WorkflowExecutionHistory" => &OF_PAGES,
        "Common\\EnvConfig\\ConfigClient" => {
            return OF_A_CONFIG
                .has(method)
                .then_some((Kind::Host, &OF_A_CONFIG));
        }
        "Common\\EnvConfig\\Client\\ConfigProfile" => &OF_A_PROFILE,
        "Client\\GRPC\\Connection\\Connection" => &OF_THE_CONNECTION,
        class if class.starts_with("Client\\GRPC\\") && class.ends_with("Client") => &OF_THE_SERVER,
        _ => return None,
    };
    row.has(method).then_some((Kind::Network, row))
}
