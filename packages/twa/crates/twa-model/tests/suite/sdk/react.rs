use super::model::assert_at_the_end;

const FAILED: &str = "Promise::reject(new \\LogicException('no'))";

fn assert_result(name: &str, body: &str, value: &str) {
    assert_at_the_end(name, body, "state.result", value);
}

#[test]
fn then_after_a_result() {
    assert_result("react-then", "return yield Promise::resolve(1)->then(static fn(int $number): int => $number + 1);", "2");
}

#[test]
fn then_after_an_error() {
    let body = format!("return yield {FAILED}->then(null, static fn(\\Throwable $error): string => $error->getMessage());");

    assert_result("react-then-error", &body, "\"no\"");
}

#[test]
fn catch_of_a_fitting_error() {
    let body = format!("return yield {FAILED}->catch(static fn(\\LogicException $error): string => 'caught');");

    assert_result("react-catch", &body, "\"caught\"");
}

#[test]
fn catch_of_a_different_error() {
    let body = format!("yield {FAILED}->catch(static fn(\\RuntimeException $error): string => 'caught');");

    assert_result("react-catch-other", &body, "Throwable(\"LogicException\", \"no\", Null)");
}

#[test]
fn otherwise() {
    let body = format!("return yield {FAILED}->otherwise(static fn(\\LogicException $error): string => 'caught');");

    assert_result("react-otherwise", &body, "\"caught\"");
}

#[test]
fn finally_keeps_the_result() {
    assert_result("react-finally", "return yield Promise::resolve('a')->finally(static fn(): string => 'b');", "\"a\"");
}

#[test]
fn always_keeps_the_result() {
    assert_result("react-always", "return yield Promise::resolve('a')->always(static fn(): string => 'b');", "\"a\"");
}

#[test]
fn cancel_of_a_promise() {
    let body = "$scope = Workflow::async(static function () { yield Workflow::timer(5); }); $scope->cancel(); return $scope->isCancelled();";

    assert_result("react-cancel", body, "TRUE");
}

#[test]
fn resolve_of_a_deferred() {
    let body = "$deferred = new Deferred(); $deferred->resolve('a'); return yield $deferred->promise();";

    assert_result("react-deferred", body, "\"a\"");
}

#[test]
fn reject_of_a_deferred() {
    let body = "$deferred = new Deferred(); $deferred->reject(new \\LogicException('no')); yield $deferred->promise();";

    assert_result("react-deferred-reject", body, "Throwable(\"LogicException\", \"no\", Null)");
}

#[test]
fn functions_of_react() {
    let body = "return yield \\React\\Promise\\all([\\React\\Promise\\resolve('a'), \\React\\Promise\\race(['b']), \\React\\Promise\\any(['c'])]);";

    assert_result("react-functions", body, "<<Entry(0, \"a\"), Entry(1, \"b\"), Entry(2, \"c\")>>");
}

#[test]
fn reject_function_of_react() {
    let body = "yield \\React\\Promise\\reject(new \\LogicException('no'));";

    assert_result("react-reject", body, "Throwable(\"LogicException\", \"no\", Null)");
}
