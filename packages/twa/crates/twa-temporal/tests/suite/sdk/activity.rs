use super::{result, sent};

#[test]
fn execute_activity() {
    let body = "return yield Workflow::executeActivity('greet', ['Ann']);";

    assert_eq!(sent("activity-execute_activity", body), ["ExecuteActivity('greet', ['Ann'], false)"]);
}

#[test]
fn execute_activity_with_options() {
    let body = "return yield Workflow::executeActivity('greet', [], ActivityOptions::new()->withStartToCloseTimeout(10)->withActivityId('own')->withRetryOptions(RetryOptions::new()->withMaximumAttempts(5)));";

    assert_eq!(
        sent("activity-execute_activity_with_options", body),
        [
            "ExecuteActivity('greet', [], false, 1, ''|'own', null, null|0|5, null|[], new DateInterval, null, new DateInterval|new Carbon\\CarbonInterval, null|10000.0, new DateInterval, null, new DateInterval)"
        ]
    );
}

#[test]
fn execute_activity_with_local_options() {
    let body = "return yield Workflow::executeActivity('greet', [], LocalActivityOptions::new());";

    assert_eq!(
        sent("activity-execute_activity_with_local_options", body),
        [
            "ExecuteLocalActivity('greet', [], true, absent, absent, null, null, null, new DateInterval, null, new DateInterval, null, absent, absent, absent, absent)"
        ]
    );
}

#[test]
fn execute_activity_that_waits_for_the_cancellation() {
    let body =
        "yield Workflow::executeActivity('greet', [], ActivityOptions::new()->withCancellationType(ActivityCancellationType::WAIT_CANCELLATION_COMPLETED));";

    assert_eq!(
        sent("activity-execute_activity_that_waits_for_the_cancellation", body),
        [
            "ExecuteActivity('greet', [], false, 0|1, '', null, null, null, new DateInterval, null, new DateInterval, null, new DateInterval, null, new DateInterval)"
        ]
    );
}

#[test]
fn activity_stub() {
    let body = "return yield Workflow::newActivityStub(Greeter::class)->greet('Ann');";

    assert_eq!(sent("activity-activity_stub", body), ["ExecuteActivity('greeter.greet', ['Ann'], false, null, null, 'string')"]);
}

#[test]
fn activity_method_with_a_name_and_attempts() {
    let body = "return yield Workflow::newActivityStub(Greeter::class)->dismiss('Ann');";

    assert_eq!(sent("activity-activity_method_with_a_name_and_attempts", body), ["ExecuteActivity('greeter.bye', ['Ann'], false, null, null, 'bool')"]);
}

#[test]
fn options_of_an_activity_stub() {
    let body = "return yield Workflow::newActivityStub(Greeter::class, ActivityOptions::new()->withStartToCloseTimeout(10)->withActivityId('own')->withRetryOptions(RetryOptions::new()->withMaximumAttempts(5)))->dismiss('Ann');";

    assert_eq!(
        sent("activity-options_of_an_activity_stub", body),
        [
            "ExecuteActivity('greeter.bye', ['Ann'], false, 1, ''|'own', 'bool', null|0|5, null|[], new DateInterval, null, new DateInterval|new Carbon\\CarbonInterval, null|10000.0, new DateInterval, null, new DateInterval)"
        ]
    );
}

#[test]
fn stub_of_a_local_activity() {
    let body = "return yield Workflow::newActivityStub(LocalGreeter::class, LocalActivityOptions::new())->greet('Ann');";

    assert_eq!(
        sent("activity-stub_of_a_local_activity", body),
        ["ExecuteLocalActivity('greet', ['Ann'], true, null, null, 'string', null, null, new DateInterval, null, new DateInterval)"]
    );
}

#[test]
fn absent_method_of_an_activity_stub() {
    let body = "return yield Workflow::newActivityStub(Greeter::class)->absent();";

    assert_eq!(
        sent("activity-absent_method_of_an_activity_stub", body),
        ["wrong use of the SDK('BadMethodCallException', 'The given stub class \"Greetings\\Greeter\" does not contain an activity method named \"absent\"')"]
    );
}

#[test]
fn untyped_activity_stub() {
    let body = "return yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(10)->withActivityId('own')->withRetryOptions(RetryOptions::new()->withMaximumAttempts(5)))->execute('greet', ['Ann']);";

    assert_eq!(
        sent("activity-untyped_activity_stub", body),
        [
            "ExecuteActivity('greet', ['Ann'], false, 1, ''|'own', null, null|0|5, null|[], new DateInterval, null, new DateInterval|new Carbon\\CarbonInterval, null|10000.0, new DateInterval, null, new DateInterval)"
        ]
    );
}

#[test]
fn options_of_an_untyped_activity_stub() {
    let body = "return Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(10)->withActivityId('own')->withRetryOptions(RetryOptions::new()->withMaximumAttempts(5)))->getOptions()->activityId;";

    assert_eq!(result("activity-options_of_an_untyped_activity_stub", body), "''|'own'");
}

#[test]
fn activity_stub_beside_null() {
    let body = "$greeter = null; if (random_int(0, 1) === 1) { $greeter = Workflow::newActivityStub(Greeter::class); } yield $greeter->greet('Ann');";

    assert_eq!(sent("activity-activity_stub_beside_null", body), ["ExecuteActivity('greeter.greet', ['Ann'], false, null, null, 'string')"]);
}

#[test]
fn activity_stub_in_a_callback_of_the_sdk() {
    let body = "$greeter = Workflow::newActivityStub(Greeter::class); yield Workflow::async(fn() => $greeter->greet('Ann')); yield $greeter->greet('Bob');";

    assert_eq!(
        sent("activity-activity_stub_in_a_callback_of_the_sdk", body),
        ["ExecuteActivity('greeter.greet', ['Bob'], false, null, null, 'string')", "ExecuteActivity('greeter.greet', ['Ann'], false, null, null, 'string')"]
    );
}

#[test]
fn named_arguments_of_an_activity_stub() {
    let body = "yield Workflow::newActivityStub(Greeter::class)->greet(times: 2, name: 'Ann');";

    assert_eq!(sent("activity-named_arguments_of_an_activity_stub", body), ["ExecuteActivity('greeter.greet', ['Ann', 'Dr', 2], false, null, null, 'string')"]);
}

#[test]
fn named_arguments_of_a_local_activity_stub() {
    let body = "yield Workflow::newActivityStub(LocalGreeter::class, LocalActivityOptions::new())->greet(title: 'Ms', name: 'Ann');";

    assert_eq!(
        sent("activity-named_arguments_of_a_local_activity_stub", body),
        ["ExecuteLocalActivity('greet', ['Ann', 'Ms'], true, null, null, 'string', null, null, new DateInterval, null, new DateInterval)"]
    );
}

#[test]
fn an_activity_stub_needs_each_argument() {
    let body = "yield Workflow::newActivityStub(Greeter::class)->greet(title: 'Ms');";

    assert_eq!(
        sent("activity-an_activity_stub_needs_each_argument", body),
        ["wrong use of the SDK('Temporal\\Exception\\InvalidArgumentException', 'Missing argument `name`.')"]
    );
}

#[test]
fn an_activity_stub_refuses_one_argument_twice() {
    let body = "yield Workflow::newActivityStub(Greeter::class)->greet('Ann', name: 'Bob');";

    assert_eq!(
        sent("activity-an_activity_stub_refuses_one_argument_twice", body),
        [
            "wrong use of the SDK('Temporal\\Exception\\InvalidArgumentException', 'Parameter #0 $name of Greetings\\Greeter::greet() received two conflicting arguments - named and positional.')"
        ]
    );
}

#[test]
fn an_activity_stub_refuses_too_many_arguments() {
    let body = "yield Workflow::newActivityStub(Greeter::class)->greet('Ann', 'Ms', 1, more: 2);";

    assert_eq!(
        sent("activity-an_activity_stub_refuses_too_many_arguments", body),
        [
            "wrong use of the SDK('Temporal\\Exception\\InvalidArgumentException', 'Too many arguments passed to Greetings\\Greeter::greet(): defined 3, got 4.')"
        ]
    );
}

#[test]
fn declared_result_of_an_activity() {
    let body = "return yield Workflow::newActivityStub(Greeter::class)->dismiss('Ann');";

    assert_eq!(result("activity-declared_result_of_an_activity", body), "false|true");
}
