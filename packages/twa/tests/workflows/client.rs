use crate::real_sdk::{all_are, class_of, real_sdk};
use twa::graph::Colour::{Green, Red};
use twa::temporal::infected::infection;

const PARAMETERS: &str = "
    ServiceClient $service,
    Temporal\\Client\\GRPC\\ServiceClientInterface $any_service,
    WorkflowClient $client,
    Temporal\\Client\\WorkflowClientInterface $any_client,
    ScheduleClient $schedules,
    ActivityClient $activities,
    Temporal\\Client\\Schedule\\ScheduleHandle $schedule,
    Temporal\\Client\\Activity\\ActivityHandle $activity,
    Temporal\\Client\\Update\\UpdateHandle $update,
    Temporal\\Client\\WorkflowStubInterface $stub,
    Temporal\\Workflow\\WorkflowRunInterface $run,
    Temporal\\Client\\ActivityCompletionClientInterface $completion,
    Temporal\\Client\\Common\\Paginator $pages,
    Temporal\\Common\\EnvConfig\\ConfigClient $config,
    Temporal\\Common\\EnvConfig\\Client\\ConfigProfile $profile,
    $x";

#[test]
fn a_function_that_connects_or_sends_is_infected() {
    all_are(
        Red,
        PARAMETERS,
        &[
            "return ServiceClient::create('x')",
            "return ServiceClient::createSSL('x')",
            "return $service->getConnection()->connect(5)",
            "return $service->StartWorkflowExecution($x)",
            "return $any_service->GetSystemInfo($x)",
            "return Temporal\\Client\\GRPC\\OperatorClient::create('x')",
            "return $client->start($x)",
            "return $any_client->startWithSignal($x, 'x')",
            "return $any_client->listWorkflowExecutions('x')",
            "return $any_client->countWorkflowExecutions('x')",
            "return $any_client->getWorkflowHistory($x)",
            "return $schedules->createSchedule($x)",
            "return $schedules->listSchedules()",
            "return $activities->start('x', $x)",
            "return $activities->countExecutions('x')",
            "return $schedule->describe()",
            "return $schedule->trigger()",
            "return $activity->getResult()",
            "return $update->getResult()",
            "return $stub->signal('x')",
            "return $stub->query('x')",
            "return $stub->getResult()",
            "return $run->getResult()",
            "return $completion->complete('x', 'y')",
            "return $completion->recordHeartbeat('x', 'y')",
            "return $pages->getNextPage()",
            "return $profile->toServiceClient()",
            "return Temporal\\Common\\EnvConfig\\ConfigClient::load('x')",
            "return Temporal\\Common\\EnvConfig\\ConfigClient::loadFromEnv()",
            "return Temporal\\Common\\EnvConfig\\ConfigClient::loadFromToml('x')",
        ],
    );
}

#[test]
fn a_stub_of_the_client_is_not_a_child_workflow() {
    all_are(
        Red,
        PARAMETERS,
        &[
            "return $client->newWorkflowStub(Child::class)->run()",
            "return $any_client->newWorkflowStub(Child::class)",
            "return $any_client->newUntypedWorkflowStub('x')",
            "return $any_client->newRunningWorkflowStub(Child::class, 'x')->run()",
            "return $any_client->newUntypedRunningWorkflowStub('x')",
        ],
    );
}

#[test]
fn a_child_workflow_is_clean() {
    all_are(
        Green,
        PARAMETERS,
        &[
            "return Workflow::newChildWorkflowStub(Child::class)->run()",
            "return Workflow::newExternalWorkflowStub(Child::class, $x)->run()",
            "return Workflow::newUntypedChildWorkflowStub('x')->start()",
        ],
    );
}

#[test]
fn an_option_an_id_and_a_value_are_clean() {
    all_are(
        Green,
        PARAMETERS,
        &[
            "return WorkflowOptions::new()->withWorkflowId('x')",
            "return (new ClientOptions())->withNamespace('x')",
            "return Context::default()->withTimeout(5)",
            "return $service->withAuthKey('x')->getContext()",
            "return $schedules->getHandle('x')->getID()",
            "return $activity->getID()",
            "return $update->getId()",
            "return $stub->getExecution()",
            "return $run->getExecution()",
            "return $config->getProfile('x')",
        ],
    );
}

const CLEAN: [(&str, &str); 10] = [
    (
        "Temporal\\Client\\ActivityClient",
        "__construct create getHandle newActivityCompletionClient",
    ),
    (
        "Temporal\\Client\\Activity\\ActivityHandle",
        "__construct getID getRunID",
    ),
    (
        "Temporal\\Client\\GRPC\\BaseClient",
        "__construct getConnection getContext withAuthKey withContext \
         withDefaultPayloadLimits withExternalStorage withInterceptorPipeline \
         withPayloadLimits withStorageTarget",
    ),
    ("Temporal\\Client\\GRPC\\CloudClient", "withApiVersion"),
    (
        "Temporal\\Client\\GRPC\\ServiceClient",
        "setServerCapabilities",
    ),
    (
        "Temporal\\Client\\ScheduleClient",
        "__construct create getHandle",
    ),
    (
        "Temporal\\Client\\Schedule\\ScheduleHandle",
        "__construct getID",
    ),
    (
        "Temporal\\Client\\Update\\UpdateHandle",
        "__construct getExecution getId hasResult",
    ),
    (
        "Temporal\\Client\\WorkflowClient",
        "__clone __construct create getScheduleClientPlugins getServiceClient getWorkerPlugins newActivityCompletionClient",
    ),
    (
        "Temporal\\Internal\\Client\\ActivityCompletionClient",
        "__construct withContext",
    ),
];

#[test]
fn each_public_function_of_a_client_has_an_answer() {
    let files = real_sdk();
    let clients = files.iter().filter(|(name, _)| {
        name.contains("/Client/") && (name.ends_with("Client.php") || name.ends_with("Handle.php"))
    });
    let public = clients.flat_map(|(name, text)| public_functions(name, text));
    let mut clean: Vec<_> = public
        .filter(|function| infection(function).is_none())
        .collect();
    clean.sort_unstable();
    let expected = CLEAN.iter().flat_map(|(class, functions)| {
        let functions = functions.split_whitespace();
        functions.map(move |function| format!("{class}::{function}"))
    });
    assert_eq!(clean, expected.collect::<Vec<_>>());
}

fn public_functions(file: &str, text: &str) -> Vec<String> {
    let class = class_of(file);
    let functions = text.split("public ").skip(1).filter_map(|rest| {
        let rest = rest.trim_start_matches("static ");
        let (name, _) = rest.strip_prefix("function ")?.split_once('(')?;
        Some(format!("{class}::{name}"))
    });
    functions.collect()
}
