use super::kit::with_flow;
use super::{HEAD, lint, messages};

const SEND: &str = "private function send() { yield Workflow::executeActivity('send'); } }";
const FOUND: &str = "unused generator Greetings\\Flow\\Flow";
const MESSAGE: &str = "The function has a yield, so this call only makes a generator and runs no line of the function. Write yield or yield from before it.";

fn run(name: &str, body: &str) -> Vec<String> {
    lint(name, &format!("#[WorkflowMethod] function run(array $all) {{\n{body} yield Workflow::timer(1); }} {SEND}"))
}

#[test]
fn a_generator_that_nobody_uses_does_not_run() {
    assert_eq!(run("generator", "$this->send();"), [format!("3: {FOUND}::send()")]);
}

#[test]
fn the_message_tells_what_to_write() {
    let flow = format!("{HEAD}#[WorkflowMethod] function run() {{ $this->send(); yield Workflow::timer(1); }} {SEND}");

    assert_eq!(messages(&with_flow("generator-message", &flow)), [MESSAGE]);
}

#[test]
fn a_generator_in_a_variable_that_nobody_reads_does_not_run() {
    assert_eq!(run("generator-variable", "$sent = $this->send();"), [format!("3: {FOUND}::send()")]);
}

#[test]
fn a_generator_of_a_function_a_static_method_and_a_closure_does_not_run() {
    let members = "#[WorkflowMethod] function run() {\ntell();\nself::ask();\n$go = function () { yield Workflow::timer(1); };\n$go(); yield Workflow::timer(1); } \
        private static function ask() { yield Workflow::timer(1); } } function tell() { yield Workflow::timer(1); }";
    let found = ["3: unused generator Greetings\\Flow\\tell()", "4: unused generator Greetings\\Flow\\Flow::ask()", "6: unused generator {closure}()"];

    assert_eq!(lint("generator-functions", members), found);
}

#[test]
fn a_method_that_returns_a_generator_is_reported_where_its_caller_ignores_it() {
    let members =
        format!("#[WorkflowMethod] function run() {{\n$this->tell(); yield Workflow::timer(1); }} private function tell() {{ return $this->send(); }} {SEND}");

    assert_eq!(lint("generator-returned", &members), [format!("3: {FOUND}::tell()")]);
}

#[test]
fn a_method_that_ignores_a_generator_is_reported_in_the_method() {
    let members =
        format!("#[WorkflowMethod] function run() {{ $this->tell(); yield Workflow::timer(1); }} private function tell() {{\n$this->send(); }} {SEND}");

    assert_eq!(lint("generator-wrapper", &members), [format!("3: {FOUND}::send()")]);
}

#[test]
fn a_generator_from_the_function_of_a_walk_does_not_run() {
    assert_eq!(run("generator-walk", "array_walk($all, fn ($one) => $this->send());"), [format!("3: {FOUND}::send()")]);
}

#[test]
fn a_generator_of_one_of_two_classes_is_possible() {
    let members = "#[WorkflowMethod] function run(bool $quiet) { $mail = $quiet ? new Quiet() : new Mail();\n$mail->send(); yield Workflow::timer(1); } } \
        class Mail { function send() { yield Workflow::timer(1); } } class Quiet { function send() { return null; } }";

    assert_eq!(lint("generator-either", members), ["3: unused generator Greetings\\Flow\\Mail::send() through a method that is not known"]);
}

#[test]
fn a_generator_that_the_code_waits_for_runs() {
    assert_eq!(run("generator-yield", "yield $this->send(); yield from $this->send(); $sent = $this->send(); yield $sent;"), [""; 0]);
}

#[test]
fn a_generator_that_the_code_keeps_or_gives_runs() {
    let members = format!(
        "private $own; #[WorkflowMethod] function run() {{ $all = [$this->send()]; yield from $all[0]; $this->own = $this->send(); yield $this->own; \
        foreach ($this->send() as $one) {{ yield $one; }} yield Workflow::async(fn () => $this->send()); $this->wait($this->send()); $this->send()->current(); }} \
        private function wait($one) {{ return $one->current(); }} {SEND}"
    );

    assert_eq!(lint("generator-kept", &members), [""; 0]);
}

#[test]
fn a_generator_from_the_function_of_a_map_that_nobody_reads_does_not_run() {
    assert_eq!(run("generator-map", "array_map(fn ($one) => $this->send(), $all);"), [format!("3: {FOUND}::send()")]);
    assert_eq!(run("generator-map-kept", "yield array_map(fn ($one) => $this->send(), $all);"), [""; 0]);
}

#[test]
fn a_generator_of_a_closure_that_the_code_iterates_runs() {
    let body = "$numbers = (function () { yield 1; })(); foreach ($numbers as $one) { yield Workflow::timer(1); } $numbers->rewind();";

    assert_eq!(run("generator-iterated", body), [""; 0]);
}
