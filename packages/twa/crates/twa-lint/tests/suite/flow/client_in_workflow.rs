use super::lint;

#[test]
fn a_client_that_the_workflow_makes_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1);\n$client = \\Temporal\\Client\\WorkflowClient::create(\\Temporal\\Client\\GRPC\\ServiceClient::create('localhost:7233')); } }";

    assert_eq!(
        lint("client-create", members),
        ["3: client in a workflow Temporal\\Client\\GRPC\\ServiceClient::create()", "3: client in a workflow Temporal\\Client\\WorkflowClient::create()"]
    );
}

#[test]
fn a_client_that_a_method_calls_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); $this->signal(); }\nprivate function signal() { \\Temporal\\Client\\ScheduleClient::create(\\Temporal\\Client\\GRPC\\ServiceClient::create('localhost:7233')); } }";

    assert_eq!(
        lint("client-method", members),
        ["3: client in a workflow Temporal\\Client\\GRPC\\ServiceClient::create()", "3: client in a workflow Temporal\\Client\\ScheduleClient::create()"]
    );
}

#[test]
fn a_client_that_another_class_holds_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); (new Sensor(unserialize('')))->start(); } } class Sensor { function __construct(private \\Temporal\\Client\\WorkflowClientInterface $client) {}\nfunction start() { $this->client->newUntypedWorkflowStub('next')->start(); } }";

    assert_eq!(
        lint("client-class", members),
        [
            "3: client in a workflow Temporal\\Client\\WorkflowClientInterface::newUntypedWorkflowStub()",
            "3: client in a workflow Temporal\\Client\\WorkflowStubInterface::start()"
        ]
    );
}

#[test]
fn a_client_that_a_closure_in_a_variable_calls_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); $start = function (\\Temporal\\Client\\WorkflowClientInterface $client) {\n$client->newUntypedWorkflowStub('next'); }; $start(unserialize('')); } }";

    assert_eq!(lint("client-variable", members), ["3: client in a workflow Temporal\\Client\\WorkflowClientInterface::newUntypedWorkflowStub()"]);
}

#[test]
fn a_stub_of_a_client_is_found_where_the_code_makes_it() {
    let members = "#[WorkflowMethod] function run(\\Temporal\\Client\\WorkflowClientInterface $client) { yield Workflow::timer(1);\n$stub = $client->newWorkflowStub(Flow::class);\n$stub->run(); } }";

    assert_eq!(lint("client-stub", members), ["3: client in a workflow Temporal\\Client\\WorkflowClientInterface::newWorkflowStub()"]);
}

#[test]
fn a_child_workflow_is_permitted() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::newUntypedChildWorkflowStub('next')->start(); yield Workflow::newUntypedExternalWorkflowStub(new Workflow\\WorkflowExecution('next'))->signal('stop'); } }";

    assert_eq!(lint("client-child", members), [""; 0]);
}

#[test]
fn the_options_of_a_client_are_no_client() {
    let members =
        "#[WorkflowMethod] function run() { yield Workflow::timer(1); return (new \\Temporal\\Client\\ClientOptions())->withNamespace('a')->namespace; } }";

    assert_eq!(lint("client-options", members), [""; 0]);
}

#[test]
fn a_client_that_the_workflow_does_not_use_is_permitted() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::timer(1); return Sensor::class; } } class Sensor { static function start() { \\Temporal\\Client\\GRPC\\ServiceClient::create('localhost:7233'); } }";

    assert_eq!(lint("client-unused", members), [""; 0]);
}
