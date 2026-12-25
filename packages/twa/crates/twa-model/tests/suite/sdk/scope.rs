use super::model::assert_at_the_end;

const WAITS: &str = "$scope = Workflow::async(static function () { yield Workflow::timer(5); });";

fn assert_result(name: &str, body: &str, value: &str) {
    assert_at_the_end(name, body, "state.result", value);
}

#[test]
fn result_of_a_scope() {
    assert_result("scope-result", "return yield Workflow::async(static function () { yield Workflow::timer(5); return 'a'; });", "\"a\"");
}

#[test]
fn scope_that_takes_a_variable() {
    let body = "$name = 'Ann'; return yield Workflow::async(function () use ($name) { yield Workflow::timer(5); return $name; });";

    assert_result("scope-variable", body, "\"Ann\"");
}

#[test]
fn detached_scope() {
    let body = "return Workflow::asyncDetached(static function () { yield Workflow::timer(5); })->isDetached();";

    assert_result("scope-detached", body, "TRUE");
}

#[test]
fn attached_scope() {
    assert_result("scope-attached", &format!("{WAITS} return $scope->isDetached();"), "FALSE");
}

#[test]
fn cancelled_scope() {
    let body = format!("{WAITS} $scope->cancel(); try {{ yield $scope; }} catch (CanceledFailure $error) {{ return 'cancelled'; }}");

    assert_result("scope-cancel", &body, "\"cancelled\"");
}

#[test]
fn handler_of_a_cancellation() {
    let body = format!("$calls = 0; {WAITS} $scope->onCancel(static function () use (&$calls): void {{ $calls++; }}); $scope->cancel(); return $calls;");

    assert_result("scope-on-cancel", &body, "1");
}

#[test]
fn on_cancel_gives_the_scope() {
    let body = format!("{WAITS} return $scope->onCancel(static function (): void {{}}) === $scope;");

    assert_result("scope-chain", &body, "TRUE");
}

fn cleanup(wait: &str) -> String {
    format!(
        "$scope = Workflow::async(static function () {{ try {{ yield Workflow::timer(5); }} catch (CanceledFailure) {{ {wait} yield Workflow::timer(2); }} }}); yield Workflow::timer(1); $scope->cancel(); yield Workflow::timer(9);"
    )
}

#[test]
fn rejected_request_of_a_cleanup() {
    assert_at_the_end("cleanup", &cleanup(""), "state.rejected /= \"\"", "TRUE");
}

#[test]
fn rejected_request_of_a_cleanup_that_waits() {
    let wait = "yield Workflow::asyncDetached(static function () { yield Workflow::timer(1); });";

    assert_at_the_end("cleanup-wait", &cleanup(wait), "state.rejected /= \"\"", "TRUE");
}
