use super::kit::with_flow;
use super::{HEAD, found, report};
use twa_lint::NotRead;

const ITEMS: &str =
    "function offsetExists(mixed $key): bool { return true; } function offsetUnset(mixed $key): void {} function offsetSet(mixed $key, mixed $value): void {}";

fn source(own: &str, body: &str) -> String {
    format!("{HEAD}#[WorkflowMethod] function run(array $given) {{ {body} }} }}\n{own}")
}

fn run(name: &str, own: &str, body: &str) -> Vec<String> {
    found(&with_flow(&format!("hidden-{name}"), &source(own, body)))
}

fn not_read(name: &str, own: &str, body: &str) -> Vec<String> {
    report(&with_flow(&format!("hidden-{name}"), &source(own, body))).not_read.into_iter().map(|NotRead { cause, .. }| cause).collect()
}

#[test]
fn an_object_as_text_runs_its_method() {
    let own = "class Label { function __toString(): string { return (string) getenv('A'); } }";
    for (name, text) in [
        ("concat", "'a' . new Label"),
        ("cast", "(string) new Label"),
        ("inside", "\"a{$own}\""),
        ("implode", "implode(',', ['a', new Label])"),
        ("sprintf", "sprintf('%s', new Label)"),
        ("strtoupper", "strtoupper(new Label)"),
    ] {
        assert_eq!(run(name, own, &format!("$own = new Label; yield Workflow::executeActivity({text});")), ["3: environment getenv()"], "{name}");
    }
}

#[test]
fn a_comparison_with_a_text_runs_the_method() {
    let own = "class Label { function __toString(): string { return (string) random_int(1, 9); } }";
    let timer = |condition: &str| format!("if ({condition}) {{ yield Workflow::timer(1); }}");

    assert_eq!(run("equal", own, &timer("new Label == 'a'")), ["3: random value random_int()"]);
    assert_eq!(run("in-array", own, &timer("in_array('a', [new Label])")), ["3: random value random_int()"]);
    assert_eq!(run("strict", own, &timer("in_array('a', [new Label], true)")), [""; 0]);
    assert_eq!(run("null", own, &timer("new Label == null")), [""; 0]);
}

#[test]
fn a_count_of_an_object_is_the_result_of_its_method() {
    let own = "class Guests implements \\Countable { function count(): int { return random_int(1, 9); } }";
    let body = "if (count(new Guests) > 3) { yield Workflow::timer(1); }";

    assert_eq!(run("count", own, body), ["3: random value random_int()"]);
    assert_eq!(not_read("count-read", own, body), [""; 0]);
}

#[test]
fn a_heap_runs_the_comparison_of_the_project() {
    let own = |result: &str| format!("class Line extends \\SplHeap {{ protected function compare(mixed $first, mixed $second): int {{ return {result}; }} }}");
    let body =
        "$line = new Line; foreach ($given as $one) { $line->insert($one); } while ($line->valid()) { yield Workflow::executeActivity($line->extract()); }";

    assert_eq!(run("heap", &own("getenv('A') ? 1 : -1"), body), ["3: environment getenv()"]);
    assert_eq!(run("heap-pure", &own("$first <=> $second"), body), [""; 0]);
    assert_eq!(not_read("heap-read", &own("$first <=> $second"), body), [""; 0]);
}

#[test]
fn a_loop_in_a_heap_is_not_read() {
    let own = "class Line extends \\SplHeap { protected function compare(mixed $first, mixed $second): int { return 1; } }";

    assert_eq!(
        not_read("heap-loop", own, "foreach (new Line as $one) { yield Workflow::timer(1); }"),
        ["SplHeap::next() runs Greetings\\Flow\\Line::compare()"]
    );
}

#[test]
fn a_json_text_runs_the_method_of_an_object_in_an_array() {
    let own = "class Order implements \\JsonSerializable { function jsonSerialize(): mixed { return getenv('A'); } }";

    assert_eq!(run("json", own, "yield Workflow::executeActivity(json_encode(new Order));"), ["3: environment getenv()"]);
    assert_eq!(run("json-item", own, "yield Workflow::executeActivity(json_encode([new Order]));"), ["3: environment getenv()"]);
}

#[test]
fn an_item_of_an_object_runs_its_method() {
    let own = format!(
        "class Shelf implements \\ArrayAccess {{ {ITEMS} function offsetGet(mixed $key): mixed {{ return $key === 'a' ? getenv('A') : ['b' => $key]; }} }}"
    );

    assert_eq!(run("item", &own, "yield Workflow::executeActivity((new Shelf)['a']);"), ["3: environment getenv()"]);
    assert_eq!(run("item-or", &own, "yield Workflow::executeActivity((new Shelf)['a'] ?? 'b');"), ["3: environment getenv()"]);
    assert_eq!(run("item-other", &own, "yield Workflow::executeActivity((new Shelf)['c']['b']);"), [""; 0]);
    assert_eq!(
        run("item-key", &own, "yield Workflow::executeActivity((new Shelf)[getenv('B')]['b']);"),
        ["2: environment getenv()", "3: environment getenv()"]
    );
}

#[test]
fn an_item_that_the_object_does_not_have_is_not_read() {
    let own = "class Shelf implements \\ArrayAccess { function offsetExists(mixed $key): bool { return false; } function offsetGet(mixed $key): mixed { return getenv('A'); } function offsetUnset(mixed $key): void {} function offsetSet(mixed $key, mixed $value): void {} }";

    assert_eq!(run("item-absent", own, "yield Workflow::executeActivity((new Shelf)['a'] ?? 'b');"), [""; 0]);
}

#[test]
fn a_property_that_is_absent_runs_the_method() {
    let own = "class Order { private int $hidden = 1; function __get(string $name) { return random_int(1, 9); } function __isset(string $name): bool { return (bool) getenv('A'); } }";

    assert_eq!(run("get", own, "yield Workflow::timer((new Order)->other);"), ["3: random value random_int()"]);
    assert_eq!(run("get-hidden", own, "yield Workflow::timer((new Order)->hidden);"), ["3: random value random_int()"]);
    assert_eq!(run("isset", own, "if (isset((new Order)->other)) { yield Workflow::timer(1); }"), ["3: environment getenv()"]);
}

#[test]
fn a_method_that_is_absent_runs_the_common_method() {
    let own = "class Order { function __call(string $name, array $given) { return $given[0]; } static function __callStatic(string $name, array $given) { return $name . getenv('A'); } }";

    assert_eq!(run("call", own, "yield Workflow::executeActivity((new Order)->other(getenv('B')));"), ["2: environment getenv()"]);
    assert_eq!(run("call-static", own, "yield Workflow::executeActivity(Order::other());"), ["3: environment getenv()"]);
}
