use super::model::{assert_at_the_end, assert_sent};

const OPTIONS: &str = "NexusOperationOptions::new()->withEndpoint('desk')->withService('words')";
const SENT: &str = "<<sent.name, sent.args, sent.service, sent.cancellation>>";
const VALUE: &str = "<<\"to-latin\", <<\"Ann\">>, \"words\", \"WaitCompleted\">>";

fn assert_refused(name: &str, call: &str, message: &str) {
    assert_at_the_end(
        name,
        &format!("yield {call};"),
        "<<state.phpError.class, state.phpError.message>>",
        &format!("<<\"InvalidArgumentException\", {message}>>"),
    );
}

#[test]
fn execute_nexus_operation() {
    let body = format!("return yield Workflow::executeNexusOperation('to-latin', ['Ann'], {OPTIONS});");

    assert_sent("nexus-operation", &body, "ExecuteNexusOperation", SENT, VALUE);
}

#[test]
fn execute_of_an_untyped_nexus_stub() {
    let body = format!("return yield Workflow::newUntypedNexusServiceStub({OPTIONS})->execute('to-latin', ['Ann']);");

    assert_sent("nexus-execute", &body, "ExecuteNexusOperation", SENT, VALUE);
}

#[test]
fn result_of_a_started_nexus_operation() {
    let body = format!("$handle = yield Workflow::newUntypedNexusServiceStub({OPTIONS})->start('to-latin'); return yield $handle->getResult();");

    assert_at_the_end("nexus-result", &body, "state.result", "\"done\"");
}

#[test]
fn token_of_a_started_nexus_operation() {
    let body = format!("$handle = yield Workflow::newUntypedNexusServiceStub({OPTIONS})->start('to-latin'); return $handle->getOperationToken();");

    assert_at_the_end("nexus-token", &body, "state.result \\in {Null, \"token-1\"}", "TRUE");
}

#[test]
fn options_of_a_nexus_stub() {
    let body = format!("return Workflow::newUntypedNexusServiceStub({OPTIONS})->getOptions()->service;");

    assert_at_the_end("nexus-options", &body, "state.result", "\"words\"");
}

#[test]
fn nexus_service_stub() {
    let body = "return yield Workflow::newNexusServiceStub(Translator::class, NexusOperationOptions::new()->withEndpoint('desk'))->translate('Ann');";

    assert_sent("nexus-stub", body, "ExecuteNexusOperation", SENT, "<<\"to-latin\", <<\"Ann\">>, \"Translator\", \"WaitCompleted\">>");
}

#[test]
fn service_from_the_options_of_a_nexus_stub() {
    let body = format!("return yield Workflow::newNexusServiceStub(Translator::class, {OPTIONS})->translate('Ann');");

    assert_sent("nexus-stub-service", &body, "ExecuteNexusOperation", SENT, VALUE);
}

#[test]
fn method_of_a_nexus_stub_that_is_not_an_operation() {
    let body = format!("yield Workflow::newNexusServiceStub(Translator::class, {OPTIONS})->helper();");
    let message =
        "\"Nexus service \\\"Greetings\\\\Translator\\\" has no operation method \\\"helper\\\". Did you forget the #[Operation] attribute on the method?\"";

    assert_at_the_end("nexus-stub-wrong", &body, "state.phpError.message", message);
}

#[test]
fn nexus_operation_without_an_endpoint() {
    let call = "Workflow::executeNexusOperation('to-latin', [], NexusOperationOptions::new()->withService('words'))";
    let message = "\"Nexus stub for service 'words' has no endpoint set. Call NexusOperationOptions::withEndpoint('your-endpoint') before passing options to newNexusServiceStub() or newUntypedNexusServiceStub().\"";

    assert_refused("nexus-no-endpoint", call, message);
}

#[test]
fn nexus_operation_without_a_service() {
    let call = "Workflow::executeNexusOperation('to-latin', [], NexusOperationOptions::new()->withEndpoint('desk'))";
    let message = "\"Nexus service is empty; call NexusOperationOptions::withService() or pass a #[Service]-annotated interface to newNexusServiceStub()\"";

    assert_refused("nexus-no-service", call, message);
}

#[test]
fn nexus_operation_without_a_name() {
    let call = format!("Workflow::executeNexusOperation('', [], {OPTIONS})");

    assert_refused("nexus-no-name", &call, "\"Nexus operation name must be a non-empty string\"");
}

#[test]
fn nexus_operation_with_two_inputs() {
    let call = format!("Workflow::executeNexusOperation('to-latin', [1, 2], {OPTIONS})");

    assert_refused("nexus-inputs", &call, "\"A Nexus operation accepts at most one input, 2 given.\"");
}

#[test]
fn a_nexus_stub_takes_the_argument_with_each_name() {
    let body = &format!("return yield Workflow::newNexusServiceStub(Translator::class, {OPTIONS})->translate(any: 'Ann');");

    assert_sent("nexus-stub-names", body, "ExecuteNexusOperation", "sent.args", "<<\"Ann\">>");
}
