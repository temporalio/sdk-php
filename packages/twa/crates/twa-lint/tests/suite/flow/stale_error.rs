use super::kit::with_flow;
use super::{HEAD, lint, messages};

const JSON: &str = "stale error json_last_error()";
const MESSAGE: &str = "PHP keeps one last error for all workflows of the worker process, and a different workflow can change it before this read. Read it directly after the call that can fail, with no yield between.";

fn run(name: &str, body: &str) -> Vec<String> {
    lint(
        name,
        &format!(
            "#[WorkflowMethod] function run(string $text, array $all) {{\n{body} }} private function parse($text) {{ return json_decode($text); }} private function nap() {{ yield Workflow::timer(1); }} private function say($text) {{ yield $text; }} }}"
        ),
    )
}

#[test]
fn an_error_after_a_wait_can_be_of_a_different_workflow() {
    assert_eq!(run("error", "json_decode($text); yield Workflow::timer(1);\nreturn json_last_error();"), [format!("4: {JSON}")]);
}

#[test]
fn the_message_tells_where_to_read() {
    let flow = format!("{HEAD}#[WorkflowMethod] function run() {{ json_decode('1'); yield Workflow::timer(1); return json_last_error(); }} }}");

    assert_eq!(messages(&with_flow("error-message", &flow)), [MESSAGE]);
}

#[test]
fn an_error_before_the_wait_is_of_this_workflow() {
    assert_eq!(
        run("error-before", "yield Workflow::timer(1); json_decode($text); $error = json_last_error(); yield Workflow::timer(1); return $error;"),
        [""; 0]
    );
}

#[test]
fn an_error_that_no_call_set_can_be_of_a_different_workflow() {
    assert_eq!(run("error-alone", "return json_last_error();"), [format!("3: {JSON}")]);
}

#[test]
fn an_error_is_followed_through_methods() {
    assert_eq!(run("error-method", "$this->parse($text); return json_last_error();"), [""; 0]);
    assert_eq!(run("error-method-wait", "$this->parse($text); yield from $this->nap(); return json_last_error();"), [format!("3: {JSON}")]);
    assert_eq!(run("error-generator-wait", "$this->parse($text); yield $this->nap(); return json_last_error();"), [format!("3: {JSON}")]);
}

#[test]
fn a_wait_on_one_way_is_sufficient() {
    assert_eq!(run("error-way", "json_decode($text); if ($all) { yield Workflow::timer(1); }\nreturn json_last_error();"), [format!("4: {JSON}")]);
}

#[test]
fn an_error_in_a_loop_is_of_its_own_iteration() {
    let next = "foreach ($all as $item) { json_decode($item); if (json_last_error()) { continue; } yield Workflow::timer(1); }";
    let last = "foreach ($all as $item) { if (json_last_error()) { continue; } json_decode($item); yield Workflow::timer(1); }";

    assert_eq!(run("error-loop", next), [""; 0]);
    assert_eq!(run("error-loop-first", last), [format!("3: {JSON}")]);
}

#[test]
fn a_call_that_throws_its_error_does_not_set_the_last_error() {
    assert_eq!(run("error-thrown", "json_decode($text, false, 512, JSON_THROW_ON_ERROR); return json_last_error();"), [format!("3: {JSON}")]);
}

#[test]
fn a_call_sets_only_the_error_of_its_own_kind() {
    assert_eq!(run("error-kind", "json_decode($text); return preg_last_error_msg();"), ["3: stale error preg_last_error_msg()"]);
    assert_eq!(run("error-pattern", "preg_match('/a/', $text); return preg_last_error_msg();"), [""; 0]);
}

#[test]
fn the_error_of_a_date_is_set_by_the_date() {
    let last = "return \\DateTimeImmutable::getLastErrors();";

    assert_eq!(run("error-date", &format!("\\DateTimeImmutable::createFromFormat('!Y', $text); {last}")), [""; 0]);
    assert_eq!(
        run("error-date-wait", &format!("\\DateTimeImmutable::createFromFormat('!Y', $text); yield Workflow::timer(1); {last}")),
        ["3: stale error DateTimeImmutable::getLastErrors()"]
    );
}

#[test]
fn a_cleared_error_is_of_this_workflow() {
    assert_eq!(run("error-cleared", "error_clear_last(); $all[] = @hex2bin($text); return error_get_last();"), [""; 0]);
    assert_eq!(run("error-not-cleared", "$all[] = @hex2bin($text); return error_get_last();"), ["3: stale error error_get_last()"]);
    assert_eq!(run("error-libxml", "libxml_clear_errors(); return libxml_get_errors();"), [""; 0]);
}

#[test]
fn an_error_in_a_query_or_a_side_effect_is_not_repeated() {
    let query =
        "#[WorkflowMethod] function run() { yield Workflow::timer(1); } #[\\Temporal\\Workflow\\QueryMethod] function error() { return json_last_error(); } }";

    assert_eq!(lint("error-query", query), [""; 0]);
    assert_eq!(run("error-side-effect", "return yield Workflow::sideEffect(fn() => json_last_error());"), [""; 0]);
}
