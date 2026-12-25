use super::model::{assert_at_the_end, assert_sent};

fn assert_result(name: &str, body: &str, value: &str) {
    assert_at_the_end(name, body, "state.result", value);
}

#[test]
fn time_of_a_different_zone_is_known_by_its_class() {
    let body = "yield Workflow::timer(5); if (Workflow::now()->setTimezone(new \\DateTimeZone('UTC')) instanceof \\DateTimeImmutable) { return 1; } return 2;";

    assert_result("time-zone", body, "1");
}

#[test]
fn await_of_a_condition() {
    let body = "$ready = false; Workflow::async(static function () use (&$ready) { yield Workflow::timer(5); $ready = true; }); yield Workflow::await(static function () use (&$ready): bool { return $ready; }); return $ready;";

    assert_result("await", body, "TRUE");
}

#[test]
fn await_of_a_promise() {
    assert_result("await-promise", "yield Workflow::await(Workflow::timer(5)); return 'a';", "\"a\"");
}

#[test]
fn await_with_timeout_of_a_true_condition() {
    assert_result("await-timeout-true", "return yield Workflow::awaitWithTimeout(5, static fn(): bool => true);", "TRUE");
}

#[test]
fn await_with_timeout_of_a_false_condition() {
    assert_result("await-timeout-false", "return yield Workflow::awaitWithTimeout(5, static fn(): bool => false);", "FALSE");
}

#[test]
fn timer_of_await_with_timeout() {
    let body = "yield Workflow::awaitWithTimeout(5, static fn(): bool => false);";

    assert_sent("await-timeout-timer", body, "NewTimer", "<<sent.seconds, sent.milliseconds>>", "<<5, 0>>");
}

#[test]
fn await_of_a_mutex() {
    let body = "$mutex = new Mutex(); yield $mutex->lock(); Workflow::async(static function () use ($mutex) { yield Workflow::timer(5); $mutex->unlock(); }); yield Workflow::await($mutex); return $mutex->isLocked();";

    assert_result("await-mutex", body, "FALSE");
}

#[test]
fn run_locked() {
    let body = "return yield Workflow::runLocked(new Mutex(), static function () { yield Workflow::timer(5); return 'a'; });";

    assert_result("run-locked", body, "\"a\"");
}

#[test]
fn compensation_of_a_saga() {
    let body = "$saga = new Saga(); $saga->addCompensation(static fn() => Workflow::executeActivity('undo', ['Ann'])); yield $saga->compensate();";

    assert_at_the_end("saga", body, "<<state.operations[1].name, state.operations[1].args>>", "<<\"undo\", <<\"Ann\">>>>");
}

#[test]
fn continue_as_new() {
    let body = "return yield Workflow::continueAsNew('Ceremony', ['Ann']);";

    assert_sent("continue", body, "ContinueAsNew", "<<sent.name, sent.args>>", "<<\"Ceremony\", <<\"Ann\">>>>");
}

#[test]
fn continue_as_new_stub() {
    let body = "return yield Workflow::newContinueAsNewStub(Ceremony::class)->hold('Ann');";

    assert_sent("continue-stub", body, "ContinueAsNew", "<<sent.name, sent.args>>", "<<\"Ceremony\", <<\"Ann\">>>>");
}

#[test]
fn wrong_method_of_a_continue_as_new_stub() {
    let message = "\"The given stub class \\\"Greetings\\\\Ceremony\\\" does not contain a workflow method named \\\"invite\\\"\"";

    assert_at_the_end("continue-stub-wrong", "Workflow::newContinueAsNewStub(Ceremony::class)->invite('Ann');", "state.phpError.message", message);
}

#[test]
fn details() {
    assert_result("details", "Workflow::setCurrentDetails('a'); return Workflow::getCurrentDetails();", "\"a\"");
}

#[test]
fn version() {
    assert_at_the_end("version", "return yield Workflow::getVersion('a', 1, 2);", "state.result \\in {1, 2}", "TRUE");
}

#[test]
fn versions_of_a_change() {
    assert_at_the_end("version-kept", "yield Workflow::getVersion('a', 2, 2);", "state.versions", "[a |-> 2]");
}

#[test]
fn side_effect() {
    assert_result("side-effect", "return yield Workflow::sideEffect(static fn(): string => 'a');", "\"a\"");
}

#[test]
fn uuid() {
    for method in ["uuid", "uuid4", "uuid7"] {
        assert_sent(method, &format!("yield Workflow::{method}();"), "SideEffect", "sent.value", "Opaque");
    }
}

#[test]
fn upsert_of_a_memo() {
    assert_sent("memo", "Workflow::upsertMemo(['a' => 1]);", "UpsertMemo", "sent.id", "1");
}

#[test]
fn upsert_of_an_empty_memo() {
    let commands = "\\E i \\in DOMAIN state.commands : \\E j \\in DOMAIN state.commands[i] : state.commands[i][j].command = \"UpsertMemo\"";

    assert_at_the_end("memo-empty", "Workflow::upsertMemo([]);", commands, "FALSE");
}

#[test]
fn upsert_of_search_attributes() {
    assert_sent("attributes", "Workflow::upsertSearchAttributes(['a' => 1]);", "UpsertWorkflowSearchAttributes", "sent.id", "1");
}

#[test]
fn result_of_an_upsert() {
    assert_result("memo-result", "return Workflow::upsertMemo(['a' => 1]);", "Null");
}

#[test]
fn result_of_new_details() {
    assert_result("details-result", "return Workflow::setCurrentDetails('a');", "Null");
}

#[test]
fn time_of_the_second_task() {
    assert_at_the_end("time-second", "yield Workflow::timer(5);", "state.time", "2");
}

#[test]
fn replay() {
    assert_result("replay", "return Workflow::isReplaying();", "FALSE");
}

#[test]
fn handlers() {
    assert_result("handlers", "return Workflow::allHandlersFinished();", "TRUE");
}

#[test]
fn time() {
    assert_result("time", "$start = Workflow::now(); yield Workflow::timer(5); return $start === null;", "FALSE");
}

#[test]
fn facts_that_the_model_does_not_know() {
    let body = "return [Workflow::getInfo()->historyLength, Workflow::getStackTrace(), Workflow::getLastCompletionResult(), Workflow::getInput()->count()];";

    assert_result("unknown", body, "<<Entry(0, Opaque), Entry(1, Opaque), Entry(2, Opaque), Entry(3, Opaque)>>");
}

#[test]
fn logger() {
    assert_at_the_end("logger", "Workflow::getLogger()->info('a'); return 'a';", "<<state.result, state.assumed.error>>", "<<\"a\", \"\">>");
}

#[test]
fn timer_of_the_current_context() {
    assert_sent("workflow-context", "yield Workflow::getCurrentContext()->timer(5);", "NewTimer", "sent.seconds", "5");
}

#[test]
fn value_of_a_header() {
    let body = "Workflow::getCurrentContext()->getHeader()->getValue('language'); return 'a';";

    assert_at_the_end("workflow-header", body, "state.result", "\"a\"");
}

#[test]
fn value_of_the_input() {
    let body = "Workflow::getInput()->getValue(0, 'string'); return 'a';";

    assert_at_the_end("workflow-input", body, "<<state.result, state.assumed.error>>", "<<\"a\", \"\">>");
}

#[test]
fn typed_search_attribute() {
    let body = "Workflow::getInfo()->typedSearchAttributes->get(\\Temporal\\Common\\SearchAttributes\\SearchAttributeKey::forKeyword('k')); return 'a';";

    assert_at_the_end("workflow-attribute", body, "state.result", "\"a\"");
}

#[test]
fn named_arguments_of_a_continue_as_new_stub() {
    let body = "return yield Workflow::newContinueAsNewStub(Ceremony::class)->hold(place: 'park', name: 'Ann');";

    assert_sent("continue-stub-names", body, "ContinueAsNew", "sent.args", "<<\"Ann\", \"park\">>");
}
