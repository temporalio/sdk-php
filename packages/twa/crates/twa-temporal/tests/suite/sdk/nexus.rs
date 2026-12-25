use super::{result, sent};

#[test]
fn execute_nexus_operation() {
    let body = "yield Workflow::executeNexusOperation('to-latin', ['Ann'], NexusOperationOptions::new()->withEndpoint('desk')->withService('words'));";

    assert_eq!(
        sent("nexus-execute_nexus_operation", body),
        [
            "ExecuteNexusOperation('to-latin', ['Ann'], ''|'words', 'Unspecified', null, ''|'desk', new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0)"
        ]
    );
}

#[test]
fn execute_of_an_untyped_nexus_stub() {
    let body =
        "yield Workflow::newUntypedNexusServiceStub(NexusOperationOptions::new()->withEndpoint('desk')->withService('words'))->execute('to-latin', ['Ann']);";

    assert_eq!(
        sent("nexus-execute_of_an_untyped_nexus_stub", body),
        [
            "ExecuteNexusOperation('to-latin', ['Ann'], ''|'words', 'Unspecified', null, ''|'desk', new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0)"
        ]
    );
}

#[test]
fn start_of_an_untyped_nexus_stub() {
    let body = "yield Workflow::newUntypedNexusServiceStub(NexusOperationOptions::new()->withEndpoint('desk')->withService('words'))->start('to-latin');";

    assert_eq!(
        sent("nexus-start_of_an_untyped_nexus_stub", body),
        [
            "ExecuteNexusOperation('to-latin', [], ''|'words', 'Unspecified', 'Temporal\\Workflow\\NexusOperationHandle', ''|'desk', new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0)"
        ]
    );
}

#[test]
fn options_of_a_nexus_stub() {
    let body = "return Workflow::newUntypedNexusServiceStub(NexusOperationOptions::new()->withEndpoint('desk')->withService('words'))->getOptions()->service;";

    assert_eq!(result("nexus-options_of_a_nexus_stub", body), "''|'words'");
}

#[test]
fn nexus_service_stub() {
    let body = "yield Workflow::newNexusServiceStub(Translator::class, NexusOperationOptions::new()->withEndpoint('desk'))->translate('Ann');";

    assert_eq!(
        sent("nexus-nexus_service_stub", body),
        [
            "ExecuteNexusOperation('to-latin', ['Ann'], '', 'Unspecified', 'string', ''|'desk', new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0)"
        ]
    );
}

#[test]
fn service_from_the_options_of_a_nexus_stub() {
    let body =
        "yield Workflow::newNexusServiceStub(Translator::class, NexusOperationOptions::new()->withEndpoint('desk')->withService('words'))->translate('Ann');";

    assert_eq!(
        sent("nexus-service_from_the_options_of_a_nexus_stub", body),
        [
            "ExecuteNexusOperation('to-latin', ['Ann'], ''|'words', 'Unspecified', 'string', ''|'desk', new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0)"
        ]
    );
}

#[test]
fn method_of_a_nexus_stub_that_is_not_an_operation() {
    let body = "yield Workflow::newNexusServiceStub(Translator::class, NexusOperationOptions::new()->withEndpoint('desk')->withService('words'))->helper();";

    assert_eq!(
        sent("nexus-method_of_a_nexus_stub_that_is_not_an_operation", body),
        [
            "wrong use of the SDK('BadMethodCallException', 'Nexus service \"Greetings\\Translator\" has no operation method \"helper\". Did you forget the #[Operation] attribute on the method?')"
        ]
    );
}

#[test]
fn a_nexus_stub_takes_the_argument_with_each_name() {
    let body = "yield Workflow::newNexusServiceStub(Translator::class, NexusOperationOptions::new()->withEndpoint('desk')->withService('words'))->translate(any: 'Ann');";

    assert_eq!(
        sent("nexus-a_nexus_stub_takes_the_argument_with_each_name", body),
        [
            "ExecuteNexusOperation('to-latin', ['Ann'], ''|'words', 'Unspecified', 'string', ''|'desk', new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0, new Carbon\\CarbonInterval, 0.0)"
        ]
    );
}
