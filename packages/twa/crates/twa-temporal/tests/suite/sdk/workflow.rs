use super::{result, sent};

#[test]
fn continue_as_new() {
    let body = "return yield Workflow::continueAsNew('Ceremony', ['Ann']);";

    assert_eq!(sent("workflow-continue_as_new", body), ["ContinueAsNew('Ceremony', ['Ann'])"]);
}

#[test]
fn continue_as_new_stub() {
    let body = "return yield Workflow::newContinueAsNewStub(Ceremony::class)->hold('Ann');";

    assert_eq!(sent("workflow-continue_as_new_stub", body), ["ContinueAsNew('Ceremony', ['Ann'])"]);
}

#[test]
fn wrong_method_of_a_continue_as_new_stub() {
    let body = "Workflow::newContinueAsNewStub(Ceremony::class)->invite('Ann');";

    assert_eq!(
        sent("workflow-wrong_method_of_a_continue_as_new_stub", body),
        ["wrong use of the SDK('BadMethodCallException', 'The given stub class \"Greetings\\Ceremony\" does not contain a workflow method named \"invite\"')"]
    );
}

#[test]
fn named_arguments_of_a_continue_as_new_stub() {
    let body = "yield Workflow::newContinueAsNewStub(Ceremony::class)->hold(place: 'park', name: 'Ann');";

    assert_eq!(sent("workflow-named_arguments_of_a_continue_as_new_stub", body), ["ContinueAsNew('Ceremony', ['Ann', 'park'])"]);
}

#[test]
fn version() {
    let body = "yield Workflow::getVersion('a', 1, 2);";

    assert_eq!(sent("workflow-version", body), ["GetVersion('a', 1, 2)"]);
}

#[test]
fn side_effect() {
    let body = "return yield Workflow::sideEffect(static fn(): string => 'a');";

    assert_eq!(sent("workflow-side_effect", body), ["SideEffect('a')"]);
}

#[test]
fn uuid() {
    let body = "yield Workflow::uuid7();";

    assert_eq!(sent("workflow-uuid", body), ["SideEffect()"]);
}

#[test]
fn upsert_of_a_memo() {
    let body = "Workflow::upsertMemo(['a' => 1]);";

    assert_eq!(sent("workflow-upsert_of_a_memo", body), ["UpsertMemo(['a' => 1])"]);
}

#[test]
fn upsert_of_search_attributes() {
    let body = "Workflow::upsertSearchAttributes(['a' => 1]);";

    assert_eq!(sent("workflow-upsert_of_search_attributes", body), ["UpsertWorkflowSearchAttributes(['a' => 1])"]);
}

#[test]
fn result_of_an_upsert() {
    let body = "return Workflow::upsertMemo(['a' => 1]);";

    assert_eq!(result("workflow-result_of_an_upsert", body), "null");
}

#[test]
fn replay() {
    let body = "return Workflow::isReplaying();";

    assert_eq!(result("workflow-replay", body), "false|true");
}

#[test]
fn time() {
    let body = "return Workflow::now();";

    assert_eq!(result("workflow-time", body), "DateTimeImmutable");
}

#[test]
fn compensation_of_a_saga() {
    let body = "$saga = new Saga(); $saga->addCompensation(static fn() => Workflow::executeActivity('undo', ['Ann'])); yield $saga->compensate();";

    assert_eq!(sent("workflow-compensation_of_a_saga", body), ["ExecuteActivity('undo', ['Ann'], false)"]);
}

#[test]
fn run_locked() {
    let body = "return yield Workflow::runLocked(new Mutex(), static function () { yield Workflow::timer(5); });";

    assert_eq!(sent("workflow-run_locked", body), ["NewTimer(5)"]);
}
