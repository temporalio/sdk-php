use super::model::{assert_at_the_end, assert_sent};

const SENT: &str = "state.operations[1].name, state.operations[1].args, state.operations[1].wait, state.operations[1].attempts";
const OPTIONS: &str =
    "ActivityOptions::new()->withStartToCloseTimeout(10)->withActivityId('own')->withRetryOptions(RetryOptions::new()->withMaximumAttempts(5))";

#[test]
fn execute_activity() {
    let body = "return yield Workflow::executeActivity('greet', ['Ann']);";

    assert_at_the_end("execute-activity", body, &format!("<<{SENT}, state.result>>"), "<<\"greet\", <<\"Ann\">>, FALSE, 0, \"done\">>");
}

#[test]
fn execute_activity_with_options() {
    let body = format!("return yield Workflow::executeActivity('greet', [], {OPTIONS});");

    assert_at_the_end("execute-activity-options", &body, &format!("<<{SENT}>>"), "<<\"greet\", <<>>, FALSE, 5>>");
}

#[test]
fn execute_activity_with_local_options() {
    let body = "return yield Workflow::executeActivity('greet', [], LocalActivityOptions::new());";

    assert_sent("execute-local-activity", body, "ExecuteLocalActivity", "sent.name", "\"greet\"");
}

#[test]
fn activity_stub() {
    let body = "return yield Workflow::newActivityStub(Greeter::class)->greet('Ann');";

    assert_at_the_end("activity-stub", body, &format!("<<{SENT}>>"), "<<\"greeter.greet\", <<\"Ann\">>, FALSE, 0>>");
}

#[test]
fn activity_method_with_a_name_and_attempts() {
    let body = "return yield Workflow::newActivityStub(Greeter::class)->dismiss('Ann');";

    assert_at_the_end("activity-stub-named", body, &format!("<<{SENT}>>"), "<<\"greeter.bye\", <<\"Ann\">>, FALSE, 3>>");
}

#[test]
fn options_of_an_activity_stub() {
    let body = format!("return yield Workflow::newActivityStub(Greeter::class, {OPTIONS})->dismiss('Ann');");

    assert_sent("activity-stub-options", &body, "ExecuteActivity", "<<sent.name, sent.activityId>>", "<<\"greeter.bye\", \"own\">>");
}

#[test]
fn stub_of_a_local_activity() {
    let body = "return yield Workflow::newActivityStub(LocalGreeter::class, LocalActivityOptions::new())->greet('Ann');";

    assert_sent("activity-stub-local", body, "ExecuteLocalActivity", "sent.name", "\"greet\"");
}

#[test]
fn absent_method_of_an_activity_stub() {
    let body = "return yield Workflow::newActivityStub(Greeter::class)->absent();";
    let message = "\"The given stub class \\\"Greetings\\\\Greeter\\\" does not contain an activity method named \\\"absent\\\"\"";

    assert_at_the_end("activity-stub-absent", body, "state.phpError.message", message);
}

#[test]
fn untyped_activity_stub() {
    let body = format!("return yield Workflow::newUntypedActivityStub({OPTIONS})->execute('greet', ['Ann']);");

    assert_at_the_end("untyped-activity", &body, &format!("<<{SENT}>>"), "<<\"greet\", <<\"Ann\">>, FALSE, 5>>");
}

#[test]
fn options_of_an_untyped_activity_stub() {
    let body = format!("return Workflow::newUntypedActivityStub({OPTIONS})->getOptions()->activityId;");

    assert_at_the_end("untyped-activity-options", &body, "state.result", "\"own\"");
}

#[test]
fn execute_activity_that_waits_for_the_cancellation() {
    let options = "ActivityOptions::new()->withCancellationType(ActivityCancellationType::WAIT_CANCELLATION_COMPLETED)";
    let body = format!("return yield Workflow::executeActivity('greet', [], {options});");

    assert_at_the_end("execute-activity-wait", &body, "state.operations[1].wait", "TRUE");
}

#[test]
fn execute_activity_with_a_refused_cancellation() {
    let options = "ActivityOptions::new()->withCancellationType(ActivityCancellationType::ABANDON)";
    let body = format!("return yield Workflow::executeActivity('greet', [], {options});");
    let value = "<<\"MarshallerException\", \"Option #2 is currently not supported\">>";

    assert_at_the_end("execute-activity-refused", &body, "<<state.result.class, state.result.previous.message>>", value);
}

#[test]
fn activity_stub_beside_null() {
    let body = "$greeter = null; if (random_int(0, 1) === 1) { $greeter = Workflow::newActivityStub(Greeter::class); } yield $greeter->greet('Ann');";

    assert_sent("activity-stub-null", body, "ExecuteActivity", "sent.name", "\"greeter.greet\"");
}

#[test]
fn activity_stub_in_a_callback_of_the_sdk() {
    let body =
        "$greeter = Workflow::newActivityStub(Greeter::class); yield Workflow::async(fn() => $greeter->greet('Ann')); return yield $greeter->greet('Bob');";

    assert_at_the_end("activity-stub-callback", body, "<<state.operations[2].args, state.assumed.error>>", "<<<<\"Bob\">>, \"\">>");
}

#[test]
fn named_arguments_of_an_activity_stub() {
    let body = "return yield Workflow::newActivityStub(Greeter::class)->greet(times: 2, name: 'Ann');";

    assert_sent("activity-stub-names", body, "ExecuteActivity", "sent.args", "<<\"Ann\", \"Dr\", 2>>");
}

#[test]
fn named_arguments_of_a_local_activity_stub() {
    let body = "return yield Workflow::newActivityStub(LocalGreeter::class, LocalActivityOptions::new())->greet(title: 'Ms', name: 'Ann');";

    assert_sent("activity-stub-local-names", body, "ExecuteLocalActivity", "sent.args", "<<\"Ann\", \"Ms\">>");
}

#[test]
fn an_activity_stub_needs_each_argument() {
    let body = "yield Workflow::newActivityStub(Greeter::class)->greet(title: 'Ms');";
    let error = "<<state.phpError.class, state.phpError.message>>";

    assert_at_the_end("activity-stub-missing", body, error, "<<\"Temporal\\\\Exception\\\\InvalidArgumentException\", \"Missing argument `name`.\">>");
}

#[test]
fn an_activity_stub_refuses_one_argument_twice() {
    let body = "yield Workflow::newActivityStub(Greeter::class)->greet('Ann', name: 'Bob');";
    let error = "<<state.phpError.class, state.phpError.message>>";

    assert_at_the_end(
        "activity-stub-twice",
        body,
        error,
        "<<\"Temporal\\\\Exception\\\\InvalidArgumentException\", \"Parameter #0 $name of Greetings\\\\Greeter::greet() received two conflicting arguments - named and positional.\">>",
    );
}

#[test]
fn an_activity_stub_refuses_too_many_arguments() {
    let body = "yield Workflow::newActivityStub(Greeter::class)->greet('Ann', 'Ms', 1, more: 2);";
    let error = "<<state.phpError.class, state.phpError.message>>";

    assert_at_the_end(
        "activity-stub-many",
        body,
        error,
        "<<\"Temporal\\\\Exception\\\\InvalidArgumentException\", \"Too many arguments passed to Greetings\\\\Greeter::greet(): defined 3, got 4.\">>",
    );
}
