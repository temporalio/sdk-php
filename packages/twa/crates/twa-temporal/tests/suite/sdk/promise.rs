use super::result;

#[test]
fn resolve() {
    let body = "return yield Promise::resolve('a');";

    assert_eq!(result("promise-resolve", body), "'a'");
}

#[test]
fn catch_of_a_rejected_promise() {
    let body = "try { yield Promise::reject(new \\LogicException('no')); } catch (\\LogicException $error) { return $error->getMessage(); }";

    assert_eq!(result("promise-catch_of_a_rejected_promise", body), "null|string");
}

#[test]
fn map() {
    let body = "return yield Promise::map([Promise::resolve(1), 2], static fn(int $number): int => $number + 1);";

    assert_eq!(result("promise-map", body), "mixed");
}

#[test]
fn all() {
    let body = "return yield Promise::all(['x' => Promise::resolve('a'), 'y' => 'b']);";

    assert_eq!(result("promise-all", body), "mixed");
}

#[test]
fn then() {
    let body = "return yield Promise::resolve(1)->then(static fn(int $number): int => $number + 1);";

    assert_eq!(result("promise-then", body), "mixed");
}

#[test]
fn deferred() {
    let body = "$deferred = new Deferred(); $deferred->resolve('a'); return yield $deferred->promise();";

    assert_eq!(result("promise-deferred", body), "mixed");
}
