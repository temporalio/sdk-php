use super::model::assert_at_the_end;

fn assert_result(name: &str, body: &str, value: &str) {
    assert_at_the_end(name, body, "state.result", value);
}

#[test]
fn resolve() {
    assert_result("promise-resolve", "return yield Promise::resolve('a');", "\"a\"");
}

#[test]
fn reject() {
    let body = "try { yield Promise::reject(new \\LogicException('no')); } catch (\\LogicException $error) { return $error->getMessage(); }";

    assert_result("promise-reject", body, "\"no\"");
}

#[test]
fn all() {
    let body = "return yield Promise::all(['x' => Promise::resolve('a'), 'y' => 'b']);";

    assert_result("promise-all", body, "<<Entry(\"x\", \"a\"), Entry(\"y\", \"b\")>>");
}

#[test]
fn any() {
    assert_result("promise-any", "return yield Promise::any([Promise::reject(new \\Exception('no')), Promise::resolve('b')]);", "\"b\"");
}

#[test]
fn some() {
    assert_result("promise-some", "return yield Promise::some(['a', 'b', 'c'], 2);", "<<Entry(0, \"a\"), Entry(1, \"b\")>>");
}

#[test]
fn race() {
    assert_result("promise-race", "return yield Promise::race([Workflow::timer(5), Promise::resolve('b')]);", "\"b\"");
}

#[test]
fn map() {
    let body = "return yield Promise::map([Promise::resolve(1), 2], static fn(int $number): int => $number + 1);";

    assert_result("promise-map", body, "<<Entry(0, 2), Entry(1, 3)>>");
}

#[test]
fn reduce() {
    let body = "return yield Promise::reduce([Promise::resolve(1), 2], static fn(int $sum, int $number): int => $sum + $number, 4);";

    assert_result("promise-reduce", body, "7");
}

#[test]
fn list_that_the_code_builds() {
    let body = "$all = []; foreach (['a', 'b'] as $name) { $all[] = Promise::resolve($name); } return yield Promise::all($all);";

    assert_result("promise-list", body, "<<Entry(0, \"a\"), Entry(1, \"b\")>>");
}
